# Contributing

Thank you for helping. Bug reports, ideas, fixes and testing on hardware we don't have are all welcome.

## Report a problem

Open an issue and say what you did, what happened, and what you expected. Add your Windows version, graphics card, monitors and scaling, because most problems depend on them.

If it crashed, turn on crash reports in Settings, under Privacy. After the next crash you can read the report there and copy it into the issue. It holds no file names or window titles, but **issues are public**, so read it first.

**Security problems don't belong in a public issue.** [SECURITY.md](SECURITY.md) says where they do.

## Suggest a feature

Look first at [what we are not building](docs/01-product-requirements.md#what-we-are-not-building) and why. For anything larger than a small fix, open an issue before writing code, so no work is wasted.

## Change the code

You need Windows 11 (22H2 or later), [Rust](https://rustup.rs) with the MSVC tools, and the Windows SDK.

| Step | Command |
|---|---|
| Quick build | `cargo build --profile fast` |
| Lint, unit tests and release build | `tools\check.ps1` |

[CLAUDE.md](CLAUDE.md) is the developer guide for people and for AI assistants: all commands, and the rules the code follows. The most important ones:

- Only supported Windows APIs. No code injection, keyboard hooks or forced hiding of the taskbar.
- Only the `platform` crate calls Windows or uses `unsafe`.
- React to events, don't poll, and never let an animation repeat without an end.
- Give back everything taken from the desktop, also after a crash.
- Every control works from the keyboard and has a name for screen readers.
- Nothing is sent anywhere unless the user chooses it. What the app stores is listed in [PRIVACY.md](PRIVACY.md); change both together.

The desktop tests (`tools\test-*.ps1`) move the real mouse for a few minutes, so run them only while you don't need the PC.

## Send a pull request

- Keep it to one topic, and say how you tested it. Pictures help for anything visible.
- `tools\check.ps1` must pass.
- If you change a decision, add a row to the [decision log](docs/07-risks-and-decisions.md#decision-log).
- After changing a dependency, run `tools\make-licences.ps1`. New ones need a licence that fits ours, such as MIT or Apache-2.0.
- If you copy code from elsewhere, say so in the pull request and keep its notice. Its licence must fit the GPL-3.0. Code without a licence never does, and code under the AGPL would change ours. Ideas are fine.

By contributing, you agree that your work is published under this project's licence, the [GPL-3.0](LICENSE).
