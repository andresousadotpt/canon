# Canon

Make AI coding predictable. Canon is a self-hosted catalog of tested, versioned snippets that agents search, adapt and pin, over MCP.

> Status: design phase. See [docs/DESIGN.md](docs/DESIGN.md).

## Why

AI agents regenerate the same code over and over, with varying quality. Canon gives them a catalog of entries that are **tested and versioned**. Agents start from the same proven code every time, adapt it to the project, and the pin records what they started from.

## How it works

1. A **catalog** is a plain git repo (any host) with a fixed layout: `snippets/<concept>/<language>/`.
2. Contributions arrive as **pull requests**. CI runs `canon validate`: format checks, tests for each supported runtime in a sandbox, and near-duplicate detection. Project contributors approve.
3. The **Canon server** (one Rust binary) clones the catalog, indexes it into SQLite (keyword + semantic search), and serves:
   - **MCP** for agents: `search`, `get`, `verify`, `draft_template`
   - **HTTP API**
   - a **read-only website** for browsing
4. Agents insert snippets with a header pin (`catalog: <id>@<version> sha256:<hash>`), adapt them to the project, and call `verify` to report whether the code still matches the original or was adapted.

## Self-hosting

Point your server at any catalog repo: the reference catalog, [canon-catalog](https://github.com/andresousadotpt/canon-catalog), or your own. Requests never hit the git host; the server serves from its local clone. See [docs/serve.md](docs/serve.md) for the config and HTTP API.

## Releases

The Canon binary is released automatically from [Conventional Commits](https://www.conventionalcommits.org/en/v1.0.0/): commit types decide the next semver, and the changelog is generated from them.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). Snippets go to [canon-catalog](https://github.com/andresousadotpt/canon-catalog). Report security problems privately: see [SECURITY.md](SECURITY.md). This project follows the [Contributor Covenant](CODE_OF_CONDUCT.md).

## License

- Server code: [MIT](LICENSE)
- Catalog content: MIT-0 / 0BSD (copy without attribution)
