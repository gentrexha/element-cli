//! Runs the built binary the way a user would.

use std::process::{Command, Output};

fn element_cli(args: &[&str]) -> Output {
    let data_dir = tempfile::tempdir().unwrap();
    Command::new(env!("CARGO_BIN_EXE_element-cli"))
        .env("ELEMENT_CLI_DATA_DIR", data_dir.path())
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn send_without_a_session_says_how_to_log_in() {
    let output = element_cli(&["send", "!team:example.org", "hello"]);

    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("element-cli login"));
}

#[test]
fn send_rejects_a_bad_room_and_an_empty_message() {
    for args in [["send", "team", "hello"], ["send", "!team:example.org", ""]] {
        assert_eq!(element_cli(&args).status.code(), Some(2), "{args:?}");
    }
}
