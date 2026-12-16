//! Finding a room and sending to it.

use std::str::FromStr;

use anyhow::{Context, Result, bail};
use matrix_sdk::{
    Client, Room, RoomState,
    encryption::backups::futures::SteadyStateError,
    ruma::{
        IdParseError, OwnedEventId, OwnedRoomOrAliasId, OwnedUserId, RoomId, UserId,
        events::room::{member::MembershipState, message::RoomMessageEventContent},
    },
};

/// Where a message goes.
#[derive(Clone, Debug)]
pub enum Target {
    Room(OwnedRoomOrAliasId),
    Person(OwnedUserId),
}

impl FromStr for Target {
    type Err = IdParseError;

    fn from_str(id: &str) -> Result<Self, Self::Err> {
        if id.starts_with('@') {
            id.parse().map(Self::Person)
        } else {
            id.parse().map(Self::Room)
        }
    }
}

/// Finds the room for a target, or starts a direct chat if that is allowed.
pub async fn find_room(client: &Client, target: &Target, start_chat: bool) -> Result<Room> {
    let id = match target {
        Target::Room(id) => id,
        Target::Person(person) => return find_direct_chat(client, person, start_chat).await,
    };
    let room_id = match <&RoomId>::try_from(&**id) {
        Ok(room_id) => room_id.to_owned(),
        Err(alias) => {
            client
                .resolve_room_alias(alias)
                .await
                .with_context(|| format!("could not look up {alias}"))?
                .room_id
        }
    };
    client
        .get_room(&room_id)
        .filter(|room| room.state() == RoomState::Joined)
        .with_context(|| format!("you are not in {id}. Join it in Element first"))
}

async fn find_direct_chat(client: &Client, person: &UserId, start_chat: bool) -> Result<Room> {
    let mut chats = Vec::new();
    for room in client.get_dm_rooms(person) {
        // Nobody reads a message in a chat that the other person has left.
        let member = room.get_member(person).await?;
        if member.is_some_and(|member| {
            matches!(
                member.membership(),
                MembershipState::Join | MembershipState::Invite
            )
        }) {
            chats.push(room);
        }
    }
    match chats.as_slice() {
        [chat] => Ok(chat.clone()),
        [] if start_chat => client
            .create_dm(person)
            .await
            .with_context(|| format!("could not start a direct chat with {person}")),
        [] => {
            bail!("you have no direct chat with {person}. Add --start-chat to invite them to one")
        }
        // Guessing could put a private message in the wrong place.
        _ => {
            let ids: Vec<_> = chats.iter().map(|chat| chat.room_id().as_str()).collect();
            bail!(
                "you have several direct chats with {person}. Use the room ID of one: {}",
                ids.join(", ")
            )
        }
    }
}

/// Sends a plain text message and returns the ID of the new event.
///
/// The SDK encrypts the message when the room is encrypted, and returns an
/// error instead of falling back to plain text when it cannot.
pub async fn send_text(room: &Room, message: &str) -> Result<OwnedEventId> {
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

    async fn send(client: &Client, target: &str, message: &str) -> Result<OwnedEventId> {
        let room = find_room(client, &target.parse()?, false).await?;
        send_text(&room, message).await
    }

    /// Alice, with Bob as the other member of each of these direct chats.
    async fn alice_with_direct_chats(
        server: &MatrixMockServer,
        chats: &[&RoomId],
        bobs_membership: &str,
    ) -> Client {
        let client = server.client_builder().build().await;
        let bob = json!({
            "type": "m.room.member",
            "content": { "membership": bobs_membership },
            "event_id": "$member",
            "room_id": "!any:example.org",
            "sender": "@bob:example.org",
            "state_key": "@bob:example.org",
            "origin_server_ts": 1,
        });
        server
            .mock_get_members()
            .ok(vec![serde_json::from_value(bob).unwrap()])
            .mount()
            .await;
        for chat in chats {
            server.sync_joined_room(&client, *chat).await;
        }
        server
            .mock_sync()
            .ok_and_run(&client, |sync| {
                sync.add_custom_global_account_data(json!({
                    "type": "m.direct",
                    "content": { "@bob:example.org": chats },
                }));
            })
            .await;
        client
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

        for target in ["!team:example.org", "#team:example.org"] {
            let sent = send(&client, target, "hello").await.unwrap();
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

        send(&alice, "!secret:example.org", "attack at dawn")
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

        send(&client, "!team:example.org", "hello")
            .await
            .unwrap_err();
    }

    #[tokio::test]
    async fn refuses_a_room_the_user_has_not_joined() {
        let server = MatrixMockServer::new().await;
        let client = server.client_builder().build().await;

        let error = send(&client, "!other:example.org", "hello")
            .await
            .unwrap_err();

        assert!(error.to_string().contains("you are not in"));
    }

    #[tokio::test]
    async fn finds_the_direct_chat_with_a_person() {
        let server = MatrixMockServer::new().await;
        let chat = room_id!("!chat:example.org");
        let client = alice_with_direct_chats(&server, &[chat], "join").await;

        let person = "@bob:example.org".parse().unwrap();
        let room = find_room(&client, &person, false).await.unwrap();

        assert_eq!(room.room_id(), chat);
    }

    #[tokio::test]
    async fn does_not_guess_between_direct_chats() {
        let server = MatrixMockServer::new().await;
        let chats = [room_id!("!one:example.org"), room_id!("!two:example.org")];
        let client = alice_with_direct_chats(&server, &chats, "join").await;

        let error = send(&client, "@bob:example.org", "hello")
            .await
            .unwrap_err()
            .to_string();

        assert!(error.contains("!one:example.org") && error.contains("!two:example.org"));
    }

    #[tokio::test]
    async fn invites_a_person_only_when_asked_to() {
        let server = MatrixMockServer::new().await;
        // Bob has left the only chat, so it does not count.
        let left = room_id!("!left:example.org");
        let client = alice_with_direct_chats(&server, &[left], "leave").await;
        let person = "@bob:example.org".parse().unwrap();

        let error = find_room(&client, &person, false).await.unwrap_err();
        assert!(error.to_string().contains("--start-chat"));

        server
            .mock_create_room()
            .body_matches_partial_json(json!({ "is_direct": true, "invite": ["@bob:example.org"] }))
            .ok_json(json!({ "room_id": "!new:example.org" }))
            .mock_once()
            .mount()
            .await;
        let room = find_room(&client, &person, true).await.unwrap();
        assert_eq!(room.room_id(), room_id!("!new:example.org"));
    }
}
