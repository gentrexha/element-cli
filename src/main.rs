//! Send Matrix messages from the terminal.

mod send;
mod session;

use std::path::PathBuf;

use anyhow::Result;
use clap::{Parser, Subcommand, builder::NonEmptyStringValueParser};
use matrix_sdk::ruma::{OwnedRoomOrAliasId, OwnedUserId};

use crate::session::DataDir;

#[derive(Parser)]
#[command(version, about)]
struct Cli {
    /// Directory for the session and encryption keys [default: the platform data directory]
    #[arg(
        long,
        global = true,
        env = "ELEMENT_CLI_DATA_DIR",
        value_name = "DIR",
        hide_env_values = true
    )]
    data_dir: Option<PathBuf>,

    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Log in with your password and verify this device with your recovery key
    Login {
        /// Your Matrix ID, such as @alice:example.org
        user: OwnedUserId,

        /// Homeserver URL, if it cannot be discovered from your Matrix ID
        #[arg(long, value_name = "URL")]
        homeserver: Option<String>,
    },
    /// Log out and delete the local session and encryption keys
    Logout,
    /// Send a text message to a room or direct chat you have joined
    Send {
        /// Room ID or alias, in single quotes: '!id:example.org' or '#team:example.org'
        room: OwnedRoomOrAliasId,

        /// Message text
        #[arg(value_parser = NonEmptyStringValueParser::new())]
        message: String,
    },
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();
    let data_dir = DataDir::open(cli.data_dir)?;

    match cli.command {
        Command::Login { user, homeserver } => {
            session::login(&data_dir, &user, homeserver.as_deref()).await
        }
        Command::Logout => session::logout(&data_dir).await,
        Command::Send { room, message } => {
            let client = data_dir.restore().await?;
            session::sync(&client).await?;
            let event_id = send::send_text(&client, &room, &message).await?;
            println!("Sent {event_id}");
            send::back_up_keys(&client).await;
            Ok(())
        }
    }
}
