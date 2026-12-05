# Canon: Design

## Goal

**Predictable code.** Agents find a solved problem in the catalog, insert the code unchanged, and can verify later that it was not changed. Token efficiency and general knowledge retrieval are non-goals.

## Principles

1. **Language-agnostic.** One catalog format; each language plugs in its own test runner.
2. **Inserted unchanged.** Agents write the code exactly as served, with no rewording.
3. **Tested.** Every entry has tests run by CI; failing entries don't merge.
4. **Versioned and pinned.** Each implementation has a semver; inserted code carries its pin.
5. **Machine-checked kinds only.** Every entry kind must have an automated check.
6. **Self-hosted only.** No central service. Anyone can host a server against any catalog repo.

## Entry model

Every entry shares a common base plus a `kind` field:

- Base: `id`, `version`, `title`, `summary`, `tags`, `related`, `sources`, `license`, `status`, `kind`
- `kind: snippet` (v1) adds: `language`, `code`, `runtime`, `dependencies`, `signature`, `tests`, `description`, `purpose`

### Future kinds (each must have a machine check)

| Kind | Check |
|---|---|
| Template / scaffold (multi-file) | Generate, build, run tests |
| Config preset (Dockerfile, tsconfig, linter, CI) | Lint / build with it |
| Schema / contract (OpenAPI, JSON Schema) | Validate against fixtures |
| Codemod | Before/after test cases |
| Anti-pattern as lint rule (Semgrep / ast-grep) | Matching + non-matching examples |
| Architecture (only as IaC / diagrams-as-code) | `terraform validate`, diagram renders |

## Catalog repo layout

Grouped by concept, then language:

```
snippets/
  http-retry-backoff/
    concept.yaml          # purpose, description, language-neutral signature, tags, related
    python/
      entry.yaml          # version, runtime, dependencies, license, sources
      code.py
      tests/
        test_code.py      # includes the example usage, run as a test
    typescript/
      ...
```

A new submission either joins an existing concept or justifies creating a new one. Most duplicate detection happens here, during review.

### Required per implementation

- Code
- At least one test
- An example usage that **is** a test
- Pinned dependencies
- Declared runtime (e.g. `python>=3.11`)
- Semver `version`
- License from the allowlist

## Contribution and approval

- **Source of truth:** a git repo on any host (GitHub, GitLab, Gitea, Forgejo, local path).
- **Submission:** pull request.
- **Gate:** CI runs `canon validate` (subcommand of the server binary, also published as a container image). Runs locally or in CI only, never on a hosted service.
  - Checks format and layout, and rejects duplicate ids
  - License allowlist
  - Test matrix per declared runtime (e.g. `python>=3.11` → 3.11 and latest)
  - Tests run in **containers without network access**, after dependencies are installed (submitted code is untrusted)
  - Near-duplicate check: semantic similarity against existing concepts, posted as a PR comment (never blocks the PR)
- **Approval:** project contributors (maintainers) review and merge.
- **On merge:** CI tags `<concept>/<lang>@<version>`.

### Agent contributions

When no entry fits, the agent creates a **local draft** in the catalog layout (via `draft_template`) and runs the tests natively. A **person** opens the PR. No server-side push tokens.

## Server

One static Rust binary.

- **Sync:** `git clone` the configured catalog; `git pull` on webhook or timer. Requests never call the git host, so the server keeps working when it's down.
- **Index:** SQLite with FTS5 (keyword) + sqlite-vec (semantic). Covers HEAD and all version tags.
- **Embeddings:** small local ONNX model by default; optional remote API via config; keyword-only fallback.
- **Interfaces (one process, one index):**
  - MCP endpoint
  - HTTP API
  - Read-only website: browse by concept/language/tag, search, view code, tests and versions, copy

## Agent workflow (MCP + skill)

No client CLI.

### MCP tools (v1)

| Tool | Purpose |
|---|---|
| `search` | Keyword + semantic search, ranked |
| `get id@version` | Exact code plus header pin |
| `verify` | Accepts file contents → `match` / `modified` / `unknown` |
| `draft_template` | Returns the folder skeleton for a new submission |

### Header pin

`get` prepends a comment in the language's comment syntax:

```
catalog: http-retry-backoff/python@1.2.0 sha256:<hash of body>
```

No lockfile; the header is the pin and can be grepped in any language. The hash covers the body, not the header line.

### Skill rules

- Search before writing general-purpose code.
- After writing a snippet, call `verify`.
- When skipping a search result, say why (`no match` / `didn't fit: <reason>`).
- If nothing fits, draft a new entry.

## Tracing why a snippet wasn't used

- The server logs each search: query, results, whether a `get` followed.
- No-result and no-pick searches go into a **"wanted" list**.
- The "wanted" list is **private to the operator by default** (authenticated local endpoint or periodic JSON/CSV export) because it contains user-submitted text and there is no back office for moderation. Publishing it is opt-in.
- When an agent didn't use a snippet, the log tells you which case it was: it never searched, the search missed, or it rejected the result.

## Licensing

- Catalog content: **MIT-0 / 0BSD**. A license that requires no attribution keeps the header pin intact.
- Contributions: only code the contributor owns or code under a compatible license; enforced by the `license` allowlist.
- Server code: MIT or Apache-2.0 (TBD).

## Open items

- Server code license (MIT vs Apache-2.0)
- Search ranking details
- Runtime matrix config format
- Webhook auth
