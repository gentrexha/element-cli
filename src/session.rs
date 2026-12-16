//! The local session: where it lives on disk, logging in and logging out.

use std::{
    fs::{self, DirBuilder, File, OpenOptions},
    io::{self, ErrorKind as IoErrorKind},
    os::unix::fs::{DirBuilderExt, OpenOptionsExt},
    path::{Path, PathBuf},
    time::Duration,
};

use anyhow::{Context, Result, bail};
use directories::ProjectDirs;
use matrix_sdk::{
    Client, ClientBuilder,
    authentication::matrix::MatrixSession,
    config::{RequestConfig, SyncSettings},
    ruma::{
        UserId,
        api::{
            client::{filter::FilterDefinition, session::get_login_types::v3::LoginType},
            error::ErrorKind,
        },
        presence::PresenceState,
    },
};
use serde::{Deserialize, Serialize};

/// Exclusive access to the directory that holds the session and encryption
/// keys.
pub struct DataDir {
    path: PathBuf,
    /// Held until the process exits. Without it, parallel sends reuse
    /// encryption counters and recipients cannot decrypt some messages.
    _lock: File,
}

#[derive(Serialize, Deserialize)]
struct Session {
    homeserver: String,
    matrix: MatrixSession,
}

impl DataDir {
    /// Opens the directory, waiting for any other element-cli process that is
    /// using it.
    pub fn open(path: Option<PathBuf>) -> Result<Self> {
        let path = match path {
            Some(path) => path,
            None => ProjectDirs::from("", "", "element-cli")
                .context("could not find your home directory")?
                .data_dir()
                .to_owned(),
        };
        create_private_dir(&path)?;
        let lock = File::create(path.join("lock"))
            .with_context(|| format!("could not write to {}", path.display()))?;
        lock.lock().context("could not lock the data directory")?;
        Ok(Self { path, _lock: lock })
    }

    /// Connects with the saved session.
    pub async fn restore(&self) -> Result<Client> {
        let session = self
            .load()?
            .context("not logged in. Run `element-cli login` first")?;
        let client = self
            .client_builder()
            .homeserver_url(&session.homeserver)
            .build()
            .await
            .context("could not open the saved session")?;
        client
            .restore_session(session.matrix)
            .await
            .context("could not restore the saved session")?;
        Ok(client)
    }

    fn client_builder(&self) -> ClientBuilder {
        Client::builder()
            .sqlite_store(self.store(), None)
            // The cache would keep decrypted messages on disk in plain text,
            // and sending does not need it.
            .with_event_cache(false)
            .request_config(RequestConfig::short_retry().timeout(Duration::from_mins(1)))
    }

    fn session_file(&self) -> PathBuf {
        self.path.join("session.json")
    }

    fn store(&self) -> PathBuf {
        self.path.join("store")
    }

    fn load(&self) -> Result<Option<Session>> {
        let file = self.session_file();
        match fs::read(&file) {
            Ok(json) => serde_json::from_slice(&json)
                .map(Some)
                .with_context(|| format!("{} is damaged", file.display())),
            Err(error) if error.kind() == IoErrorKind::NotFound => Ok(None),
            Err(error) => Err(error).with_context(|| format!("could not read {}", file.display())),
        }
    }

    fn save(&self, session: &Session) -> Result<()> {
        let file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(self.session_file())
            .context("could not save the session")?;
        serde_json::to_writer(file, session).context("could not save the session")
    }

    /// Forgets the session and starts over with an empty store.
    fn clear(&self) -> Result<()> {
        // The session goes first: a session without its keys is broken, but
        // keys without a session are only clutter.
        ignore_missing(fs::remove_file(self.session_file()))?;
        ignore_missing(fs::remove_dir_all(self.store()))?;
        create_private_dir(&self.store())
    }
}

fn ignore_missing(deleted: io::Result<()>) -> Result<()> {
    match deleted {
        Err(error) if error.kind() != IoErrorKind::NotFound => {
            Err(error).context("could not delete the local session")
        }
        _ => Ok(()),
    }
}

fn create_private_dir(path: &Path) -> Result<()> {
    DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(path)
        .with_context(|| format!("could not create {}", path.display()))
}

/// Logs in with a password, then verifies the new device with the recovery key.
pub async fn login(data_dir: &DataDir, user: &UserId, homeserver: Option<&str>) -> Result<()> {
    if let Some(session) = data_dir.load()? {
        bail!(
            "already logged in as {}. Run `element-cli logout` first",
            session.matrix.meta.user_id
        );
    }
    // A login that failed half way can leave keys that belong to another device.
    data_dir.clear()?;

    let server = homeserver.unwrap_or(user.server_name().as_str());
    let client = data_dir
        .client_builder()
        .server_name_or_homeserver_url(server)
        .build()
        .await
        .with_context(|| {
            format!("could not find a homeserver at {server}. Try --homeserver with its URL")
        })?;

    let auth = client.matrix_auth();
    let login_types = auth
        .get_login_types()
        .await
        .context("could not ask the homeserver how to log in")?;
    if !login_types
        .flows
        .iter()
        .any(|flow| matches!(flow, LoginType::Password(_)))
    {
        bail!("{server} does not offer password login, and browser login is not supported yet");
    }

    let password = rpassword::prompt_password("Password: ").context("could not read a password")?;
    auth.login_username(user, &password)
        .initial_device_display_name("element-cli")
        .send()
        .await
        .context("could not log in")?;
    data_dir.save(&Session {
        homeserver: client.homeserver().to_string(),
        matrix: auth.session().context("the homeserver sent no session")?,
    })?;

    // The first sync also publishes this device's keys, which have to be on
    // the server before the device can be verified.
    eprintln!("Syncing your rooms. This can take a few minutes on a large account.");
    sync(&client).await?;

    if verify(&client).await? {
        println!("Logged in as {user}. This device is verified.");
    } else {
        println!(
            "Logged in as {user}. This device is not verified, so Element will show a warning \
             next to its messages in encrypted rooms."
        );
    }
    Ok(())
}

/// Asks for the recovery key until it works or the user skips it, and returns
/// whether the device ended up verified.
async fn verify(client: &Client) -> Result<bool> {
    let encryption = client.encryption();
    encryption.wait_for_e2ee_initialization_tasks().await;

    loop {
        let key = rpassword::prompt_password("Recovery key (Enter to skip): ")
            .context("could not read a recovery key")?;
        let key = key.trim();
        if key.is_empty() {
            return Ok(false);
        }
        match encryption.recovery().recover(key).await {
            Ok(()) => break,
            Err(error) => eprintln!("That did not work: {error}"),
        }
    }

    let device = encryption.get_own_device().await?;
    Ok(device.is_some_and(|device| device.is_cross_signed_by_owner()))
}

/// Logs out on the homeserver, then deletes the local session.
pub async fn logout(data_dir: &DataDir) -> Result<()> {
    let client = data_dir.restore().await?;
    match client.logout().await {
        Ok(()) => {}
        // Already logged out from another device.
        Err(error)
            if matches!(
                error.client_api_error_kind(),
                Some(ErrorKind::UnknownToken(_))
            ) => {}
        Err(error) => return Err(error).context("could not log out on the homeserver"),
    }
    data_dir.clear()?;
    println!("Logged out.");
    Ok(())
}

/// Fetches what changed since the last run: rooms, members and encryption keys.
pub async fn sync(client: &Client) -> Result<()> {
    let settings = SyncSettings::new()
        .filter(FilterDefinition::with_lazy_loading().into())
        // Return at once. By default the server waits 30 seconds for news.
        .timeout(Duration::ZERO)
        // A script that sends a message should not make the user look online.
        .set_presence(PresenceState::Offline);
    client
        .sync_once(settings)
        .await
        .context("could not sync with the homeserver")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::{fs::TryLockError, os::unix::fs::PermissionsExt};

    use matrix_sdk::{
        SessionMeta, SessionTokens,
        ruma::{owned_device_id, owned_user_id, user_id},
        test_utils::mocks::MatrixMockServer,
    };
    use serde_json::json;
    use tempfile::TempDir;

    use super::*;

    fn data_dir() -> (TempDir, DataDir) {
        let temp = tempfile::tempdir().unwrap();
        let data_dir = DataDir::open(Some(temp.path().join("data"))).unwrap();
        (temp, data_dir)
    }

    fn session(homeserver: String) -> Session {
        Session {
            homeserver,
            matrix: MatrixSession {
                meta: SessionMeta {
                    user_id: owned_user_id!("@alice:example.org"),
                    device_id: owned_device_id!("ALICEPHONE"),
                },
                tokens: SessionTokens {
                    access_token: "secret".to_owned(),
                    refresh_token: None,
                },
            },
        }
    }

    #[test]
    fn keeps_the_session_private_and_forgets_it_on_clear() {
        let (_temp, data_dir) = data_dir();
        data_dir.clear().unwrap();
        data_dir
            .save(&session("https://example.org".to_owned()))
            .unwrap();

        assert!(data_dir.load().unwrap().is_some());
        let mode = |path: PathBuf| fs::metadata(path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(data_dir.path.clone()), 0o700);
        assert_eq!(mode(data_dir.store()), 0o700);
        assert_eq!(mode(data_dir.session_file()), 0o600);

        data_dir.clear().unwrap();
        assert!(data_dir.load().unwrap().is_none());
    }

    #[test]
    fn only_one_process_can_use_the_directory() {
        let (_temp, data_dir) = data_dir();
        let other = File::open(data_dir.path.join("lock")).unwrap();
        assert!(matches!(other.try_lock(), Err(TryLockError::WouldBlock)));

        drop(data_dir);
        assert!(other.try_lock().is_ok());
    }

    #[tokio::test]
    async fn login_refuses_to_replace_a_session() {
        let (_temp, data_dir) = data_dir();
        data_dir
            .save(&session("https://example.org".to_owned()))
            .unwrap();

        let error = login(&data_dir, user_id!("@bob:example.org"), None)
            .await
            .unwrap_err();

        assert!(error.to_string().contains("already logged in as @alice"));
    }

    #[tokio::test]
    async fn login_explains_when_the_server_has_no_password_login() {
        let (_temp, data_dir) = data_dir();
        let server = MatrixMockServer::new().await;
        server.mock_versions().ok().mount().await;
        server
            .mock_get_login_types()
            .ok_json(json!({ "flows": [{ "type": "m.login.sso" }] }))
            .mount()
            .await;

        let error = login(
            &data_dir,
            user_id!("@alice:example.org"),
            Some(&server.uri()),
        )
        .await
        .unwrap_err();

        assert!(error.to_string().contains("does not offer password login"));
    }

    #[tokio::test]
    async fn logout_keeps_the_session_unless_the_server_has_dropped_it() {
        let (_temp, data_dir) = data_dir();
        let server = MatrixMockServer::new().await;
        server.mock_versions().ok().mount().await;
        data_dir.clear().unwrap();
        data_dir.save(&session(server.uri())).unwrap();

        let refused = server
            .mock_logout()
            .ignore_access_token()
            .respond_with_code_and_json(403, json!({ "errcode": "M_FORBIDDEN", "error": "no" }))
            .mount_as_scoped()
            .await;
        logout(&data_dir).await.unwrap_err();
        assert!(data_dir.load().unwrap().is_some());
        drop(refused);

        server
            .mock_logout()
            .ignore_access_token()
            .error_unknown_token(false)
            .mount()
            .await;
        logout(&data_dir).await.unwrap();
        assert!(data_dir.load().unwrap().is_none());
    }

    #[tokio::test]
    async fn sync_returns_at_once_and_does_not_show_the_user_online() {
        let server = MatrixMockServer::new().await;
        let client = server.client_builder().build().await;
        server.mock_sync().ok(|_| {}).mount().await;

        sync(&client).await.unwrap();

        let requests = server.server().received_requests().await.unwrap();
        let query = requests
            .iter()
            .find(|request| request.url.path().ends_with("/sync"))
            .and_then(|request| request.url.query())
            .unwrap();
        assert!(query.contains("timeout=0"), "{query}");
        assert!(query.contains("set_presence=offline"), "{query}");
    }
}
