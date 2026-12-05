# Running `canon serve`

`canon serve` clones a catalog repo, indexes it into SQLite and serves keyword search and `get` over HTTP. MCP, semantic search, version tags and sync on webhook or timer come later (see the issues under #1).

## Requirements

- `git` on the `PATH`. The server shells out to it to clone the catalog.
- A data directory the server can write to. It holds the clone (`catalog/`) and the index (`index.sqlite`).

## Start it

```sh
canon serve --config canon.toml
```

At start the server:

1. Clones the configured remote into `<data_dir>/catalog`, unless a clone is already there. An existing clone must come from the configured remote; to switch remotes, delete the folder.
2. Rebuilds `<data_dir>/index.sqlite` from the clone. The index is always derived from the clone, so you can delete it at any time.
3. Prints `canon serve: listening on http://<address>` on stderr.

Requests are served from the local index only. The git host is never contacted after the clone.

It exits with code 2 and a message on stderr when it can't start: invalid config, a remote that isn't allowed, a failed clone or a clone of a different remote.

## Config

```toml
listen = "127.0.0.1:8080"
data_dir = "/var/lib/canon"

[catalog]
remote = "https://github.com/andresousadotpt/canon-catalog.git"
# allow_local_remote = false

[limits]
requests_per_minute = 120
burst = 30
```

| Key | Meaning |
| --- | --- |
| `listen` | Address and port to bind. Port `0` picks a free one. |
| `data_dir` | Folder for the clone and the index. Created if missing. |
| `catalog.remote` | The catalog repo: `https://…`, `ssh://…` or `user@host:path`. |
| `catalog.allow_local_remote` | Also accept a local path or `file://` URL. Off by default. |
| `limits.requests_per_minute` | Steady request rate allowed per client address. At least 1. |
| `limits.burst` | Requests a client can make at once before the rate applies. At least 1. |

Unknown keys are an error.

### Credentials for private catalogs

The config file holds no secrets. A remote with credentials in it (`https://user:token@…`) is refused. Use git's own mechanisms, which read from the environment or files: an SSH agent or key for `ssh` remotes, or a [git credential helper](https://git-scm.com/docs/gitcredentials) for `https` remotes.

## HTTP API

All responses are JSON. Errors look like `{"error": "<message>"}`.

### `GET /api/search`

| Parameter | Meaning |
| --- | --- |
| `q` | Required. Words to search for, at most 512 bytes. Only letters and digits count; everything else separates words. |
| `language` | Only implementations in this language, e.g. `python`. |
| `tags` | Comma-separated. Only entries that have every listed tag. |
| `limit` | Maximum results. Default 10, capped at 50. |

Results are ranked best match first:

```json
{
  "results": [
    {
      "id": "http-retry-backoff/python",
      "version": "1.0.0",
      "purpose": "Retry transient failures without overwhelming the remote service.",
      "use_when": ["The failure is transient, such as a timeout or a 503."],
      "avoid_when": ["The operation is not idempotent."],
      "signature": "retry(operation, attempts, base_delay) -> result"
    }
  ]
}
```

### `GET /api/get?id=<id>`

Returns the latest version of an implementation, with the header pin prepended to the code in the language's comment syntax:

```json
{
  "id": "http-retry-backoff/python",
  "version": "1.0.0",
  "language": "python",
  "pin": "catalog: http-retry-backoff/python@1.0.0 sha256:5061…",
  "code": "# catalog: http-retry-backoff/python@1.0.0 sha256:5061…\nimport time\n…"
}
```

The hash is the SHA-256 of the code as served, without the header line. Implementations in a language with no known comment syntax are skipped at index time and logged.

## Security

- **Git:** hooks and fsmonitor are disabled, templates are not copied, submodules are never fetched, and only https, ssh and (when allowed) local transports work. These settings override the operator's global git config.
- **Search:** user input is reduced to quoted words before it reaches FTS5 query syntax, and all SQL is parameterised.
- **Limits:** request bodies over 64 KiB, query strings over 4096 bytes and search queries over 512 bytes are rejected; search returns at most 50 results.
- **Rate limiting** is per client IP address as seen by the server. Behind a reverse proxy every request comes from the proxy's address and shares one bucket, so rate limit at the proxy instead or raise the limits.
- **Logs** don't contain request text.
