# element-cli

A Rust command line client for Matrix, built on the [Matrix Rust SDK](https://github.com/matrix-org/matrix-rust-sdk). The feature reference is [teams-cli](https://github.com/fossteams/teams-cli). [TODO.md](TODO.md) lists what comes next, the GitHub issues have the details.

## Commands

- `make setup`: run once per clone. Installs the cargo tools and the git hooks.
- `make check`: everything CI runs. Run it before you call something done.
- `make help`: the single checks. CI and the hooks call the same targets, so change commands in the `Makefile` only.

`rust-toolchain.toml` pins Rust. rustup installs that version on first use.

## Layout

- `src/main.rs`: arguments and dispatch
- `src/session.rs`: data directory, lock, login, logout, sync
- `src/send.rs`: finding a room, sending, key backup
- `tests/cli.rs`: runs the built binary

## Rules

Most of these come from bugs found while testing against a real server.

- Keep the lock in `DataDir` until the process exits. Without it, recipients could not decrypt 17 of 60 messages sent in parallel.
- Send through `Room::send`. It encrypts when the room is encrypted and fails when it cannot tell.
- Never guess where a private message goes, and never invite anyone without `--start-chat`.
- Give every one-shot sync a zero timeout. By default the server waits 30 seconds for news.
- Keep the SDK event cache off. It stores decrypted messages on disk in plain text.
- Wait for background work, such as the key backup, before the command returns. Nothing runs after that.
- Never print or log passwords, tokens or recovery keys.
- Results go to stdout, prompts and progress to stderr.

## Testing

Unit tests use `matrix_sdk::test_utils::mocks::MatrixMockServer`. The mock cannot show whether another device can decrypt a message. After a change to login, sync or encryption, also test against a local [Synapse](https://github.com/element-hq/synapse) with two users, and use `--data-dir` to stay away from your own session.

## Checks we leave out

Tried on this code in December 2026. `unsafe_code = "forbid"` in `Cargo.toml` already keeps `unsafe` out of this crate. Look at these again if that ever has to change.

- Miri: 7 of 10 unit tests cannot run, because it does not support the C libraries below us (TLS and SQLite).
- Address and thread sanitizers: they work and found nothing, but need a nightly toolchain and a rebuilt standard library.
- cargo-geiger: 0 uses of `unsafe` in our code, about 26,000 in dependencies. There is nothing to act on.
- Kani: not tried. It proves properties of pure functions, and there are none here worth proving.
- cargo-audit: cargo-deny checks the same advisories. cargo-udeps: needs nightly, cargo-machete is enough. cargo-vet and cargo-crev: made for teams that audit dependencies.

## Commits and releases

Commit messages follow [Conventional Commits](https://www.conventionalcommits.org).

To release, set the version in `Cargo.toml`, run `cargo check` to update `Cargo.lock`, and commit both. Then push a tag with the same version, for example `v0.1.0`. The release workflow builds the archives and publishes them. To try the build without publishing, start the workflow by hand.
