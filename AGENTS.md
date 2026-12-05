# Canon

Make AI coding predictable. Canon is a self-hosted catalog of tested, versioned snippets that agents search and insert unchanged, over MCP. See `README.md` and `docs/DESIGN.md`.

## Rules

### Commits

Follow [Conventional Commits](https://www.conventionalcommits.org/en/v1.0.0/): `<type>(<optional scope>): <description>`.

- Types: `feat`, `fix`, `docs`, `refactor`, `perf`, `test`, `build`, `ci`, `chore`, `style`, `revert`
- Description: imperative and lowercase, no trailing period (e.g. `feat(server): add sqlite fts index`)
- Breaking changes: add `!` after the type/scope and a `BREAKING CHANGE:` footer
- Applies to PR titles too, since squash merges use the PR title as the commit message

## Agent skills

### Issue tracker

Issues live in GitHub Issues for `andresousadotpt/canon`, managed with the `gh` CLI. See `docs/agents/issue-tracker.md`.

### Triage labels

Default vocabulary: `needs-triage`, `needs-info`, `ready-for-agent`, `ready-for-human`, `wontfix`. See `docs/agents/triage-labels.md`.

### Domain docs

Single-context: one `GLOSSARY.md` and `docs/adr/` at the repo root. See `docs/agents/domain.md`.
