//! Finding a room and sending to it.

use anyhow::{Context, Result};
use matrix_sdk::{
    Client, RoomState,
    encryption::backups::futures::SteadyStateError,
    ruma::{OwnedEventId, RoomId, RoomOrAliasId, events::room::message::RoomMessageEventContent},
};

/// Sends a plain text message and returns the ID of the new event.
///
/// The SDK encrypts the message when the room is encrypted, and returns an
/// error instead of falling back to plain text when it cannot.
pub async fn send_text(
    client: &Client,
    target: &RoomOrAliasId,
    message: &str,
) -> Result<OwnedEventId> {
    let room_id = match <&RoomId>::try_from(target) {
        Ok(room_id) => room_id.to_owned(),
        Err(alias) => {
            client
                .resolve_room_alias(alias)
                .await
                .with_context(|| format!("could not look up {alias}"))?
                .room_id
        }
    };
    let room = client
        .get_room(&room_id)
        .filter(|room| room.state() == RoomState::Joined)
        .with_context(|| format!("you are not in {target}. Join it in Element first"))?;

    let sent = room
        .send(RoomMessageEventContent::text_plain(message))
        .await
        .context("could not send the message")?;
    Ok(sent.response.event_id)
}

/// Uploads the keys of sent messages to the account's key backup, so that the
/// user's other devices can read those messages later.
///
/// Nothing keeps running after the command exits, so this waits for the upload.
/// The message is already out by now, which is why a failure is only reported.
pub async fn back_up_keys(client: &Client) {
    let encryption = client.encryption();
    encryption.wait_for_e2ee_initialization_tasks().await;
    match encryption.backups().wait_for_steady_state().await {
        Ok(()) | Err(SteadyStateError::BackupDisabled) => {}
        Err(error) => eprintln!("The message was sent, but its key is not backed up yet: {error}"),
    }
}

#[cfg(test)]
mod tests {
    use matrix_sdk::{
        ruma::{event_id, events::MessageLikeEventType, room_id},
        test_utils::mocks::MatrixMockServer,
    };
    use serde_json::json;

    use super::*;

    fn target(id: &str) -> &RoomOrAliasId {
        id.try_into().unwrap()
    }

    #[tokio::test]
    async fn sends_to_a_room_by_id_and_by_alias() {
        let server = MatrixMockServer::new().await;
        let client = server.client_builder().build().await;
        server.mock_room_state_encryption().plain().mount().await;
        server
            .sync_joined_room(&client, room_id!("!team:example.org"))
            .await;
        server
            .mock_room_directory_resolve_alias()
            .ok("!team:example.org", vec![])
            .mount()
            .await;
        server
            .mock_room_send()
            .body_matches_partial_json(json!({ "msgtype": "m.text", "body": "hello" }))
            .ok(event_id!("$sent"))
            .expect(2)
            .mount()
            .await;

        for id in ["!team:example.org", "#team:example.org"] {
            let sent = send_text(&client, target(id), "hello").await.unwrap();
            assert_eq!(sent, event_id!("$sent"));
        }
    }

    #[tokio::test]
    async fn never_sends_plain_text_to_an_encrypted_room() {
        let server = MatrixMockServer::new().await;
        server.mock_crypto_endpoints_preset().await;
        let (alice, _bob) = server.set_up_alice_and_bob_for_encryption().await;
        server
            .mock_room_state_encryption()
            .expect_any_access_token()
            .encrypted()
            .mount()
            .await;
        server
            .mock_get_members()
            .expect_any_access_token()
            .ok(vec![])
            .mount()
            .await;
        server
            .sync_joined_room(&alice, room_id!("!secret:example.org"))
            .await;
        server
            .mock_room_send()
            .for_type(MessageLikeEventType::RoomEncrypted)
            .expect_any_access_token()
            .ok(event_id!("$sent"))
            .mock_once()
            .mount()
            .await;

        send_text(&alice, target("!secret:example.org"), "attack at dawn")
            .await
            .unwrap();

        let requests = server.server().received_requests().await.unwrap();
        assert!(
            requests
                .iter()
                .all(|request| !String::from_utf8_lossy(&request.body).contains("attack at dawn"))
        );
    }

    #[tokio::test]
    async fn does_not_send_when_it_cannot_tell_if_the_room_is_encrypted() {
        let server = MatrixMockServer::new().await;
        let client = server.client_builder().build().await;
        server
            .sync_joined_room(&client, room_id!("!team:example.org"))
            .await;
        server.mock_room_state_encryption().error500().mount().await;
        server
            .mock_room_send()
            .ok(event_id!("$sent"))
            .never()
            .mount()
            .await;

        send_text(&client, target("!team:example.org"), "hello")
            .await
            .unwrap_err();
    }

    #[tokio::test]
    async fn refuses_a_room_the_user_has_not_joined() {
        let server = MatrixMockServer::new().await;
        let client = server.client_builder().build().await;

        let error = send_text(&client, target("!other:example.org"), "hello")
            .await
            .unwrap_err();

        assert!(error.to_string().contains("you are not in"));
    }
}
