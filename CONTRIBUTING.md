# Contributing to Power

Thank you for helping. Bug reports, fixes, features and translation corrections are all welcome.

## Report a problem
Open an [issue](https://github.com/Ridzz05/POWER/issues) with:
- what you said or did,
- what happened and what you expected,
- the release or commit you run,
- the lines of `power.log` around it, **with personal data removed**. Issues are public.

## Build
You need Windows 11, [Rust](https://www.rust-lang.org/tools/install) 1.95 or later, and the Visual Studio Build Tools with the
C++ compiler and a Windows SDK. Running Power also needs what the [README](README.md#installation) lists.

## Change the code
1. Fork the repository and make a branch.
2. Read [CLAUDE.md](CLAUDE.md), the working agreement, and the newest entries in [docs/HANDOFF.md](docs/HANDOFF.md).
3. Before the pull request, run:
   ```powershell
   cargo fmt --check
   cargo clippy --all-targets -- -D warnings
   cargo test
   ```
4. Add an entry at the top of `docs/HANDOFF.md`, and say in the pull request what you did not try.

Never commit API keys, `.env`, personal data, `memory.md`, recordings or conversation logs.

## Licence
Power is under [Apache License 2.0 with the Commons Clause](LICENSE): free to use, study, change and share, but not to sell.
By opening a pull request you agree that your contribution is under the same licence.
