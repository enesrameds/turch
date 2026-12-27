# Migration and compatibility notes

TURCH is pre-1.0. The current version is `0.1.0-beta`; the source tree contains
unreleased work. Treat compatibility as best-effort, not a guarantee.

## What is stable today

- **Diagnostic codes** are stable identifiers (`E0202`, `W0001`, ...). Messages
  and snippets may improve; the code should not change meaning.
- **Standard-library additions are additive.** Existing functions are not
  intended to be removed, but their error behavior can be refined (for example
  `json.at` now rejects negative indices).
- **Polyglot protocol version 1** is announced by `turch bridge` in its
  `hello` reply. Host code should check it.
- **CLI exit codes:** `0` success, `1` source/runtime error, `2` CLI or I/O
  error.
- **Dependency constraints** in `turch.pkg` are checked against the dependency's
  manifest version. Supported operators: `=`, `^` (same major, at least),
  `~` (same minor, at least), `>=`, `>`, `<=`, `<`; a bare version means exact.

## What is not stable

- **`.tbc` files** are a readable bytecode listing for inspection, not a stable
  binary format. Do not ship them as artifacts.
- **`turch.lock`** uses `lock-format 2`. Each entry records the package name,
  version, a 64-bit content hash, and an absolute path (the path is last, so it
  may contain spaces). It is still not portable across machines or operating
  systems.
- **Language details** can change as the Core Engineer completes the 100-phase
  program: generics, traits, module semantics, and polyglot adapters are still
  moving.
- **Tool output text** (help, lint, test summary) can change.

## Recording a change

When a change affects users, record it in `CHANGELOG.md` under `Unreleased`
with one of these labels:

```text
### Added
### Changed
### Fixed
### Deprecated
### Removed
### Compatibility
```

For a breaking change, include:

1. the old behavior and the new behavior;
2. a migration snippet;
3. the diagnostic code users will see;
4. whether the change is temporary (an experiment) or intended permanent.

## Checking a tree's actual behavior

Documentation can lag the implementation. Verify before relying on a claim:

```sh
turch version
turch --help
turch backends
cargo test
```

For language behavior, prefer `tests/conformance.rs` (the executable
specification) and the language reference in `docs/index.html`.

## Compatibility checklist for a release

- [ ] `cargo fmt --check`, `cargo check`, `cargo test` pass.
- [ ] Every example in `examples/` runs and its documented output matches.
- [ ] Every website snippet runs (`cargo test --test docs`).
- [ ] `docs/index.html` regenerated (`node website/build.mjs`).
- [ ] `CHANGELOG.md` has an Unreleased section.
- [ ] The language reference matches the code (especially modules and the
      standard-library table).
- [ ] Known limitations are still listed in `docs/COMPILER_LIMITATIONS.md`.

## Related

- [Troubleshooting](troubleshooting.md)
- [CLI usage](cli-usage.md)
- [Project structure](project-structure.md)
