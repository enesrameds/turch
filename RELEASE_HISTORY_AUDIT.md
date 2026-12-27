# TURCH Release History Audit

Date: 2026-12-13
Scope: `CHANGELOG.md`, `README.md`, `Cargo.toml`, `Cargo.lock`, version
constants, CLI version output, the website changelog and roadmap, and the
implementation reports.

## 1. Original release scope (0.1.0-beta)

Per the release entry in `CHANGELOG.md`, `0.1.0-beta` (released 2026-11-30) was
the first working beta:

- Lexer, recursive-descent parser, and structured AST.
- Two-phase static checker with return-path analysis.
- Tree-walking interpreter with block and function environments.
- Core types `Int`, `Float`, `String`, `Bool`, `Void`; variables, operators,
  `if`/`for`/`while`/`break`/`continue`, top-level functions with typed
  parameters, `print`.
- Checked arithmetic, division-by-zero handling, and span-carrying diagnostics.
- CLI: `run`, `check`, `version`, `help`, exit codes 0/1/2.
- Unit, language, and CLI tests; examples; a single-file documentation site
  with a browser playground; benchmark workloads.

Everything else in the tree was added after that release.

## 2. Verified release metadata

| Item | Value | Evidence |
| --- | --- | --- |
| Last published release | `0.1.0-beta` | `CHANGELOG.md`, website changelog |
| Release date | 2026-11-30 | Same |
| `Cargo.toml` version | `0.1.0-beta` | File; no release after the beta |
| `LANGUAGE_VERSION` | `0.1.0-beta` | `src/lib.rs` |
| CLI output | `turch 0.1.0-beta` | `turch version` |
| Git tags / history | None | The directory is not a git repository |

No later release exists. There is no evidence for any other version number or
release date, and none is invented here.

## 3. Incorrect historical presentation discovered

1. **`CHANGELOG.md`:** every post-beta section (Phase A-G, VM and toolchain,
   polyglot, audits, shared references) was nested under the
   `## 0.1.0-beta` heading, so the release appeared to contain features that
   did not exist on 2026-11-30. The "Known issues" list under the same heading
   described only the beta but read as current.
2. **Website changelog:** the same structure - post-beta sections inside the
   0.1.0-beta release, with an "Unreleased" stub at the bottom.
3. **Website roadmap:** "Implemented in 0.1.0-beta" listed features that were
   added later, the legend said "Implemented means the feature exists in
   0.1.0-beta", and the milestone section labeled 0.1.0-beta as "current".
4. **Roadmap 0.2 milestone:** claimed error values and an expanded standard
   library were "not implemented today", although they exist in the snapshot.
5. **`README.md`:** described the project as "Version `0.1.0-beta` ... a
   working compiler frontend and tree-walking interpreter", omitting the VM and
   polyglot work and implying the beta label covers the current tree.

No feature description was wrong in itself; the grouping and labels were.

## 4. Changes made

- `CHANGELOG.md` was restructured into:
  - `## Unreleased - current development snapshot` (no date, no version bump,
    grouped by feature area), and
  - `## 0.1.0-beta - 2026-11-30` containing only the original release content.
  All technical details were preserved; sections were moved, and a versioning
  note explains why the number is unchanged.
- The website changelog was reorganized the same way: the release section now
  holds only the original release, and the moved sections live under
  "Unreleased - current development snapshot". Its versioning note and the
  historical note on the beta's known issues were corrected.
- The roadmap legend, the implemented list heading, the milestone headings, and
  the 0.2 milestone text now distinguish released, unreleased, and proposed
  work. The CLI list includes `polyglot`.
- `README.md` now says the last published release is 0.1.0-beta and the tree is
  an unreleased development snapshot.
- `Cargo.toml`, `Cargo.lock`, `LANGUAGE_VERSION`, and the CLI output were **not**
  changed: no release was prepared.

## 5. Features whose implementation dates remain unknown

There is no git history, so no post-beta feature can be dated. This includes
structures, collections, enums, `Result`, closures, modules, the standard
library, the VM, `fmt`, `test`, polyglot scanning, the JavaScript/TypeScript/
Python adapters, callbacks, references, the persistent bridge, and the audits.
They are listed as Unreleased without dates. Only the beta release date is
known.

## 6. Unreleased feature inventory

Grouped as in the changelog:

- Language surface: structures and collections, enums and match, `Result` and
  `?`, closures and function types, `as` conversions.
- Modules: flat local imports, qualified calls, `E0240`-`E0242`.
- Standard library: `math`, `string`, `collections`, `io`, `time`, `system`.
- Tooling: experimental bytecode VM, `turch build`, `turch test`, `turch fmt`.
- Hardening: the 0.2 engineering audit fixes, depth limits, fuzz tests.
- Polyglot: marker scanning and extraction, mixed-syntax analysis, the bridge,
  the persistent bridge, host callbacks, shared references, and the
  JavaScript/TypeScript/Python adapters.
- Documentation and the website.

## 7. Recommended versioning strategy

Keep `0.1.0-beta` for the current tree until a release is deliberately
prepared, then publish **`0.2.0-beta`**: the changes since the beta are large
(new language features, tooling, and an experimental host-interop subsystem)
but the project is still not production-ready. A patch number (`0.1.1-beta`)
would misrepresent the scope.

This audit does **not** bump the version, tag anything, or create release
notes. That requires an explicit release decision.

## 8. Final consistency validation

- No post-beta feature remains under the 0.1.0-beta release entry in
  `CHANGELOG.md` or the website changelog.
- No invented date or release exists; the only date is 2026-11-30.
- Every moved section is preserved verbatim apart from its heading context.
- Version metadata is unchanged and consistent (`0.1.0-beta` everywhere).
- Commands executed:

```text
cargo fmt --check      clean
cargo check            clean
cargo test             all tests pass
cargo build --release  succeeded
node website/build.mjs          succeeded
node website/test-demo.mjs      all checks passed
```

Exact test counts are recorded in the final report of this session.
