<!-- Title: Conventional Commit, e.g. `feat(server): add search filters`. It becomes the commit on main. -->

Fixes #<!-- issue number -->

<!-- PR group only (delete otherwise):
Part <n>/<total> of #<issue>
Previous: #<pr> · Next: #<pr>

1. #<pr> <part title>
2. #<pr> <part title>  ← this PR
3. #<pr> <part title>
-->

## What changed

<!-- The smallest description (or screenshot/diagram) that shows the change. -->

## Evidence it works

<!-- Test output, before/after, or a short transcript. Tests go through `canon validate` or the `canon serve` HTTP API. -->

## Security considerations

<!-- Security first. Answer each; "none" is a valid answer when it's true. -->

- **Untrusted input touched:** <!-- e.g. catalog files, PR content, HTTP requests, webhook payloads, git remotes -->
- **Permissions, secrets or network access changed:** <!-- CI permissions, tokens, container sandbox, outbound calls -->
- **New dependencies:** <!-- name, why, and whether it's maintained -->

## Reversibility

<!-- Two-way door (easy to undo) or one-way door (data formats, public API, pin format, release artifacts)? -->

## Checklist

- [ ] Linked to an agreed issue
- [ ] Small enough to review in one sitting; part of a PR group if not
- [ ] Tests added or updated
- [ ] Security considerations answered
- [ ] Docs updated if behaviour changed
