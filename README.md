# Canon

Self-hostable catalog of tested, versioned code snippets for AI agents. Git is the source of truth, PRs are submissions, CI is the gate. Served over MCP, an API and a website.

> Status: design phase. See [docs/DESIGN.md](docs/DESIGN.md).

## Why

AI agents regenerate the same code over and over, with varying quality. Canon gives them a catalog of entries that are **tested, versioned, and inserted unchanged**, so the same problem gets the same proven code every time.

## How it works

1. A **catalog** is a plain git repo (any host) with a fixed layout: `snippets/<concept>/<language>/`.
2. Contributions arrive as **pull requests**. CI runs `canon validate`: format checks, tests for each supported runtime in a sandbox, and near-duplicate detection. Project contributors approve.
3. The **Canon server** (one Rust binary) clones the catalog, indexes it into SQLite (keyword + semantic search), and serves:
   - **MCP** for agents: `search`, `get`, `verify`, `draft_template`
   - **HTTP API**
   - a **read-only website** for browsing
4. Agents insert snippets with a header pin (`catalog: <id>@<version> sha256:<hash>`) and confirm with `verify`.

## Self-hosting

Point your server at any catalog repo: the reference catalog or your own. Requests never hit the git host; the server serves from its local clone.

## License

- Server code: TBD (MIT or Apache-2.0)
- Catalog content: MIT-0 / 0BSD (copy without attribution)
