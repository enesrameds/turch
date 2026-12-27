# TURCH Overnight Ecosystem Audit

Date: 2026-12-15
Auditor: Ecosystem Engineer (independent audit)
Scope: developer ecosystem, tooling, standard library, documentation, developer
experience.
Mode: **read-only**. No production source file was modified during this audit.
Only this report was created. Temporary probe files were written under
`%TEMP%\turch_*_audit`.

Confidence labels used per finding:

- **CONFIRMED** - reproduced by a command/test or directly evident in code.
- **SUGGESTION** - an improvement proposal, not a defect.
- **UNVERIFIED** - plausible but not measured in this session.

---

## 1. Method and inputs

Reviewed documents: `TURCH_CORE_INTEGRATION_REQUESTS.md`,
`TURCH_MULTI_AGENT_INTEGRATION.md`, `TURCH_100_PHASE_PROGRESS.md`,
`TURCH_ECOSYSTEM_PROGRESS.md`, `TURCH_LAB_PROGRESS.md`,
`TURCH_LAB_FINDINGS.md`, `TURCH_PACKAGE_MANAGER_DESIGN.md`, `README.md`,
`CHANGELOG.md`, and the website content pages.

Reviewed code: `src/cli.rs`, `src/repl.rs`, `src/lsp.rs`, `src/lint.rs`,
`src/package.rs`, `src/lib.rs`, `src/diagnostics.rs`, the standard-library
dispatch and signature table in `src/interpreter.rs` / `src/checker.rs`, the
test suites under `tests/`, and `lab/` reports.

Probes used the built `target/debug/turch.exe` against throwaway files. No
repository file was formatted, rewritten, or deleted.

## 2. Baseline

- Rust toolchain: stable (1.100.0 per core progress), Node 22, Python 3.12, gcc.
- At audit start the full `cargo test` was red only in the Python polyglot tests
  while the Core Engineer was editing `src/polyglot/python.rs` (in-flight work,
  documented by the Lab as transient).
- Targeted ecosystem suites (`stdlib`, `json`, `cli`, `cli_tools`, `package`,
  `lsp`, `conformance`) and the Lab crate were green when measured.
- Browser demo (`node website/test-demo.mjs`): all checks passed.
- The repository now has `git init` but **no commits**; every file is untracked.
  There is no diff/revert safety net for any agent.

---

## 3. Executive summary

The language core is in better shape than the ecosystem around it. Diagnostics
are strong, the interpreter is complete, and the test suite is broad. The
ecosystem has real features (`repl`, `lsp`, `lint`, `fmt`, `deps`, `clean`,
`native`, `backends`, polyglot) but three systemic problems dominate:

1. **The ecosystem is invisible or misdescribed.** The in-binary help lists 8
   commands and omits 8; the CLI reference page says half the toolchain does not
   exist; the README and Getting Started say there is no REPL, LSP, or package
   manager. This is the cheapest high-impact fix.
2. **Tooling exists but is not usable on real projects.** The LSP resolves
   imports from the server's working directory, not the document; the REPL
   cannot import the standard library and does not type-check; packages resolve
   dependencies that source files cannot import.
3. **The standard library has contract drift and no conformance suite.**
   `collections.contains(Map, key)` passes the checker and fails at runtime;
   `io.write_file` reports `Ok(0)`; `json.at` clamped negatives until IR-002.
   These are exactly the class of bug a data-driven conformance suite catches.

Top ten by practical impact:

| Rank | Finding | Severity |
| --- | --- | --- |
| 1 | ECO-019 LSP imports resolve from server CWD, not document | HIGH |
| 2 | ECO-028 package dependencies are not importable | HIGH |
| 3 | ECO-013 REPL cannot import the standard library | HIGH |
| 4 | ECO-014 REPL performs no static checking | HIGH |
| 5 | ECO-030 `deps --check` accepts a stale lock | HIGH |
| 6 | ECO-029 lock file is absolute-path and platform-bound | HIGH |
| 7 | ECO-041 stdlib checker/runtime contract drift | HIGH |
| 8 | ECO-051 CLI reference documents a different CLI | HIGH |
| 9 | ECO-054 language reference contradicts transitive imports | HIGH |
| 10 | ECO-001 CLI help hides half the commands | MEDIUM |

---

## 4. Findings

### 4.1 CLI consistency and usability

#### ECO-001 - In-binary help lists 8 of 16 entry points

- **Confidence:** CONFIRMED. **Severity:** MEDIUM. **Owner:** Ecosystem.
- **Files:** `src/cli.rs::print_help`, `src/cli.rs::run`.
- **Current:** help lists `run, check, build, test, fmt, polyglot, version,
  help`. The dispatcher also accepts `clean, native, backends, deps, repl, lint,
  lsp, bridge`.
- **Problem:** eight working commands are undiscoverable; the unknown-command
  message repeats the same stale list ("Expected `run`, `check`, ...").
- **Impact:** users conclude features do not exist (the website already says
  so). `bridge` is internal and may stay hidden; the other seven are user-facing.
- **Recommendation:** one command table (name, usage, summary, visibility) used
  by help, unknown-command errors, and a test that asserts every dispatched
  command is either listed or explicitly marked internal.
- **Depends on:** none.

#### ECO-002 - `--vm` is silently accepted by `check`

- **Confidence:** CONFIRMED. **Severity:** MEDIUM. **Owner:** Ecosystem.
- **Files:** `src/cli.rs::run_file_command`.
- **Current:** `--vm` is filtered out of the argument list for both `run` and
  `check`; `turch check --vm file.turch` succeeds and ignores the flag, and the
  flag may be repeated.
- **Problem:** a flag that changes nothing is accepted without a warning.
- **Impact:** misleading; users think `check --vm` validates VM compatibility.
- **Recommendation:** parse `--vm` only for `run`; reject unknown options per
  command; reject duplicates.
- **Depends on:** none.

#### ECO-003 - Unknown options are treated as file paths

- **Confidence:** CONFIRMED. **Severity:** MEDIUM. **Owner:** Ecosystem.
- **Files:** `src/cli.rs::run_file_command`, `one_file`.
- **Current:** `turch run --bogus file.turch` reports "accepts exactly one
  source file"; `turch fmt --check file.turch` reports the same.
- **Problem:** the error does not name the real mistake (an unsupported flag).
- **Impact:** confusing first-run experience and blocks scripts from failing
  clearly.
- **Recommendation:** per-command option parsing; an argument starting with `-`
  that is not a known option is `error: unknown option '--bogus'`.
- **Depends on:** none.

#### ECO-004 - No per-command help

- **Confidence:** CONFIRMED. **Severity:** MEDIUM. **Owner:** Ecosystem.
- **Files:** `src/cli.rs::run` (`help` rejects extra arguments).
- **Current:** `turch help run` is a usage error; `turch run --help` tries to
  open `--help` as a file.
- **Problem:** there is no way to learn one command's options.
- **Impact:** medium; the global help is also incomplete.
- **Recommendation:** `turch help <command>` and `<command> --help` print the
  command's usage, options, and exit codes.
- **Depends on:** ECO-001 command table.

#### ECO-005 - Polyglot usage strings omit implemented subcommands

- **Confidence:** CONFIRMED. **Severity:** LOW. **Owner:** Ecosystem.
- **Files:** `src/cli.rs::polyglot_command` (missing-subcommand error),
  `print_help`.
- **Current:** usage says `scan|check|extract|languages`; `build` and `run` are
  implemented and listed in the error only after an unknown subcommand.
- **Impact:** low; inconsistent messaging.
- **Recommendation:** derive all usage strings from the command table.
- **Depends on:** ECO-001.

#### ECO-006 - `bridge` accepts arguments silently

- **Confidence:** CONFIRMED. **Severity:** LOW. **Owner:** Ecosystem.
- **Files:** `src/cli.rs::bridge_command`.
- **Current:** `turch bridge --help` starts the bridge, prints nothing, and
  exits 0 when stdin is closed.
- **Problem:** an undocumented internal command behaves oddly when invoked by
  a person.
- **Impact:** low confusion.
- **Recommendation:** document it as internal, or reject arguments and print a
  one-line purpose when stdin is a terminal.
- **Depends on:** none.

#### ECO-007 - `fmt` has no check/stdin/multi-file mode and rewrites line endings

- **Confidence:** CONFIRMED. **Severity:** MEDIUM. **Owner:** Ecosystem.
- **Files:** `src/cli.rs::format_command`.
- **Current:** one file, rewritten in place; `source.lines()` plus a pushed
  `\n` converts CRLF to LF (measured: a CRLF file had 0 `\r` bytes after `fmt`);
  no `--check`.
- **Problem:** CI cannot enforce formatting without changing files; Windows
  files silently change line endings; editors and scripts have no stdin mode.
- **Impact:** medium for teams and Windows users.
- **Recommendation:** `fmt --check` (exit 1 when unformatted), `--stdin`,
  multiple paths/directories, preserve `\r\n` when the input uses it.
- **Depends on:** ECO-008.

#### ECO-008 - Formatter refuses files with type errors

- **Confidence:** CONFIRMED. **Severity:** MEDIUM. **Owner:** Ecosystem.
- **Files:** `src/cli.rs::format_command` (calls `compile_file`, which runs the
  checker).
- **Current:** a syntactically valid file with a type error is not formatted.
- **Problem:** formatting is coupled to type checking; editors format while
  code is being written, often before it type-checks.
- **Impact:** medium.
- **Recommendation:** format after lexing/parsing only; report syntax errors,
  ignore semantic ones (optionally warn).
- **Depends on:** none (parser API already public).

#### ECO-009 - Test runner shares state and aborts at the first failure

- **Confidence:** CONFIRMED. **Severity:** MEDIUM. **Owner:** Ecosystem.
- **Files:** `src/cli.rs::test_command`.
- **Current:** all `test_*` calls are appended to one program and run once. A
  runtime error in the first test stops the rest (measured: `test_second` never
  ran after a division by zero). Top-level state is shared; tests in imported
  modules are not discovered; no filter or listing.
- **Problem:** the runner is not a test framework.
- **Impact:** medium; one broken test hides the others.
- **Recommendation:** run each test in its own session (or catch per test),
  report a summary (`N passed, M failed`), add `--filter` and `--list`, and
  discover tests in modules.
- **Depends on:** interpreter API for isolated runs.

#### ECO-010 - `build` has no output option and artifacts live next to sources

- **Confidence:** CONFIRMED. **Severity:** LOW. **Owner:** Ecosystem.
- **Files:** `src/cli.rs::build_command`, `clean_command`.
- **Current:** `<source>.tbc` next to the source; `clean` removes by suffix.
- **Impact:** low; `.tbc` files pollute source trees and need the heuristic.
- **Recommendation:** `build --out <path>` and a default project build
  directory; keep the current default for compatibility.
- **Depends on:** workspace layout decision (ECO-033).

#### ECO-011 - No program arguments (`system.args` is always empty)

- **Confidence:** CONFIRMED. **Severity:** MEDIUM. **Owner:** Ecosystem + Core
  (CI-002).
- **Files:** `src/interpreter.rs` (`("system", "args")`), `src/cli.rs`
  (`run` rejects extra arguments).
- **Current:** `system.args()` is typed `[String]` and returns `[]`;
  `turch run app.turch -- a b` is a usage error.
- **Impact:** real command-line applications cannot be written.
- **Recommendation:** accept `--` arguments in `run` and pass them through
  `Interpreter`/`Session` (design in CI-002).
- **Depends on:** Core approval of the interpreter constructor change.

### 4.2 REPL

#### ECO-013 - Imports are rejected in the REPL

- **Confidence:** CONFIRMED. **Severity:** HIGH. **Owner:** Ecosystem.
- **Files:** `src/repl.rs`, `src/interpreter.rs::Session::eval_render`
  (`Item::Import` -> `E0400`).
- **Current:** `import math` prints `E0400 Imports are not available inside a
  REPL session`; the next line then fails with `Undefined variable math.abs`.
- **Problem:** the standard library cannot be used interactively at all.
- **Impact:** high; the REPL is the primary exploratory tool and is crippled.
- **Recommendation:** `Session` already has `stdlib_aliases`; register standard
  library imports the same way `load_source` does. Local file imports can
  follow later.
- **Depends on:** none for stdlib imports.

#### ECO-014 - The REPL does not type-check

- **Confidence:** CONFIRMED. **Severity:** HIGH. **Owner:** Ecosystem.
- **Files:** `src/repl.rs`, `Session::eval_render`.
- **Current:** snippets are parsed and executed directly. `let x: Int = "not
  an int"` succeeds; the error appears later as `E0315 Runtime type error:
  operator '+' received String and Int` with "The static checker normally
  prevents this error."
- **Problem:** annotation and type errors are accepted and surface far from
  their cause.
- **Impact:** high; the interactive experience teaches wrong behavior.
- **Recommendation:** keep a persistent checker environment across lines (or
  check each snippet against previously accumulated declarations) before
  execution. At minimum, honor `let` annotations at runtime and reject
  obviously invalid statements.
- **Depends on:** checker incremental API (Core integration request).

#### ECO-015 - No multiline input

- **Confidence:** CONFIRMED. **Severity:** MEDIUM. **Owner:** Ecosystem.
- **Files:** `src/repl.rs`.
- **Current:** one line per snippet. Pasting a function body produces
  `E0102 expected }`, then executes the body lines separately
  (`Undefined variable a`), then `E0101` for `}`.
- **Problem:** functions, structs, and match blocks cannot be entered naturally;
  failed fragments cascade into unrelated errors.
- **Impact:** medium-high for daily use.
- **Recommendation:** continue reading while braces/parens/strings are
  unbalanced; show a continuation prompt; discard the whole fragment on error.
- **Depends on:** none.

#### ECO-016 - Minimal command set and no history/completion

- **Confidence:** CONFIRMED. **Severity:** MEDIUM. **Owner:** Ecosystem.
- **Files:** `src/repl.rs`.
- **Current:** `:help`, `:quit`, `:reset` only; no `:load`, `:type`, `:doc`,
  `:history`; no tab completion; no history file.
- **Impact:** medium.
- **Recommendation:** add `:type <expr>`, `:load <file>`, `:history`, and a
  persisted history file; completion can reuse the LSP completion source.
- **Depends on:** ECO-014 for `:type`.

#### ECO-017 - REPL exit code is always 0

- **Confidence:** CONFIRMED. **Severity:** LOW. **Owner:** Ecosystem.
- **Files:** `src/repl.rs::run` returns 0 unconditionally.
- **Problem:** piped scripts that error still report success.
- **Recommendation:** return 1 if any snippet failed in non-interactive mode
  (or add `--strict`).
- **Depends on:** none.

### 4.3 LSP

#### ECO-019 - Import resolution ignores the document URI

- **Confidence:** CONFIRMED. **Severity:** HIGH. **Owner:** Ecosystem.
- **Files:** `src/lsp.rs::publish_diagnostics` -> `crate::check_source(text)` ->
  `compile(source)` -> `lib.rs::compile` uses `current_dir()`.
- **Current:** a document `main.turch` next to `helper.turch` reports
  `E0241 Module 'helper' not found (Expected file C:\...\turch\helper.turch)`
  when the server runs from the repository root.
- **Problem:** diagnostics depend on where the server process was started, not
  on the file being edited.
- **Impact:** high; any project with imports gets false errors in the editor.
- **Recommendation:** derive the base directory from the document URI and use a
  check API that takes a path (for example `check_file` on a real file, or a
  new `check_source_at(text, base)`).
- **Depends on:** a small Core module-loader API (CI-003 is related).

#### ECO-020 - No completion

- **Confidence:** CONFIRMED. **Severity:** MEDIUM. **Owner:** Ecosystem.
- **Files:** `src/lsp.rs`.
- **Current:** `textDocument/completion` returns `-32601`.
- **Recommendation:** complete keywords, local declarations from the AST,
  standard-library module members after `alias.`, and struct fields after `.{`.
- **Depends on:** a symbol extraction pass (can be AST-only).

#### ECO-021 - Missing core editor features

- **Confidence:** CONFIRMED. **Severity:** MEDIUM. **Owner:** Ecosystem.
- **Files:** `src/lsp.rs`.
- **Current:** no document symbols, formatting, references, rename, code
  actions, signature help, or semantic tokens. `textDocument/formatting`
  returns `-32601` even though `turch fmt` exists.
- **Recommendation:** prioritize formatting (reuse the formatter), document
  symbols, and references/rename using the AST.
- **Depends on:** formatter decoupled from the checker (ECO-008).

#### ECO-022 - Document lifecycle is incomplete

- **Confidence:** CONFIRMED. **Severity:** MEDIUM. **Owner:** Ecosystem.
- **Files:** `src/lsp.rs::run`, `documents` map.
- **Current:** `didClose` and `didSave` are ignored; the document stays in the
  map, and a hover after `didClose` still answered (measured). No version
  tracking, no incremental sync (capability is full sync, which matches the
  handler).
- **Impact:** stale documents answer requests; memory grows.
- **Recommendation:** handle `didClose` (remove), track versions, ignore stale
  changes.
- **Depends on:** none.

#### ECO-023 - Hover and definition are textual heuristics

- **Confidence:** CONFIRMED. **Severity:** MEDIUM. **Owner:** Ecosystem.
- **Files:** `src/lsp.rs::hover`, `definition`, `declaration_kind`.
- **Current:** hover scans the whole document for `"keyword word"` and can label
  a keyword (`return`) as an identifier (measured). Definition searches for the
  literal `" word "`; a function declaration `fn f(` has no trailing space, so
  function definitions are not found. Comments and strings are not excluded, and
  there is no scope awareness.
- **Recommendation:** build a symbol table from the AST (name, kind, span,
  scope) and answer from it; add tests for functions, parameters, fields, and
  shadowing.
- **Depends on:** none.

#### ECO-024 - Minimal protocol metadata

- **Confidence:** CONFIRMED. **Severity:** LOW. **Owner:** Ecosystem.
- **Files:** `src/lsp.rs::run`.
- **Current:** no `serverInfo`, no workspace folders, no shutdown state, no
  `$/cancelRequest` handling, no `textDocument/didChange` version check.
- **Recommendation:** add `serverInfo` and honor workspace folders for import
  roots.
- **Depends on:** ECO-019.

#### ECO-025 - Diagnostics are error-only and lose structure

- **Confidence:** CONFIRMED. **Severity:** LOW. **Owner:** Ecosystem.
- **Files:** `src/lsp.rs::publish_diagnostics`.
- **Current:** severity is always 1; lint warnings are not published; related
  locations, notes, and suggestions are flattened into the message; no tags or
  code descriptions.
- **Recommendation:** map `Severity` to the LSP enum, publish lint warnings,
  map `related` to `relatedInformation`, and expose suggestions as code
  actions.
- **Depends on:** diagnostics API (already has the fields).

### 4.4 Formatter and linter

#### ECO-026 - Formatter is a re-indenter, not a formatter

- **Confidence:** CONFIRMED. **Severity:** MEDIUM. **Owner:** Ecosystem.
- **Files:** `src/cli.rs::format_command`, `indentation_info`.
- **Current:** brace-depth indentation only, using `trim()` per line. It is
  idempotent (measured) and correctly ignores braces in strings/comments, but it
  has no continuation indent for multi-line arrays, argument lists, or map
  literals, no spacing normalization, and no blank-line policy. There are no
  unit tests for `indentation_info`; one CLI test covers the basic case.
- **Recommendation:** AST-aware formatting with golden tests (input/expected
  pairs), a `--check` mode, and explicit rules documented in a formatter guide.
- **Depends on:** ECO-008.

#### ECO-027 - Linter has a single rule

- **Confidence:** CONFIRMED. **Severity:** MEDIUM. **Owner:** Ecosystem.
- **Files:** `src/lint.rs`.
- **Current:** only `W0001` (unreachable statement after return/break/continue).
  A probe with an unused variable, `if x == x`, and a shadowed name produced
  "No lint warnings".
- **Problem:** the linter does not deliver practical value yet.
- **Recommendation:** add rules in priority order: unused local variable,
  self-comparison, unreachable after `if`/`else` that both return, empty block,
  shadowed variable, unused function, constant condition. Add `--deny-warnings`
  and a rule list (`turch lint --rules`).
- **Depends on:** none (AST-only rules).

### 4.5 Package manager

#### ECO-028 - Dependencies are resolved but not importable

- **Confidence:** CONFIRMED. **Severity:** HIGH. **Owner:** Ecosystem + Core
  (CI-003).
- **Files:** `src/package.rs`, `src/lib.rs::load_source`, `src/cli.rs`.
- **Current:** in a project with `dependency lib = ../lib`, `turch deps`
  succeeds, but `import util` (a file in `lib/`) fails with `E0241 Module 'util'
  not found`.
- **Problem:** the package manager has no effect on compilation.
- **Impact:** high; packages are bookkeeping only.
- **Recommendation:** resolve the manifest in `run`/`check`/`build`/`test` and
  add dependency roots (`<dep>/src`, `<dep>`) to the import search path.
- **Depends on:** Core agreement on the module-loader API (CI-003).

#### ECO-029 - Lock file is absolute-path and platform-bound

- **Confidence:** CONFIRMED. **Severity:** HIGH. **Owner:** Ecosystem.
- **Files:** `src/package.rs::lock_text`, `write_lock`, `verify_lock`.
- **Current:** lines contain canonical absolute paths, on Windows with the
  `\\?\` verbatim prefix:
  `package lib \\?\C:\Users\...\lib e23566b3ba0d08b0`.
- **Problem:** a lock file cannot move between machines, directories, or
  operating systems. The directory hash also depends on recursively collected
  file paths sorted by string; `\` vs `/` changes the sort order, so the same
  content can hash differently on Windows and Linux.
- **Impact:** high for reproducible and shared builds.
- **Recommendation:** store paths relative to the lock root with `/` separators,
  sort by a platform-independent relative key, add a lock format version, and
  test a copied project directory (and ideally a path with spaces).
- **Depends on:** none.

#### ECO-030 - `deps --check` accepts a stale lock

- **Confidence:** CONFIRMED. **Severity:** HIGH. **Owner:** Ecosystem.
- **Files:** `src/package.rs::verify_lock`.
- **Current:** verification iterates only over entries recorded in the lock. After
  adding `dependency b = ../b` to the manifest, `turch deps --check` printed
  "Dependencies are up to date" (exit 0); `b` is absent from the lock.
- **Problem:** the check cannot detect added, removed, or renamed dependencies.
- **Impact:** high; false confidence in reproducibility.
- **Recommendation:** re-resolve the manifest (or at least compare the manifest
  graph) and compare name/path/version sets against the lock before hashing.
- **Depends on:** ECO-029 for a stable comparison key.

#### ECO-031 - No version constraints

- **Confidence:** CONFIRMED. **Severity:** MEDIUM. **Owner:** Ecosystem.
- **Files:** `src/package.rs::Manifest::parse`.
- **Current:** `dependency lib = ../lib ^1.0.0` treats `../lib ^1.0.0` as the
  path and fails with `Dependency 'lib' not found at '.\../lib ^1.0.0'`.
- **Problem:** the design document promises `^`, `=`, `>=` constraints, but the
  parser has no syntax for them and never checks the dependency's `version`.
- **Recommendation:** parse `<path> [constraint]`, implement a small semver
  comparator, and check the resolved manifest version; record the exact version
  in the lock.
- **Depends on:** ECO-029 (lock format).

#### ECO-032 - Integrity and durability are weak

- **Confidence:** CONFIRMED (code). **Severity:** MEDIUM. **Owner:** Ecosystem.
- **Files:** `src/package.rs::hash_directory`, `write_lock`.
- **Current:** FNV-1a 64-bit over `.turch` files only (other files ignored);
  the manifest is included only indirectly (it is not a `.turch` file, so editing
  `turch.pkg` does not change a dependency's hash); the lock is written with
  `fs::write` (not atomic).
- **Problem:** accidental or malicious changes outside `.turch` files, or to the
  manifest, are invisible; a crash can truncate the lock.
- **Recommendation:** hash all package files plus the normalized manifest,
  document the non-cryptographic limit, write via temp file + rename, and move
  to SHA-256 before any registry exists.
- **Depends on:** none.

#### ECO-033 - No workspace support

- **Confidence:** CONFIRMED. **Severity:** MEDIUM. **Owner:** Ecosystem.
- **Files:** `src/package.rs`, `src/cli.rs`.
- **Current:** `workspace = true` or `member = ...` are "unknown key" errors.
  There is no shared lock, no member discovery, no workspace commands.
- **Recommendation:** add a workspace root section, one lock for the workspace,
  and `turch workspace list|check|test`.
- **Depends on:** ECO-029/031.

#### ECO-034 - No cache, registry, or dependency management commands

- **Confidence:** CONFIRMED. **Severity:** MEDIUM. **Owner:** Ecosystem.
- **Files:** `src/package.rs`, `src/cli.rs`.
- **Current:** only `deps [--check]`. No `add`, `remove`, `update`, `install`,
  `publish`, no cache, no registry. Every `deps` run re-walks and re-hashes the
  whole tree.
- **Context:** the design document deliberately defers registry and cache. This
  is a known gap, not a hidden defect.
- **Recommendation:** implement `turch add <name> --path <dir>` and
  `turch remove`, plus a lock fast path; keep the registry explicitly out of
  scope until it is designed.
- **Depends on:** ECO-029.

#### ECO-035 - Manifest parser is permissive in places

- **Confidence:** CONFIRMED (code). **Severity:** LOW. **Owner:** Ecosystem.
- **Files:** `src/package.rs::Manifest::parse`.
- **Current:** empty `name`/`version` are accepted; there are no sections; inline
  comments become part of values; quotes are stripped with `trim_matches('"')`
  (all leading/trailing quotes); duplicate `name` lines silently keep the last
  value.
- **Recommendation:** validate required keys, reject duplicates, document the
  grammar, and keep unknown keys as errors (already correct).

### 4.6 Module and import resolution

#### ECO-036 - Flat sibling-only imports

- **Confidence:** CONFIRMED. **Severity:** MEDIUM. **Owner:** Ecosystem + Core.
- **Files:** `src/lib.rs::load_source`.
- **Current:** `import name` resolves only `<dir-of-file>/name.turch`. A file in
  `sub/` cannot import `../shared`. Module names are a single identifier; there
  is no `foo.bar`, no selective import, no visibility.
- **Impact:** medium; real project layouts are impossible without flattening.
- **Recommendation:** add search paths (CI-003) and later dotted module paths.
- **Depends on:** Core loader API.

#### ECO-037 - The standard library shadows local modules

- **Confidence:** CONFIRMED. **Severity:** MEDIUM. **Owner:** Ecosystem.
- **Files:** `src/lib.rs::load_source` (`STDLIB_MODULES` checked before the file).
- **Current:** with a local `math.turch`, `import math` still binds the standard
  library (measured: local `local_math` was unreachable, `math.abs(-1)` worked).
- **Problem:** a project cannot name a module `math`, `string`, `json`, etc.
- **Recommendation:** prefer a local file when it exists (with a warning), or
  require an explicit `import std.math`; document the rule.
- **Depends on:** a compatibility decision (could break existing programs).

#### ECO-038 - The standard-library module list is hardcoded in the loader

- **Confidence:** CONFIRMED. **Severity:** LOW. **Owner:** Core + Ecosystem.
- **Files:** `src/lib.rs::STDLIB_MODULES`.
- **Current:** ten names; adding a module requires editing the loader.
- **Recommendation:** expose a registry from the stdlib module and query it.
- **Depends on:** CI-001 ownership decision.

#### ECO-039 - Circular import detection is solid

- **Confidence:** CONFIRMED. **Severity:** INFORMATIONAL (positive).
- **Files:** `src/lib.rs::load_path`.
- **Evidence:** `a imports b, b imports a` -> `E0240 Circular import of 'a.turch'`
  with a help line, exit 1. Duplicate aliases and alias/file conflicts are also
  rejected (`E0207`).

### 4.7 Standard library

#### ECO-041 - Checker/runtime contract drift

- **Confidence:** CONFIRMED. **Severity:** HIGH. **Owner:** Ecosystem (with
  Core review of shared files).
- **Files:** `src/checker.rs` (`collections.contains` special case),
  `src/interpreter.rs` (`call_stdlib`).
- **Evidence:** `collections.contains(Map["a": 1], "a")` passes the checker
  (it maps `Map` to its key type) and fails at runtime with
  `E0336 'collections.contains' expects a collection and a value`.
- **Problem:** the signature table and the implementation are maintained
  separately with no contract test.
- **Recommendation:** implement the Map arm (search keys) and add a
  data-driven conformance test that calls every registered function with valid
  and invalid argument shapes.
- **Depends on:** CI-001.

#### ECO-042 - `io.write_file` reports `Ok(0)`

- **Confidence:** CONFIRMED. **Severity:** MEDIUM. **Owner:** Ecosystem.
- **Files:** `src/interpreter.rs` (`("io", "write_file")`).
- **Evidence:** writing `"hello"` printed `Ok(0)`.
- **Problem:** the `Int` payload looks like a byte count but is always zero.
- **Recommendation:** return the number of bytes written (5), or change the
  signature to `Result[Void, String]`.

#### ECO-043 - `system.args` is a stub

- **Confidence:** CONFIRMED. **Severity:** MEDIUM. **Owner:** Ecosystem + Core.
- **Files:** `src/interpreter.rs` (`("system", "args")`).
- **Evidence:** prints `[]` even though the checker promises `[String]`.
- **Recommendation:** see CI-002. Until then, the docs correctly say arguments
  are not passed (language reference only), but the API shape is misleading.

#### ECO-044 - Inconsistent error styles

- **Confidence:** CONFIRMED (code + probes). **Severity:** MEDIUM.
  **Owner:** Ecosystem.
- **Current:** recoverable failures return `Result` (`io.read_file`,
  `json.get`, `string.parse_int`), while others raise a fatal diagnostic
  (`math.sqrt(-1)`, `path.file_name("a/")`, `string.repeat("x", -1)`,
  `collections.sum(["a"])`), and `path.exists` returns `Bool`.
- **Problem:** a caller cannot predict whether a bad input is catchable.
- **Recommendation:** write and apply a stdlib rule: `Result` for invalid
  user/input data, diagnostic for programmer contract violations (wrong types);
  make the choice per function explicit in the reference.

#### ECO-045 - Naming and shape inconsistencies

- **Confidence:** CONFIRMED. **Severity:** MEDIUM. **Owner:** Ecosystem.
- **Examples:** `string.length(String)` vs `collections.len` (which rejects
  `String`); `math.sqrt(Int) -> Int` (floor) while `floor/ceil/round` take
  `Float` and return `Int`; `math.abs/min/max/pow` are Int-only although `Float`
  exists; `testing.assert_eq` is Int-only while `assert_eq_str` exists for
  strings; `print` is a bare builtin with no `io` namespace.
- **Recommendation:** publish a stdlib style guide (naming, error style,
  polymorphic helpers) and add aliases before renaming.

#### ECO-046 - API coverage gaps

- **Confidence:** CONFIRMED (function list inspected). **Severity:** MEDIUM.
  **Owner:** Ecosystem.
- **Missing highlights:**
  - `string`: join, lines, chars, pad_start/end, count, last_index_of,
    trim_start/end, is_empty, Unicode predicates (`is_alphabetic`, `is_numeric`,
    `is_whitespace`), reverse.
  - `collections`: sort, first, last, index_of, min/max, unique, take/skip,
    map keys/values for maps.
  - `math`: gcd, lcm, positive modulo, is_prime, integer/float conversions,
    float sqrt/pow, constants.
  - `time`: sleep, monotonic clock, ISO format/parse.
  - `io`: append, remove, create_dir, list_dir, stdin/read_line.
  - `path`: is_absolute, is_file, is_dir, with_extension, list_dir.
  - `system`: environment variables, current directory, exit code.
  - `testing`: equality for Bool/Float/collections, expected-failure support.
- **Recommendation:** implement in the priority order above with tests; each
  needs an interpreter arm and a checker signature (CI-001).

#### ECO-047 - JSON API is string-centric and uses a TURCH-specific encoding

- **Confidence:** CONFIRMED (code). **Severity:** MEDIUM. **Owner:** Ecosystem.
- **Files:** `src/interpreter.rs::value_to_json`, `("json", ...)` arms.
- **Current:** `stringify` renders `Result` as `{"ok":...,"value":...}`,
  `Option` as `{"option":...}`, enums as
  `{"enum":...,"variant":...,"payload":[...]}`; Map keys are stringified (an
  `Int` key `1` and a `String` key `"1"` are indistinguishable); no generic
  parse back to a value; `get` returns a rendered string that must be parsed
  again.
- **Problem:** no clear serialization contract or round trip.
- **Recommendation:** document the encoding as the TURCH wire format and add a
  `json.parse`/typed accessor design (phase 78), or restrict stringify to plain
  JSON values and add explicit enum/Result helpers.

#### ECO-048 - No standard-library conformance suite

- **Confidence:** CONFIRMED. **Severity:** MEDIUM. **Owner:** Ecosystem.
- **Files:** `tests/stdlib.rs` (14 hand-written tests), `src/checker.rs` table,
  `src/interpreter.rs` arms.
- **Problem:** coverage is by example, not by contract; ECO-041 and ECO-042
  slipped through.
- **Recommendation:** a table-driven suite with one entry per registered
  `module.member`: valid call(s), wrong arity, wrong type, boundary values, and
  expected error style. A test can enumerate the checker's registry if it is
  exposed (needs a small Core hook) or a maintained list otherwise.

#### ECO-049 - `ErrorContext` is not nameable in source

- **Confidence:** CONFIRMED (code). **Severity:** LOW. **Owner:** Ecosystem.
- **Current:** `error.context` returns a struct named `ErrorContext`, but no
  `StructDecl` for it is registered, so a user cannot annotate a variable with
  that type; only inference works.
- **Recommendation:** declare it in the stdlib surface (checker) or return a
  `Map[String, String]`.

#### ECO-050 - `time.now` is wall-clock only

- **Confidence:** CONFIRMED. **Severity:** LOW. **Owner:** Ecosystem.
- **Current:** milliseconds since the Unix epoch; no monotonic clock, no sleep,
  no formatting. Benchmarks or timeouts cannot be written portably.
- **Recommendation:** add `time.monotonic_ms()`, `time.sleep(ms)`,
  `time.format_iso(ms)` / `time.parse_iso(text)` (UTC, no external crate).

### 4.8 Documentation

#### ECO-051 - CLI reference describes a different CLI

- **Confidence:** CONFIRMED. **Severity:** HIGH. **Owner:** Ecosystem.
- **Files:** `website/content/cli.html`.
- **Current:** "The beta CLI has seven commands"; the page ends with "Commands
  that do not exist: repl, new, init, doc, add, update, clean, install, publish,
  and lsp" and "TURCH has no package manager or language server command."
  In reality `repl`, `clean`, `lsp`, `lint`, `deps`, `native`, `backends`, and
  `bridge` exist; `new`, `init`, `doc`, `add`, `update`, `install`, `publish`
  do not.
- **Impact:** high; this is the authoritative CLI reference.
- **Recommendation:** rewrite from the command table (ECO-001), and add a test
  that the page mentions every user-facing command.

#### ECO-052 - README contradicts the toolchain

- **Confidence:** CONFIRMED. **Severity:** MEDIUM. **Owner:** Ecosystem.
- **Files:** `README.md` lines ~155 and ~172.
- **Current:** stdlib list omits `path`, `testing`, `json`, `error`; "What is
  not implemented" lists a REPL, an LSP, and a package manager.
- **Recommendation:** update both lists; link the package design and the LSP
  limits.
- **Note:** the CLI table in the README is already accurate.

#### ECO-053 - Getting Started is stale

- **Confidence:** CONFIRMED. **Severity:** MEDIUM. **Owner:** Ecosystem.
- **Files:** `website/content/getting-started.html`.
- **Current:** "no REPL", "no package manager or dependency resolution",
  stdlib list without `json`/`error`, no mention of `repl`, `lsp`, `lint`,
  `deps`, `clean`, `native`, or `backends`.
- **Recommendation:** update the limits list and add a "daily workflow" section
  (`run`, `check`, `fmt`, `lint`, `test`, `repl`, `lsp`).

#### ECO-054 - Language reference contradicts transitive imports

- **Confidence:** CONFIRMED. **Severity:** HIGH. **Owner:** Ecosystem (content)
  + Core (confirm semantics).
- **Files:** `website/content/language-reference.html` (modules section, ~line
  180).
- **Current:** "A module that contains its own imports is rejected with
  `E0242`; imports are not transitive."
- **Reality:** `src/lib.rs` explicitly flattens nested modules and stdlib aliases
  ("Imports are transitive"), `README.md` says imports are transitive, and the
  Core progress notes `E0242` is retired.
- **Recommendation:** rewrite the section from `tests/modules.rs` behavior:
  transitive flattening, alias uniqueness (`E0207`), cycles (`E0240`), and
  module-level structure/enum visibility limits.

#### ECO-055 - Home and roadmap pages understate the toolchain

- **Confidence:** CONFIRMED. **Severity:** MEDIUM. **Owner:** Ecosystem.
- **Files:** `website/content/home.html` ("No package manager yet", "Package
  manager and tooling: Planned"), `website/content/roadmap.html` ("Package
  manager, LSP ... there is no package manager or language server").
- **Recommendation:** distinguish "prototype exists" (deps, LSP) from "mature"
  with the existing status vocabulary.

#### ECO-056 - No user-facing docs for the newer tools

- **Confidence:** CONFIRMED. **Severity:** MEDIUM. **Owner:** Ecosystem.
- **Current:** no documentation for `repl`, `lint`, `lsp`, `deps`, `clean`,
  `native`, `backends`, `turch.pkg`, workspaces, or `tests/` workflows on the
  website (only README mentions some).
- **Recommendation:** add CLI reference entries, a package-manager page, and a
  tooling page; keep the 10-page count rule in `tests/docs.rs` in mind (the test
  must be updated when pages are added).

#### ECO-057 - Only website snippets are validated

- **Confidence:** CONFIRMED. **Severity:** MEDIUM. **Owner:** Ecosystem.
- **Files:** `tests/docs.rs` (validates `website/snippets/*.turch` and
  directives), `README.md`, `website/content/language-reference.html`.
- **Problem:** fenced code in the README and inline `<pre>` examples in the
  reference/tour are not executed, so they can drift (ECO-054 proves they do).
- **Recommendation:** move every runnable example into `website/snippets/` and
  reference it by directive, or add a test that extracts fenced TURCH blocks
  from the README and runs them.

#### ECO-058 - Missing learning material

- **Confidence:** CONFIRMED. **Severity:** LOW. **Owner:** Ecosystem.
- **Current:** no troubleshooting guide, no project/module tutorial, no package
  manager guide, no standalone stdlib reference page, no real-world tutorial.
- **Recommendation:** add them in that order; the language tour already covers
  the core.

#### ECO-059 - Generated site freshness is not checked

- **Confidence:** CONFIRMED (observation). **Severity:** LOW. **Owner:**
  Ecosystem.
- **Current:** `docs/index.html` is committed generated output; rebuilding needs
  Node; nothing verifies it matches `website/`. It is currently newer than the
  content files, so it looks current, but a future content edit can silently
  leave it stale.
- **Recommendation:** a CI check that regenerates to a temp path and compares,
  or stop committing the artifact.

### 4.9 Examples and tutorials

#### ECO-060 - Examples are small and narrow

- **Confidence:** CONFIRMED. **Severity:** MEDIUM. **Owner:** Ecosystem.
- **Files:** `examples/*.turch` (9 files), validated by
  `tests/language.rs::executable_examples_match_expected_output`.
- **Current:** language basics only. No multi-file project, no CLI tool, no
  JSON/file processing, no stdlib showcase beyond collections, no package
  example.
- **Recommendation:** add `examples/apps/` with a CLI-style calculator, a JSON
  report generator, a file processor, and a modular two-package project; keep
  each runnable and asserted in tests.

### 4.10 Installation and first-run experience

#### ECO-061 - No distribution or editor packaging

- **Confidence:** CONFIRMED. **Severity:** MEDIUM. **Owner:** Ecosystem.
- **Current:** build from source only. No prebuilt binaries, installer,
  `cargo install` instruction, shell completion, man page, VS Code extension,
  syntax highlighting grammar, or LSP client configuration.
- **Impact:** medium; onboarding requires Rust, and the LSP is unusable
  without manual editor setup.
- **Recommendation:** document `cargo install --path .`; ship a minimal VS Code
  extension (LSP client + TextMate grammar); add release artifacts when the
  project is ready.
- **Depends on:** LSP maturity (ECO-019/020).

#### ECO-062 - No repository tooling configuration

- **Confidence:** CONFIRMED. **Severity:** LOW. **Owner:** Ecosystem.
- **Current:** no `.gitattributes` (line-ending policy), `rustfmt.toml`,
  `clippy.toml`, `rust-toolchain.toml`, `.editorconfig`, or CI workflow.
- **Recommendation:** add them; they are small and prevent line-ending and
  toolchain drift, especially with multiple agents.

### 4.11 Error-message quality

#### ECO-063 - BOM appears in the diagnostic snippet

- **Confidence:** CONFIRMED. **Severity:** MEDIUM. **Owner:** Core
  (lexer/diagnostics).
- **Files:** `src/diagnostics.rs::render_snippet` (the BOM is part of the first
  line and counted as a character).
- **Evidence:** `error[E0202] ... type.turch:1:15` with line content shown as
  `﻿let x: Int = "s"` (invisible BOM) and the caret shifted one column.
- **Recommendation:** strip a leading UTF-8 BOM from the displayed line and from
  column computation (the lexer already accepts it).
- **Note:** filed as a Core observation; not modified here.

#### ECO-064 - Runtime errors have no call stack

- **Confidence:** CONFIRMED. **Severity:** MEDIUM. **Owner:** Core
  (interpreter) + Ecosystem (presentation).
- **Evidence:** division by zero inside `inner()` called from `outer()` reports
  only the expression span in `inner`; no frames.
- **Recommendation:** carry a call-frame stack in the interpreter and render it
  under the primary diagnostic (`= note: called from outer at ...`).
- **Depends on:** Core interpreter change.

#### ECO-065 - Tool errors are unstructured strings

- **Confidence:** CONFIRMED. **Severity:** LOW. **Owner:** Ecosystem.
- **Current:** `turch deps --check` without a lock prints the raw OS message
  (`Cannot read '.\turch.lock': <locale-dependent os error>`); package errors
  are `String`; LSP errors are `String`; CLI usage errors have no codes.
- **Recommendation:** give tool errors stable codes (like `E`/`W` diagnostics)
  and actionable help lines.
- **Depends on:** none.

#### ECO-066 - Compiler diagnostics are a strength

- **Confidence:** CONFIRMED. **Severity:** INFORMATIONAL (positive).
- **Evidence:** `E0202` shows expected/found types and a help line; `E0213`
  explains return paths; `E0301` points at the divisor; structured `related` and
  `suggestion` fields exist and are rendered.

### 4.12 Developer tooling integration

#### ECO-067 - No editor integration exists

- **Confidence:** CONFIRMED. **Severity:** MEDIUM. **Owner:** Ecosystem.
- **Current:** the LSP server has no client extension, no grammar, and no
  instructions for editors beyond `turch lsp` in the README.
- **Recommendation:** ship a VS Code extension directory (`client` + grammar)
  and document Neovim/Helix configuration.
- **Depends on:** ECO-019/020.

#### ECO-068 - No CI pipeline

- **Confidence:** CONFIRMED. **Severity:** MEDIUM. **Owner:** Ecosystem (with
  other agents' test suites as inputs).
- **Current:** no `.github/`, no workflow files, no coverage, no release
  automation, no cross-platform matrix.
- **Recommendation:** add a workflow running `cargo fmt --check`, `cargo check`,
  `cargo test`, the website build check, and the Lab crate on Windows + Linux +
  macOS; add a gcc-less job to prove the native tests skip cleanly.
- **Depends on:** repository policy (other agents), not on code.

#### ECO-069 - No debugging or observability tooling

- **Confidence:** CONFIRMED. **Severity:** LOW. **Owner:** Ecosystem + Core.
- **Current:** no debugger/DAP, no `--trace`, no logging, no profiling hooks,
  no stack traces (ECO-064).
- **Recommendation:** start with `--trace` (statement/call log to stderr) and a
  documented debugging guide; defer a DAP server.

### 4.13 Workspace and project management

#### ECO-070 - No project scaffolding or workspace commands

- **Confidence:** CONFIRMED. **Severity:** MEDIUM. **Owner:** Ecosystem.
- **Current:** `turch new` and `turch init` do not exist; there is no workspace
  concept; a new user must create `turch.pkg`, `src/`, and a lock manually.
- **Recommendation:** implement `turch new <name> [--template basic|cli|lib|
  workspace]` and `turch init`, with generated projects that `turch check` and
  `turch test` cleanly; then `turch workspace list|check|test`.
- **Depends on:** ECO-033 (workspace), CI-002 (for CLI templates).

### 4.14 Build and test workflows

#### ECO-072 - Test framework is minimal (details in ECO-009)

- **Confidence:** CONFIRMED. **Severity:** MEDIUM. **Owner:** Ecosystem.
- **Additional:** no timeout, no expected-failure, no per-test output capture
  (output interleaves), no summary line, no discovery over directories.
- **Recommendation:** a `testing` runner with isolation, summary, filter, and a
  directory mode; keep `test_*() -> Bool` as the compatible convention.

#### ECO-073 - Build artifacts are not managed

- **Confidence:** CONFIRMED. **Severity:** LOW. **Owner:** Ecosystem.
- **Current:** `.tbc` next to sources; no incremental check; no build cache.
  Same-machine `build` is reproducible (measured: identical hash twice), which
  is a positive.
- **Recommendation:** add `--out`, a default `build/` directory for projects,
  and a test that two builds are byte-identical.

### 4.15 Cross-platform compatibility

#### ECO-075 - Lock portability and hash stability

- Covered by ECO-029 (absolute paths, separator-dependent sort order). This is
  the most concrete cross-platform defect found.

#### ECO-076 - Formatter changes line endings on Windows

- Covered by ECO-007 (CRLF -> LF). Add a test with a CRLF input on both
  platforms.

#### ECO-077 - Native and polyglot depend on unpinned external tools

- **Confidence:** CONFIRMED (code + environment). **Severity:** MEDIUM.
  **Owner:** Ecosystem + Core.
- **Current:** `turch native` invokes `gcc`; polyglot invokes `node`, `npx`/`tsc`,
  `python` (or `PYTHON`). No version checks or install guidance; Windows users
  rarely have gcc.
- **Recommendation:** detect each tool, print a precise error with install
  hints, document a version matrix, and skip/fail cleanly in tests (the suite
  already skips gcc tests).

#### ECO-078 - No platform test matrix

- **Confidence:** CONFIRMED. **Severity:** LOW. **Owner:** Ecosystem.
- **Current:** all validation happened on Windows 11 in this session; no CI
  matrix exists to prove Linux/macOS behavior (path separators, CRLF, gcc/clang).
- **Recommendation:** see ECO-068.

### 4.16 Missing or incomplete ecosystem components

#### ECO-079 - Component inventory

- **Confidence:** CONFIRMED (absence checked). **Severity:** MEDIUM.
  **Owner:** Ecosystem.
- **Present but immature:** LSP, REPL, formatter, linter, package manager,
  doc site, examples, test runner.
- **Absent:** documentation generator (`turch doc`), package registry/publish,
  debugger, coverage reporting, plugin system, structured logging, configuration
  management, database interfaces, UI/web/desktop workflows, project templates,
  dependency visualization, a playground backed by the real compiler.
- **Recommendation (by practical impact):** 1) scaffold/workspace, 2) LSP
  import root + completion, 3) REPL imports + checking, 4) stdlib conformance,
  5) docs refresh, 6) package import integration, 7) doc generator, 8) test
  runner. Logging/config/database/UI are later, and should not be stubbed.

#### ECO-080 - `turch doc` is blocked by the AST

- **Confidence:** CONFIRMED (AST has no doc-comment field; the lexer discards
  comments). **Severity:** LOW. **Owner:** Core + Ecosystem.
- **Recommendation:** a Core integration request to retain `///` doc comments on
  declarations, then an ecosystem doc generator. Until then, a generator can
  document signatures only.

---

## 5. Integration request analysis

> **Coordination incident:** `TURCH_CORE_INTEGRATION_REQUESTS.md` was created by
> the Ecosystem Engineer with entries CI-001..CI-004, then rewritten by the Core
> Engineer at 00:42 with CORE-001..CORE-007 and IR-001/IR-002. The CI entries
> were lost. The file is a single shared namespace with no append-only
> convention. Recommended fix: per-agent request files
> (`TURCH_ECOSYSTEM_INTEGRATION_REQUESTS.md` for the ecosystem side) or a
> fixed-section layout owned by named agents. This audit does not rewrite the
> file.

### CI-001 - Standard-library surface

- **Current status:** unresolved and actively overlapping. The stdlib dispatch
  is in core-owned `src/interpreter.rs` and signatures in
  `src/checker.rs::register_stdlib`; Core's CORE-004 records that Core added
  `path`, `testing`, `json`, `error` and more `math`/`string`/`collections`
  functions. Core's 100-phase plan still lists phases 71-78 (stdlib) as pending,
  while the Ecosystem mission owns the stdlib. Both agents can edit the same
  arms.
- **Interfaces/dependencies:** `Value`, `MapKey`, `Json` conversion, the checker
  type table, the special-case call checking for `collections`/`json`, and
  `src/lib.rs::STDLIB_MODULES`.
- **Risks:** duplicate or divergent implementations (ECO-041 is exactly this),
  lost edits in shared files, and ambiguous test ownership (`tests/stdlib.rs`
  vs core `tests/json.rs`).
- **Required decisions:** who owns the stdlib source surface; whether it is
  extracted into an ecosystem-owned module called from the interpreter; who
  updates the checker table; which test file is the contract.
- **Recommended next step:** agree on a single owner (proposal: Ecosystem owns
  the surface, Core reviews execution semantics), publish the decision in
  `TURCH_MULTI_AGENT_INTEGRATION.md`, and add the conformance suite (ECO-048)
  before adding more functions.

### CI-002 - Program arguments

- **Current status:** not implemented. `system.args()` returns `[]`;
  `turch run` rejects extra arguments.
- **Interfaces/dependencies:** `Interpreter` construction, `Session`
  construction, `cli.rs::run_file_command`, the VM path if arguments should be
  visible there, and `tests/stdlib.rs` (which currently asserts `[]`).
- **Risks:** adding fields to large core structs; changing a public test
  expectation; interpreter/VM divergence.
- **Required decisions:** argument syntax (`--` vs trailing), whether the
  program name is included, whether the VM gets them, and who changes the
  interpreter API (Core) versus the CLI (Ecosystem).
- **Recommended next step:** Core approves the constructor shape
  (`run_with_args` / `Session::with_args`); Ecosystem implements CLI parsing and
  tests in the same change.

### CI-003 - Import search paths

- **Current status:** not implemented. The earlier CI-003 entry claimed
  "IMPLEMENTED (ecosystem side, additive)"; that was inaccurate - no code was
  written. It must be corrected to PROPOSED/OPEN before anyone relies on it.
- **Interfaces/dependencies:** `src/lib.rs::load_source`/`load_path` (Core-owned
  loader), `compile_file`/`run_file` public API, `src/package.rs` resolution, and
  `cli.rs` command wiring.
- **Risks:** changing module resolution can change which file an import binds
  to (see ECO-037 stdlib shadowing); performance is negligible; cycle detection
  must keep working with multiple roots.
- **Required decisions:** search order (file dir, `<dep>/src`, `<dep>`?),
  whether dependencies are searched implicitly when a `turch.pkg` exists,
  how to avoid surprising stdlib shadowing, and whether the API is
  `compile_file_with_paths` or an environment variable.
- **Recommended next step:** publish the API proposal in a non-overwritten
  file, get Core acknowledgement, then implement loader + CLI + tests.

### CI-004 - Test ownership

- **Current status:** partially resolved by practice. Core filed/closed IR-001
  in its own test file; the Lab avoided editing it. No written rule exists.
- **Interfaces/dependencies:** `tests/*.rs` shared between subsystems; the Lab
  crate depends on the production library by path.
- **Risks:** two agents editing the same test file (no git commits means no
  merge/revert), or neither fixing a red test because it "belongs to the other".
- **Required decisions:** a per-subsystem ownership list for test files.
- **Recommended next step:** adopt: Core owns `tests/polyglot.rs`, VM/backend/
  parity/ir tests; Ecosystem owns `tests/stdlib.rs`, `tests/cli*.rs`,
  `tests/lsp.rs`, `tests/package.rs`, `tests/docs.rs`; the Lab owns `lab/**`.
  Anyone else files a request.

---

## 6. Coordination observations

1. **Shared coordination file was overwritten** (section 5). Use per-agent
   files or fixed sections.
2. **Mission overlap on the standard library** between the Core 100-phase plan
   and the Ecosystem 50-phase plan. Needs an explicit owner.
3. **No git commits.** `git init` exists but every file is untracked; a bad edit
   cannot be diffed or reverted. Recommend an initial commit by whoever owns
   the repo policy (not done here to avoid interfering).
4. **Baseline can be red for reasons unrelated to an agent** (Python polyglot
   while Core edits it). Always re-measure before filing a bug (the Lab's
   practice is correct).
5. **Backups:** shared-file edits are backed up under
   `target/ecosystem_backups/` by the Ecosystem mission.

---

## 7. Prioritized recommendations (impact order)

1. **Truth pass on documentation and help** (ECO-001, 051-055): cheap, high
   trust impact.
2. **LSP import root + completion + lifecycle** (ECO-019-023).
3. **REPL imports and type checking** (ECO-013/014/015).
4. **Standard-library conformance suite** (ECO-048) before further stdlib work.
5. **Package import integration + portable lock** (ECO-028/029/030).
6. **Project scaffolding and workspace** (ECO-070/033).
7. **Test-runner isolation and summary** (ECO-009/072).
8. **Formatter `--check`/stdin, linter rules** (ECO-007/026/027).
9. **CI matrix and editor extension** (ECO-067/068).
10. **Doc generator** after the AST keeps doc comments (ECO-080).

## 8. Confirmed vs suggested vs unverified

- **Confirmed and reproduced:** ECO-001, 002, 003, 004, 005, 006, 007, 008,
  009, 011, 013, 014, 015, 016, 017, 019, 020, 021, 022, 023, 024, 025, 026,
  027, 028, 029, 030, 031, 032, 033, 034, 035, 036, 037, 038, 039, 041, 042,
  043, 044, 045, 046, 047, 048, 049, 050, 051, 052, 053, 054, 055, 056, 057,
  058, 059, 060, 061, 062, 063, 064, 065, 066, 067, 068, 069, 070, 072, 073,
  075, 076, 077, 078, 079, 080.
- **Suggestions (design proposals, not defects):** the recommendation fields of
  ECO-045/046/047/058/079; the ownership proposals in CI-001/003/004.
- **Unverified in this session:** ECO-059 (the site is currently newer than its
  sources, but no rebuild was performed because it would modify
  `docs/index.html`); cross-platform behavior on Linux/macOS (no matrix);
  performance impact of LSP/REPL re-checking (not benchmarked); the exact
  count of website pages after future doc additions.

## 9. Severity summary

| Severity | Count | IDs |
| --- | ---: | --- |
| HIGH | 9 | 013, 014, 019, 028, 029, 030, 041, 051, 054 |
| MEDIUM | 44 | 001, 002, 003, 004, 007, 008, 009, 011, 015, 016, 020, 021, 022, 023, 026, 027, 031, 032, 033, 034, 036, 037, 042, 043, 044, 045, 046, 047, 048, 052, 053, 055, 056, 057, 060, 061, 063, 064, 067, 068, 070, 072, 077, 079 |
| LOW | 18 | 005, 006, 010, 017, 024, 025, 035, 038, 049, 050, 058, 059, 062, 065, 069, 073, 078, 080 |
| INFORMATIONAL | 2 | 039, 066 |

Total: 73 findings (IDs are not contiguous because a few numbers were assigned
to closely related sub-items while drafting).

(The counts are of findings, not of separate defects: several IDs share one
root cause, for example ECO-007/076 and ECO-029/075.)

## 10. Evidence appendix

Commands and probes (all against throwaway files or read-only):

```text
target\debug\turch.exe --help
turch check --vm ok.turch                -> exit 0, --vm ignored
turch run --vm --vm ok.turch              -> exit 0, duplicate flag accepted
turch run --bogus ok.turch                -> "accepts exactly one source file"
turch unknown                            -> stale command list
turch help run                           -> usage error
turch polyglot                           -> usage omits build/run
turch fmt crlf.turch                     -> CRLF converted to LF
turch fmt --check file                    -> usage error
turch fmt bad.turch (type error)          -> refuses to format
turch deps --check (no lock)              -> raw OS error, no help
turch deps; add dependency; deps --check  -> "up to date" (stale lock)
dependency lib = ../lib ^1.0.0            -> path includes "^1.0.0"
import util (package dependency)         -> E0241 not found
import shared from sub/main.turch         -> E0241 not found
import math with local math.turch         -> stdlib wins silently
collections.contains(Map[...], key)       -> checker OK, runtime E0336
io.write_file(...)                       -> Ok(0)
system.args()                            -> []
math.sqrt(17)                            -> 4
collections.len("abc")                   -> E0202
repl: import math                        -> E0400
repl: let x: Int = "s"                    -> accepted, later E0315
repl: multiline fn                       -> E0102 then cascading errors
LSP didOpen+didClose+hover               -> hover still answered after close
LSP formatting                          -> -32601
LSP completion                          -> -32601
LSP import diagnostic                   -> resolved against server CWD
test runner with failing first test       -> second test never ran
build twice                             -> identical .tbc hash
node website/test-demo.mjs               -> all checks passed
```

No production source file was modified by this audit.
