# Contributing

Thanks for helping. Issues and pull requests are both welcome.

This repo is the **Canon server and validator** (the `canon` binary). Snippets live in a separate catalog repo.

## Where each request goes

| You have | Do this |
| --- | --- |
| A snippet to add, or a problem with a snippet | Go to [canon-catalog](https://github.com/andresousadotpt/canon-catalog). |
| A bug in the server or validator | [Open a bug report](https://github.com/andresousadotpt/canon/issues/new?template=bug_report.yml) with steps to reproduce. |
| An idea or a change to how Canon works | [Open a feature request](https://github.com/andresousadotpt/canon/issues/new?template=feature_request.yml) first, so we agree on the problem before anyone writes the fix. |
| A fix that's already agreed | Open a pull request. |
| A security problem | [Report it privately](https://github.com/andresousadotpt/canon/security/advisories/new), never in a public issue. See [SECURITY.md](SECURITY.md). |

## Pull requests

1. **Link an issue.** Every PR fixes an agreed issue.
2. **Title follows [Conventional Commits](https://www.conventionalcommits.org/en/v1.0.0/)**: `<type>(<scope>): <description>`, e.g. `fix(server): reject webhook replays`. PRs are squash-merged, so the title becomes the commit on `main`, and releases are generated from those commits.
3. **Tests come with the change.** Test through the public interfaces: `canon validate` and the `canon serve` HTTP API. See [docs/DESIGN.md](docs/DESIGN.md).
4. **State the security considerations.** Security comes first in this project. The PR template asks what untrusted input the change touches, and whether it changes permissions, secrets or network access.
5. **Keep PRs small.** One reviewable idea per PR. Bigger work is split into a **PR group**: an ordered stack of small PRs reviewed and merged bottom first. Each PR body says `Part <n>/<total> of #<issue>` and links the previous and next PR. See the Pull requests rule in [AGENTS.md](AGENTS.md).
6. **Leave versions and the changelog alone.** Releases set both automatically.

## Development setup

You need a stable Rust toolchain from [rustup](https://rustup.rs/) with `rustfmt` and `clippy`, plus [cargo-deny](https://github.com/EmbarkStudios/cargo-deny). [actionlint](https://github.com/rhysd/actionlint) and [zizmor](https://docs.zizmor.sh/) are only needed when you change workflows.

```sh
rustup component add rustfmt clippy
cargo install --locked cargo-deny
```

Before pushing, run what CI runs:

```sh
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
cargo deny check
```

Code follows [CODING_STANDARDS.md](CODING_STANDARDS.md).

### Trying `canon validate`

```sh
cargo run -- validate tests/fixtures/valid
```

It prints a JSON report with `ok` and a list of `problems`, each with `entry`, `file`, `rule`, `message` and `severity`. Exit codes: `0` no errors, `1` errors found, `2` the catalog couldn't be read.

Tests live in `tests/validate.rs`. Each one copies the valid fixture catalog, breaks one rule, and checks the report and exit code.

## Issues written with AI

Agents are welcome to help, but you post the issue, so you own it:

- **One problem per issue.** Several findings from one session are several issues, or none.
- **Short.** If it doesn't fit on one screen, cut it.
- **Repro first.** The steps that show the problem come before any analysis.
- **No pasted specs.** No full proposals or plans. Describe the problem; the fix is ours to design.
- **Not your project's issues.** If your agent is filing tickets for your own project here, it has the wrong repo.

## Code of Conduct

This project follows the [Contributor Covenant](CODE_OF_CONDUCT.md). By taking part, you agree to follow it.

## License

By contributing, you agree that your contributions are licensed under the [MIT License](LICENSE).
