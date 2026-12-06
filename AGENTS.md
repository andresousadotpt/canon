# Canon

Make AI coding predictable. Canon is a self-hosted catalog of tested, versioned snippets that agents search, adapt and pin, over MCP. See `README.md` and `docs/DESIGN.md`.

## Rules

### Code

Follow [CODING_STANDARDS.md](CODING_STANDARDS.md). In particular: no comments unless they explain a non-obvious *why*, and every feature or fix comes with a test (a regression test for every bug fix).

### Commits

Follow [Conventional Commits](https://www.conventionalcommits.org/en/v1.0.0/): `<type>(<optional scope>): <description>`.

- Types: `feat`, `fix`, `docs`, `refactor`, `perf`, `test`, `build`, `ci`, `chore`, `style`, `revert`
- Description: imperative and lowercase, no trailing period (e.g. `feat(server): add sqlite fts index`)
- Breaking changes: add `!` after the type/scope and a `BREAKING CHANGE:` footer
- Applies to PR titles too, since squash merges use the PR title as the commit message

### Pull requests

All changes go through pull requests. Don't push to `main`. Creating a branch per PR is expected in this repo.

- **Small PRs.** One reviewable idea per PR, ideally a few hundred lines at most. A PR must pass CI on its own.
- **Wait for CI before merging.** Merge only when every check on the PR has finished and passed, never while one is pending or failing. After a rebase or retarget, wait for the new run too. A red `main` is fixed first, in its own PR.
- **Merge with `gh pr merge --squash --admin`** once every check has passed. `main` requires an approving review that the sole maintainer can't give their own PRs, so `--admin` is the expected path, not an override.
- **PR groups for bigger work.** When a ticket needs more than one PR, split it into a **PR group**: an ordered stack of small PRs, each built on the one before.
  - **Plan the group first.** Before writing code, list the PRs in review order (e.g. 1. core types, 2. behaviour, 3. hardening, 4. docs) and post that list as a comment on the ticket.
  - **Stack the branches.** PR 1 targets `main`; PR 2 targets PR 1's branch; and so on. Name branches `<issue>-<slug>/<n>-<part>`, e.g. `7-sandbox/1-plugin-interface`.
  - **Order is visible.** Each PR body starts with `Part <n>/<total> of #<issue>`, followed by the previous and next PR, and the full group list with the current PR marked.
  - **The agent merges the group,** bottom first, when the user says to. A squash merge leaves the next branch carrying the pre-squash commits, so after each merge rebase it onto `main` (`git rebase --update-refs --onto main <old-base-branch>`), retarget it to `main`, force-push, and wait for its CI. When handing over a group, tell the user to ask for the merge rather than merging in the GitHub UI.
  - **Every PR in the group** still has a Conventional Commit title, tests for its part, and its own security considerations.
- **Order PRs for the reviewer:** foundations before behaviour, behaviour before hardening and docs. Pure refactors or moves go in their own PR, never mixed with behaviour changes.

## Agent skills

### Issue tracker

Issues live in GitHub Issues for `andresousadotpt/canon`, managed with the `gh` CLI. See `docs/agents/issue-tracker.md`.

### Triage labels

Default vocabulary: `needs-triage`, `needs-info`, `ready-for-agent`, `ready-for-human`, `wontfix`. See `docs/agents/triage-labels.md`.

### Domain docs

Single-context: one `GLOSSARY.md` and `docs/adr/` at the repo root. See `docs/agents/domain.md`.
