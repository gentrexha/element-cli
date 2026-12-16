# element-cli

Send Matrix messages from the terminal, with end-to-end encryption. It works with the account you use in [Element](https://element.io).

This is the first step towards a [teams-cli](https://github.com/fossteams/teams-cli) for Matrix, written in Rust. Today it logs in and sends. Reading and a terminal UI are on the [todo list](TODO.md).

## Install

You need macOS or Linux, [rustup](https://rustup.rs) and a C compiler.

```bash
git clone https://github.com/gentrexha/element-cli.git
cd element-cli
cargo install --locked --path .
```

## Use

```bash
element-cli login @you:matrix.org
element-cli send '#team:example.org' 'Hello everyone'
element-cli send '@bob:example.org' 'Hi Bob'
element-cli logout
```

- `login` asks for your password, or opens the browser if the homeserver uses single sign-on. Add `--browser` to use the browser anyway, for example if you sign in to matrix.org with Google.
- Then it asks for your recovery key or passphrase, which marks this device as verified. You can skip it, but then Element shows a warning next to your messages in encrypted rooms.
- `send` takes a room alias, a room ID or a user ID. For a person it uses the direct chat you already have. If there is none, `--start-chat` invites them to one.
- Use single quotes, because shells treat `#` and `!` as special characters. In Element you find a room ID under Room settings, Advanced.

## Good to know

- The browser has to run on the same machine, because it hands the login back on a local port. Homeservers that only offer OAuth 2.0 are [not supported yet](https://github.com/gentrexha/element-cli/issues/1).
- The session and encryption keys are stored in `~/Library/Application Support/element-cli` (macOS) or `~/.local/share/element-cli` (Linux). Only your user can read them, but they are [not encrypted yet](https://github.com/gentrexha/element-cli/issues/2). `logout` deletes them.
- This is an independent project, not affiliated with Element or the Matrix.org Foundation.

## Develop

```bash
make setup   # once: installs the extra cargo tools and the git hooks
make check   # everything CI runs
```

[AGENTS.md](AGENTS.md) explains the layout, the rules and how to release.

## License

[MIT](LICENSE)
