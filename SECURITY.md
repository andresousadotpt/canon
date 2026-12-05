# Security Policy

Security comes first in Canon. The catalog serves code that ends up in other people's projects, so we treat every pipeline and endpoint as facing hostile input. See the security section in [docs/DESIGN.md](docs/DESIGN.md).

## Reporting a vulnerability

**Don't open a public issue.** [Report it privately through GitHub](https://github.com/andresousadotpt/canon/security/advisories/new).

Please include:

- What's affected (server, validator, release pipeline, container image) and which version
- Steps to reproduce, or a proof of concept
- The impact you expect

Reports are handled on a best-effort basis. You'll get an acknowledgement, updates as the fix progresses, and credit in the advisory unless you'd rather stay anonymous.

## Scope

In scope for this repo:

- `canon serve`: the HTTP API, MCP endpoint, website, webhook, git sync and index
- `canon validate`: the sandbox for catalog tests, path and YAML handling, content checks
- The release pipeline and published artifacts (binaries, container images, checksums, attestations)

A malicious or vulnerable **snippet** belongs to the catalog it's in. For the reference catalog, report it privately in [canon-catalog](https://github.com/andresousadotpt/canon-catalog/security/advisories/new).

## Supported versions

Only the latest release gets security fixes.

## Verifying releases

Each release publishes checksums, an SBOM and build provenance attestations, and the container image is signed. Verify them before deploying.
