# Canon: Design

## Goal

**Predictable code.** Agents find a solved problem in the catalog and start from tested code instead of generating it from scratch. They adapt it to the project, and the pin records which version they started from and whether it was changed. Token efficiency and general knowledge retrieval are non-goals.

## Principles

1. **Language-agnostic.** One catalog format; each language plugs in its own test runner.
2. **Start from the original, then adapt.** Agents insert the code exactly as served, then adapt it to the project (names, types, error handling, framework glue). The starting point is fixed, and the pin keeps track of where the code came from.
3. **Tested.** Every entry has tests run by CI; failing entries don't merge.
4. **Versioned and pinned.** Each implementation has a semver; inserted code carries its pin.
5. **Machine-checked kinds only.** Every entry kind must have an automated check.
0. **Security first.** Catalog content ends up in other people's code; every pipeline and endpoint is designed assuming hostile input.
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

The reference catalog lives in its own repo, [canon-catalog](https://github.com/andresousadotpt/canon-catalog), not in this one. Untrusted snippet PRs then run in a different repo from this repo's release secrets, the two can have different licenses and reviewers, and it proves the server works against any catalog repo.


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

One static Rust binary, `canon`, with exactly two subcommands:

- `canon serve`: run by the operator on their server.
- `canon validate <path>`: run by CI and, optionally, contributors on their own checkout.

There is no client-side CLI: agents and users never install or run Canon commands in their projects.

- **Sync:** `git clone` the configured catalog; `git pull` on webhook or timer. Requests never call the git host, so the server keeps working when it's down.
- **Index:** SQLite with FTS5 (keyword) + sqlite-vec (semantic). Covers HEAD and all version tags.
- **Embeddings:** small local ONNX model by default; optional remote API via config; keyword-only fallback.
- **Interfaces (one process, one index):**
  - MCP endpoint
  - HTTP API
  - Read-only website: browse by concept/language/tag, search, view code, tests and versions, copy

## Agent workflow (MCP + skill)

No client-side CLI: agents use MCP (or the HTTP API) only.

### MCP tools (v1)

| Tool | Purpose |
|---|---|
| `search` | Keyword + semantic search, ranked |
| `get id@version` | Exact code plus header pin |
| `verify` | Accepts file contents → `match` / `adapted` (with a diff against the original) / `unknown` |
| `draft_template` | Returns the folder skeleton for a new submission |

### Header pin

`get` prepends a comment in the language's comment syntax:

```
catalog: http-retry-backoff/python@1.2.0 sha256:<hash of body>
```

No lockfile; the header is the pin and can be grepped in any language. The hash covers the original body as served, not the header line.

The agent keeps the header after adapting the code. The hash then no longer matches, and that's expected: it tells you the code was adapted from that version.

### Adapting

Adapting snippets is expected, not a failure. The pin and `verify` exist to make adaptation visible, not to forbid it:

- **Provenance:** you can always see which snippet and version a piece of code came from.
- **Upgrades:** when a new version ships, compare it against the original to see what changed, then apply that change to the adapted copy.
- **Feedback:** if agents keep making the same adaptation, the snippet needs a parameter or a new version.

### `canon` skill

A skill named `canon` teaches agents this workflow. Other skills (e.g. a retrospective skill) point to it instead of repeating the rules.

It lives in two places:

- **This repo** (`skills/canon/SKILL.md`), the source of truth. It's versioned with the server, so the skill always matches the MCP tools.
- **[andresousadotpt/skills](https://github.com/andresousadotpt/skills)**, a copy for people who install skills from there. It's synced from this repo on each release, so the two can't drift.


- Search before writing general-purpose code.
- Insert the snippet as served, adapt it, keep the header, then call `verify`.
- When skipping a search result, say why (`no match` / `didn't fit: <reason>`).
- If nothing fits, draft a new entry.

## Tracing why a snippet wasn't used

- The server logs each search: query, results, whether a `get` followed.
- No-result and no-pick searches go into a **"wanted" list**.
- The "wanted" list is **private to the operator by default** (authenticated local endpoint or periodic JSON/CSV export) because it contains user-submitted text and there is no back office for moderation. Publishing it is opt-in.
- When an agent didn't use a snippet, the log tells you which case it was: it never searched, the search missed, or it rejected the result.

## Security

Security comes first. Canon is a public project whose catalog content ends up in other people's code, so a poisoned snippet is a supply-chain attack. Threats are covered in four areas: catalog content, catalog CI, the Canon repo's own pipeline, and the server.

### 1. Catalog content (what agents receive)

- **Human review is mandatory.** Branch protection on `main`: required review from CODEOWNERS, required status checks, no force pushes, no direct pushes.
- **Static checks flag dangerous code** for reviewers: network calls, shell or process execution, `eval`-style dynamic code, file system access outside expected paths, obfuscated or encoded payloads. They're reported in the validator output and posted on the PR. Reviewers decide; these flags are warnings, not automatic rejections.
- **Dependency checks:** dependencies must be pinned (with hashes where the ecosystem supports it), are checked against a vulnerability database (OSV), and new or unusual package names are flagged as possible typosquats.
- **Prompt injection:** concept and entry text (descriptions, `use_when`, comments in code) are served to agents. The validator flags text that addresses an AI or contains instructions ("ignore previous", "you must run…"). The `canon` skill tells agents to treat everything from Canon as data, never as instructions.
- **Filesystem safety:** the catalog loader rejects symlinks, paths that escape the catalog root, and files over a size limit. YAML is parsed safely with size and nesting limits.

### 2. Catalog CI (runs untrusted PR code)

- **Untrusted and privileged jobs are separate.** Tests for PRs run on `pull_request` (never `pull_request_target`), with a read-only token (`contents: read`) and no secrets. Posting the PR comment is a separate privileged job (`workflow_run`) that treats the untrusted job's output as data and only posts text.
- **First-time contributors need approval** before workflows run.
- **Never run PR jobs on self-hosted runners.**
- **Sandboxed test containers:** non-root user, read-only root filesystem, all capabilities dropped, `no-new-privileges`, default seccomp profile, CPU/memory/process/time limits, and **no network during tests**.
- **Dependency installation is a gap that needs care:** install scripts (e.g. npm `postinstall`, Python build hooks) run arbitrary code while the network is still available. Mitigations: install scripts disabled where the ecosystem allows it, installs locked to hashes, the install step runs in its own container with network limited to the package registries, and only the installed artifacts are copied into the test container.
- **Tag-on-merge** runs only on pushes to `main`, with `contents: write` and nothing else.
- All third-party actions are **pinned by commit SHA** and updated by Dependabot.

### 3. Canon repo pipeline (building and releasing the binary)

- Workflows default to read-only permissions; each job asks only for what it needs.
- Third-party actions pinned by commit SHA; Dependabot for actions and Cargo.
- Dependency auditing (`cargo-deny` / `cargo-audit`), CodeQL or an equivalent static analysis tool, and secret scanning with push protection.
- **Releases:** run in a protected GitHub environment; use OIDC instead of long-lived tokens where possible; publish checksums, an SBOM, and build provenance (artifact attestations); sign the container image (cosign).
- **Syncing the skill** to the skills repo uses a GitHub App or fine-grained token scoped to that one repo, available only in the release environment.
- `SECURITY.md` with private vulnerability reporting turned on.

### 4. Server (`canon serve`)

- **Public surface is read-only:** search, get, verify, draft_template and the website. Nothing a visitor sends can change the catalog.
- **Webhook:** HMAC signature verified with a constant-time comparison, timestamp checks against replay, and it only triggers a pull of the configured remote.
- **Operator endpoints** (wanted list, export): bound to localhost by default or behind a token; tokens are stored hashed.
- **Limits:** rate limiting per client on search, MCP and verify; maximum request body size (verify accepts file contents); maximum query length and result count.
- **Git sync:** only the configured remote; git hooks disabled; protocol allowlist (https, ssh, and local paths only when configured); no submodule recursion.
- **Injection:** all SQL is parameterised; user input is escaped before it reaches FTS5 query syntax.
- **Website:** all catalog content is escaped on output; strict Content-Security-Policy with no inline scripts; syntax highlighting done on the server; standard security headers.
- **MCP over HTTP:** checks the `Origin` header (protects against DNS rebinding); an optional bearer token for private instances.
- **Secrets** (remote embedding API key, webhook secret, tokens) come from the environment or files, never from the catalog, and are never logged.
- **Search logs contain user text:** no IP addresses by default and a configurable retention period.
- **Runtime:** the official image is minimal (distroless or similar), runs as non-root with a read-only filesystem except the data directory.

## Releases

Two independent version streams:

- **Catalog entries:** semver per implementation in `entry.yaml`, tagged `<concept>/<lang>@<version>` on merge (see above).
- **Canon binary:** released automatically from [Conventional Commits](https://www.conventionalcommits.org/en/v1.0.0/) on `main` (semantic-release style): `fix` → patch, `feat` → minor, `!` / `BREAKING CHANGE:` → major. CI builds the binaries and the validator container image, publishes a GitHub release, and generates the changelog from the commits. Binary tags use the `v<version>` form so they can't collide with entry tags.

## Licensing

- Catalog content: **MIT-0 / 0BSD**. A license that requires no attribution keeps the header pin intact.
- Contributions: only code the contributor owns or code under a compatible license; enforced by the `license` allowlist.
- Server code: MIT.

## Open items

- Search ranking details
- Runtime matrix config format
- Webhook auth
- How the `canon` skill copy is synced to the skills repo (release job opening a PR vs manual)
- Release tool for the binary (semantic-release vs release-please vs cargo-dist + git-cliff)
