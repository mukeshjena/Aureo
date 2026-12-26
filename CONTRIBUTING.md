# Contributing

Thank you for helping. Fault reports, ideas, documentation and code are all welcome.

## Before you start

- Look through the [issues](https://github.com/mukeshjena/Aureo/issues) first.
- For a larger change, open an issue before you write it, so that we can agree on the way.
- Security problems go through [SECURITY.md](SECURITY.md).

## Setting up

[docs/BUILDING.md](docs/BUILDING.md) tells what to install. `cargo run` opens the app on your computer, which is enough
for most changes. [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) shows where things are.

## Changing the code

1. Fork the repository and make a branch from `main`.
2. Keep a pull request to one subject.
3. Add tests for logic. They stand in the same file as the code.
4. Before you push, run what the CI runs:

   ```sh
   cargo fmt --check
   cargo clippy --all-targets -- -D warnings
   cargo test
   ```

5. Look at visible changes on a phone, in light and dark, and add a screenshot to the pull request.
6. Write a line in `CHANGELOG.md` under "Unreleased" if people will notice the change.

Some things that keep the code easy to work with:

- Texts people see are in `src/config/words`, limits and timeouts in `aureo.toml`, providers in `providers.toml`.
- Kotlin for Flora goes into files of its own in `assets/android/pilot`, not into the scripts. The CI builds the Android app on each push.
- What differs between Android and a computer goes through `src/platform`.
- A changed database needs a new migration. Never change an old one.
- Limits of Flora and Swift are there to protect people. A change to them needs its reason in the pull request, and tests.
- Avoid a new dependency if a few lines do the same. Its licence must fit the GPL-3.0, and other work you add has to be
  named in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

Commit messages start with `feat:`, `fix:`, `docs:`, `refactor:`, `test:` or `chore:`.

## Adding a language or tool

An entry in `src/terminal/setup/list.rs` is enough when apt, npm or pip has it. An installer of several lines goes to
`assets/setup` and gets a case in `scripts/test_tools.sh`, which the CI runs on ARM.

## Adding a provider

If it has an OpenAI-compatible or Anthropic API, an entry in `providers.toml` is usually all. Copy a similar one, run
`cargo test`, and say in the pull request which model you tried.

## Licence

By contributing you agree that your work is published under the [GPL-3.0-or-later](LICENSE). Only send what you wrote
yourself or may pass on under this licence.

Everybody here follows the [code of conduct](CODE_OF_CONDUCT.md).
