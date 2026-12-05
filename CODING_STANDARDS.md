# Coding standards

Rules for Rust code in this repo. Reviews check changes against this file. "Never" rules need a change to this file before code can break them; "prefer" rules need a reason in the PR.

Every rule links its source. Sources are limited to official Rust material and widely used guides: [The Rust Book](https://doc.rust-lang.org/book/), [rustc dev guide](https://rustc-dev-guide.rust-lang.org/), [Rust API Guidelines](https://rust-lang.github.io/api-guidelines/), [Rust Style Guide](https://doc.rust-lang.org/style-guide/), [rustdoc book](https://doc.rust-lang.org/rustdoc/), [Rust Reference](https://doc.rust-lang.org/reference/), [Clippy](https://doc.rust-lang.org/clippy/), [Cargo book](https://doc.rust-lang.org/cargo/), [Effective Rust](https://effective-rust.com/), [Microsoft Pragmatic Rust Guidelines](https://microsoft.github.io/rust-guidelines/) and [Software Engineering at Google](https://abseil.io/resources/swe-book). Project-specific rules say so.

## Comments

The code explains itself through names, types and small functions. Comments are the exception, not the default.

- **Never** comment what the code does, restate a name or type, or narrate steps. Rename or extract instead. ([Effective Rust: documentation](https://effective-rust.com/documentation.html): "don't describe things that are obvious from the code itself")
- **Only** comment a *why* the code can't say: a security invariant, a non-obvious limit, a workaround. Tag it `// SECURITY:`, `// PERF:` or `// WORKAROUND:`. ([Microsoft M-DOCUMENTED-MAGIC](https://microsoft.github.io/rust-guidelines/guidelines/universal/#M-DOCUMENTED-MAGIC))
- No doc comments by default. The library exists only to serve the `canon` binary and isn't published, so the rustdoc rule that every public item is documented doesn't apply (project rule). Doc comments on clap types are CLI help text, so they stay.
- `TODO` only with an issue: `// TODO(#12): …` (project rule).
- Fix or delete a stale comment whenever you touch the code next to it.

## Layout

- `src/main.rs` parses arguments, calls the library and maps results to exit codes; the logic lives in `src/lib.rs` and its modules. ([Book 12.3](https://doc.rust-lang.org/book/ch12-03-improving-error-handling-and-modularity.html#separation-of-concerns-for-binary-projects))
- One module per concept from `docs/DESIGN.md` (`catalog`, `validate`, `report`, …). Helpers stay private.
- Use the design's domain words (concept, implementation, entry, pin, catalog) and no synonyms (project rule).

## Types

- Model closed sets as enums, not strings or bools: rule ids, severities, entry kinds. ([API Guidelines C-CUSTOM-TYPE](https://rust-lang.github.io/api-guidelines/type-safety.html#c-custom-type), [Effective Rust: use types](https://effective-rust.com/use-types.html))
- Required fields are non-`Option` in the domain model; `Option` belongs to the raw parsed file. ([Book 9.3: custom types for validation](https://doc.rust-lang.org/book/ch09-03-to-panic-or-not-to-panic.html#creating-custom-types-for-validation))
- A newtype that guards an invariant validates it when it's built (`TryFrom`/`FromStr`), never through an infallible `From`. ([Microsoft M-STRONG-TYPES-GUARD](https://microsoft.github.io/rust-guidelines/guidelines/libs/ux/#M-STRONG-TYPES-GUARD))
- Limits and other magic values are named `const`s next to the code that enforces them. ([Microsoft M-DOCUMENTED-MAGIC](https://microsoft.github.io/rust-guidelines/guidelines/universal/#M-DOCUMENTED-MAGIC))

## Errors

- Bad input is expected, so it gets a `Result`, not a panic. ([Book 9.3](https://doc.rust-lang.org/book/ch09-03-to-panic-or-not-to-panic.html#guidelines-for-error-handling))
- Problems in catalog content are data: they become `Problem`s in the report. An `Err` means Canon couldn't do its job, for example because the catalog root can't be read (project rule).
- Module errors are `thiserror` enums; `main` turns them into a message and an exit code. ([anyhow vs thiserror](https://github.com/dtolnay/anyhow#comparison-to-thiserror), [Effective Rust: errors](https://effective-rust.com/errors.html))
- **Never** `unwrap`, `expect`, `panic!`, `unreachable!`, indexing (`[]`) or string slicing in non-test code: hostile input must never crash the process. Enforced by Clippy. ([Effective Rust: panic](https://effective-rust.com/panic.html))
- Tests may unwrap. Integration-test helpers declare it with a file-level `#![expect(clippy::unwrap_used, reason = "…")]`. On Clippy 1.100 and later, which treats all of `tests/` as test code, that expectation stops firing; then delete it. ([clippy.toml `allow-unwrap-in-tests`](https://doc.rust-lang.org/clippy/lint_configuration.html#allow-unwrap-in-tests))
- Propagate with `?`. Use `let … else` for expected early returns.

## Ownership and style

- Borrow in parameters (`&str`, `&[T]`, `&Path`); take ownership only when the function keeps the value. ([API Guidelines C-CALLER-CONTROL](https://rust-lang.github.io/api-guidelines/flexibility.html#c-caller-control), Clippy `needless_pass_by_value`)
- Prefer iterators for transforms and `for` loops for side effects or early exits; don't `collect` just to iterate again (Clippy `needless_collect`).
- Extract a function when its name adds meaning, or on the third copy of the same logic. Two similar lines are fine; no flag arguments. ([Fowler, *Refactoring*: rule of three](https://martinfowler.com/books/refactoring.html), [Microsoft M-SIMPLE-ABSTRACTIONS](https://microsoft.github.io/rust-guidelines/guidelines/libs/ux/#M-SIMPLE-ABSTRACTIONS))
- `cargo fmt` decides formatting. ([Style Guide](https://doc.rust-lang.org/style-guide/#motivation---why-use-a-formatting-tool))

## Security

From the Security section of [docs/DESIGN.md](docs/DESIGN.md). These are rules from the first commit, not hardening for later.

- Catalog files are read only through the loader's file tree. It never follows symlinks, accepts only regular files and folders, and checks sizes before reading.
- Every input has a named limit: file size, YAML size and nesting, request size, query length.
- Paths from catalog content must be plain relative paths, checked before they're joined.
- YAML: no aliases, no duplicate keys, one document, every scalar a string.
- No `unsafe`: `unsafe_code = "forbid"`. ([Cargo `[lints]`](https://doc.rust-lang.org/cargo/reference/manifest.html#the-lints-section), [Effective Rust: unsafe](https://effective-rust.com/unsafe.html))
- Never log secrets or user-submitted text by default.
- New dependencies must be maintained, widely used and pass `cargo deny`; say why in the PR. ([RustSec](https://rustsec.org/), [Effective Rust: dependencies](https://effective-rust.com/deps.html))

## Lints and formatting tools

| Tool | Checks | Command (run by CI) |
| --- | --- | --- |
| rustfmt | Formatting (`rustfmt.toml`) | `cargo fmt --check` |
| Clippy | Bugs, anti-patterns, panics, pedantic style (`[lints]` in `Cargo.toml`, `clippy.toml`) | `cargo clippy --all-targets --locked -- -D warnings` |
| cargo-deny | Advisories, licenses, banned crates, sources (`deny.toml`) | `cargo deny check` |
| actionlint | GitHub Actions syntax and shell | `actionlint` |
| zizmor | GitHub Actions security | `zizmor --pedantic .github` |

- Lints live in `Cargo.toml` `[lints]`, with `clippy::pedantic` as `warn` at `priority = -1`. ([Cargo `[lints]`](https://doc.rust-lang.org/cargo/reference/manifest.html#the-lints-section), [Microsoft M-STATIC-VERIFICATION](https://microsoft.github.io/rust-guidelines/guidelines/universal/#M-STATIC-VERIFICATION))
- Restriction lints are enabled one at a time, never the whole group (Clippy `blanket_clippy_restriction_lints`).
- To silence a lint, use `#[expect(clippy::…, reason = "…")]`, never `#[allow]`; `allow_attributes` enforces this. An expectation that stops firing becomes a warning. ([Reference: `expect`](https://doc.rust-lang.org/reference/attributes/diagnostics.html#the-expect-attribute), [Microsoft M-LINT-OVERRIDE-EXPECT](https://microsoft.github.io/rust-guidelines/guidelines/universal/#M-LINT-OVERRIDE-EXPECT))
- Crate-wide exceptions sit in `Cargo.toml` with a comment saying why.

## Tests

- **Every feature ships with tests, and every bug fix with a regression test** that fails before the fix and passes after it. A PR without one says why in its body. ([rustc dev guide: adding tests](https://rustc-dev-guide.rust-lang.org/tests/adding.html), [Software Engineering at Google, ch. 11: the Beyoncé Rule](https://abseil.io/resources/swe-book/html/ch11.html))
- Test through the public interfaces only: `canon validate` (fixture catalogs, JSON report, exit code) and the `canon serve` HTTP API. No tests of private helpers. ([Book 11.3](https://doc.rust-lang.org/book/ch11-03-test-organization.html#integration-tests), [Microsoft M-INTEGRATION-TESTS](https://microsoft.github.io/rust-guidelines/guidelines/libs/resilience/#M-INTEGRATION-TESTS))
- One behaviour per test, named as a sentence such as `symlinked_file_is_rejected`. Variants of one behaviour are `rstest` cases with descriptive names, not loops (project rule).
- Share setup, but keep each test's action and assertions inline (project rule).
- Expected values come from the spec or a literal, never recomputed the way the code does. ([Microsoft M-TAUTOLOGICAL-TESTS](https://microsoft.github.io/rust-guidelines/guidelines/ai/#M-TAUTOLOGICAL-TESTS))
- Red before green: write the failing test first, one behaviour at a time (project rule).
