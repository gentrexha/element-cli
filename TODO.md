# Todo

The order is the suggested order of work. Details are in the issues.

## Done

- [x] Log in with a password or single sign-on, verify the device with a recovery key, log out
- [x] Send a text message to a room or a person, encrypted when the room is
- [x] Checks in CI and git hooks, release workflow

## Log in

- [ ] OAuth 2.0 login, for homeservers without the older login methods ([#1](https://github.com/gentrexha/element-cli/issues/1))
- [ ] Keep the session and encryption keys in the OS keychain ([#2](https://github.com/gentrexha/element-cli/issues/2))
- [ ] Accept a confirmation from another device at login ([#19](https://github.com/gentrexha/element-cli/issues/19))
- [ ] Verify with another device instead of the recovery key ([#3](https://github.com/gentrexha/element-cli/issues/3))

## Read and send from the shell

- [ ] `rooms`: list rooms and direct chats ([#4](https://github.com/gentrexha/element-cli/issues/4))
- [ ] `read`: show the latest messages of a room ([#5](https://github.com/gentrexha/element-cli/issues/5))
- [ ] `read --follow`: print new messages as they arrive ([#6](https://github.com/gentrexha/element-cli/issues/6))
- [ ] `send`: standard input, Markdown and replies ([#8](https://github.com/gentrexha/element-cli/issues/8))

## Terminal UI

- [ ] Conversation list and message pane ([#9](https://github.com/gentrexha/element-cli/issues/9))
- [ ] Keyboard navigation and help ([#10](https://github.com/gentrexha/element-cli/issues/10))
- [ ] Live updates ([#11](https://github.com/gentrexha/element-cli/issues/11))
- [ ] Write, reply and pin ([#12](https://github.com/gentrexha/element-cli/issues/12))

## Operations

- [ ] `doctor`: find login and connection problems ([#13](https://github.com/gentrexha/element-cli/issues/13))
- [ ] Log file with secrets removed ([#14](https://github.com/gentrexha/element-cli/issues/14))
- [ ] Explain common errors in plain words ([#15](https://github.com/gentrexha/element-cli/issues/15))
- [ ] End-to-end test against Synapse in CI ([#16](https://github.com/gentrexha/element-cli/issues/16))
- [ ] Publish releases to Homebrew ([#21](https://github.com/gentrexha/element-cli/issues/21))
- [ ] More ways to install ([#17](https://github.com/gentrexha/element-cli/issues/17))
- [ ] Dependabot, security policy and templates ([#18](https://github.com/gentrexha/element-cli/issues/18))
