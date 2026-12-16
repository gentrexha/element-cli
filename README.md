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
element-cli send '#team:example.org' 'Hello from the terminal'
element-cli logout
```

- `login` asks for your password and then for your recovery key. The key marks this device as verified. You can skip it, but then Element shows a warning next to your messages in encrypted rooms.
- `send` takes a room alias or a room ID. Direct chats are rooms too, so their ID works as well. In Element you find the ID under Room settings, Advanced.
- Use single quotes, because shells treat `#` and `!` as special characters.

## Good to know

- Only password login works so far. Accounts that sign in with Google, GitHub or a company login have to wait for [browser login](https://github.com/gentrexha/element-cli/issues/1).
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
