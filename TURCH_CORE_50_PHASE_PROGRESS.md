# TURCH Core 50-Phase Mission - Progress

Supplementary core-engineering mission (2026-12-16). It does **not** replace the
100-phase mission (`TURCH_100_PHASE_PROGRESS.md`); it verifies and hardens the
core implementation.

## Ownership and coordination

- Core owns `src/**`, `tests/**`, and this file (plus
  `TURCH_CORE_50_PHASE_FINAL_REPORT.md`).
- Not modified: `lab/**`, `docs/**`, `examples/**`, `website/**`, other agents'
  progress files, shared integration documents, and Cargo manifests.
- The Ecosystem and Lab reports were read, not edited.

## Baseline (2026-12-16)

- `cargo fmt --check` 0, `cargo check` 0 warnings, `cargo build --release` 0,
  `cargo test` **680 passed, 0 failed, 0 ignored**.
- After this mission's new work: **681 passed** (one new module-cycle test).
- Version: `0.1.0-beta`, unchanged.

## Phase records

Status vocabulary: DONE / PARTIAL / BLOCKED / RESEARCH / SKIPPED.

### Track A - Frontend and diagnostics

| # | Task | Status | Evidence |
| --- | --- | --- | --- |
| 1 | Lexer correctness audit | DONE | `tests/lexer.rs` (12); 14 edge cases probed earlier; no defect found |
| 2 | Token boundary handling | DONE | Keyword-prefix identifiers (`iff`, `fnord`), `0..3` vs `1.`, `.0` tuple index tests |
| 3 | String and escape parsing | DONE | All escapes, `\q` -> `E0003`, unterminated -> `E0002` |
| 4 | Numeric literal parsing | DONE | `007` -> 7, `1.` -> `E0004`, i64 overflow -> `E0004` |
| 5 | Precedence and associativity | DONE | `tests/parser.rs` (15): `*` over `+`, left `-`/`/`, `==` below `<`, `&&` over `\|\|`, `as` binding |
| 6 | Nested expression parsing | DONE | Depth limit 32 -> `E0106`; 400 nested parens are a diagnostic, not a crash |
| 7 | Malformed input handling | DONE | `tests/frontend.rs`: 12 malformed inputs, recovery capped at 20 errors |
| 8 | Source-location accuracy | DONE | `tests/ast_invariants.rs` (span containment); LSP UTF-16 tests |
| 9 | Diagnostic consistency | DONE | Severity from the code family; `related` and `suggestion` fields; unified rendering |
| 10 | Frontend regression tests | DONE | `tests/lexer.rs`, `parser.rs`, `frontend.rs`, `ast_invariants.rs` |

### Track B - Type system

| # | Task | Status | Evidence |
| --- | --- | --- | --- |
| 11 | Primitive type checking | DONE | `tests/types.rs` (30) |
| 12 | Function argument validation | DONE | Arity `E0204`, argument types `E0202`, Void argument `E0205` |
| 13 | Return-type validation | DONE | `E0212` (bare return), `E0213` (missing path), `E0202` (mismatch) |
| 14 | Generic function constraints | DONE | `tests/generic_bounds.rs` (11): `T: Show + Scale`, `E0256`, `E0258` |
| 15 | Generic struct behavior | DONE | `tests/generic_structs.rs` (13): `Box[T]`, nesting, `E0254`/`E0255` |
| 16 | Trait implementation validation | DONE | `tests/traits.rs` (22): conformance `E0244`-`E0252`, associated types |
| 17 | Enum and payload validation | DONE | `tests/match.rs` (29): payload arity/type, unknown variant |
| 18 | Match exhaustiveness | DONE | `E0231` names the missing variants; guards do not count; `E0232` unreachable |
| 19 | Result and error propagation typing | DONE | `tests/errors.rs` (12): `?` type/placement, Result match, Option |
| 20 | Type-system regression tests | DONE | The suites above |

### Track C - Interpreter and runtime

| # | Task | Status | Evidence |
| --- | --- | --- | --- |
| 21 | Evaluation order | DONE | Left-to-right operands/arguments (documented in the specification) |
| 22 | Variable scope | DONE | Shadowing, loop scoping (`E0201` after a loop), parameter scope tests |
| 23 | Closure capture semantics | DONE | `tests/closures.rs` (19): by-value scalars, shared composites, per-iteration capture |
| 24 | Function call behavior | DONE | Arity, recursion, mutual recursion, depth limit `E0303` |
| 25 | Collection indexing boundaries | DONE | Runtime `E0320` (bounds), `E0326` (missing map key); static index-type checks |
| 26 | Map and array operations | DONE | `tests/stdlib.rs` (28), `tests/iteration.rs` (11) |
| 27 | Runtime error propagation | DONE | `tests/errors.rs`, stress and conformance cases |
| 28 | Standard-library runtime boundaries | DONE | `tests/stdlib.rs`, `tests/json.rs` (9); every function has a checker signature |
| 29 | Resource and state cleanup | DONE | `tests/polyglot.rs`: bridge state stability, reference release, artifact cleanup; no leftover processes |
| 30 | Runtime regression tests | DONE | The suites above plus `tests/stress.rs` (7 bounded stress tests) |

### Track D - VM and compiler

| # | Task | Status | Evidence |
| --- | --- | --- | --- |
| 31 | Bytecode generation audit | DONE | `TURCH_BYTECODE_SPECIFICATION.md` |
| 32 | Bytecode operand validation | DONE | `tests/vm_validation.rs` (13): stack effects per opcode, cast targets, call arity |
| 33 | Stack consistency | DONE | Abstract interpretation in `vm::validate` (underflow, inconsistent heights) |
| 34 | Control-flow execution | DONE | `tests/vm.rs`, `tests/parity.rs` (jumps, loops, break/continue) |
| 35 | Function-call conventions | DONE | Arity validated; frames built from parameters; call-depth cap |
| 36 | VM vs interpreter behavior | DONE | `tests/parity.rs`: 44 programs, 0 divergences (E0400 rejections explicit) |
| 37 | IR invariants | DONE | `src/ir.rs` (11 tests): CFG validation, reachability, terminator structure |
| 38 | Optimization safety | DONE | Constant folding (never folds errors), DCE after terminators, `eliminate_unreachable`; benchmarks recorded |
| 39 | Backend error handling | DONE | `tests/c_backend.rs` (7), WASM tests, `tests/backend_capabilities.rs` (matrix vs behavior) |
| 40 | Compiler/VM regression tests | DONE | The suites above plus `tests/vm_fuzz.rs` and `tests/pipeline.rs` |

### Track E - Integration and reliability

| # | Task | Status | Evidence |
| --- | --- | --- | --- |
| 41 | Module resolution | DONE | `tests/modules.rs` (9): transitive, diamond, alias conflicts, stdlib in modules |
| 42 | Import-cycle handling | DONE | `E0240` for A->B->A (existing test) and for a module importing itself (test added by this mission) |
| 43 | CLI-to-runtime boundaries | DONE | `tests/cli.rs` (9), `tests/cli_tools.rs` (21): exit codes, argument passing, clean, deps, native, doc |
| 44 | Polyglot host-boundary errors | DONE | `tests/polyglot.rs` (112): bridge protocol, callbacks, references, malformed input |
| 45 | Native backend behavior | DONE | `turch native` builds and runs an executable; incremental rebuild test |
| 46 | WASM backend behavior | DONE | Node-validated modules: arithmetic, comparisons, memory, ABI version |
| 47 | Panic-prone production paths | DONE | No `unsafe`; remaining `unwrap`/`expect` are internal invariants or tests; fuzz suites find no panic |
| 48 | Existing test suites | DONE | `cargo test` -> 681 passed, 0 failed |
| 49 | Resolve confirmed low-risk defects | DONE | Fixed throughout the 100-phase mission and this one (e.g. the module-cycle test gap); none left open in core |
| 50 | Final engineering report | DONE | `TURCH_CORE_50_PHASE_FINAL_REPORT.md` |

## Post-mission hardening (2026-12-16)

- Implemented the canonical AST printer `src/pretty.rs`
  (`turch::pretty::print`) with 5 round-trip/idempotence tests, which was the
  core part of CORE-013 for the formatter.
- Full suite after the change: 686 passed, 0 failed.

## Files changed by this mission

- `tests/modules.rs`: added `a_module_importing_itself_is_a_cycle` (self-import -> `E0240`).
- `src/pretty.rs` (new) and `src/lib.rs` (module registration).
- `TURCH_CORE_50_PHASE_PROGRESS.md` (this file).
- `TURCH_CORE_50_PHASE_FINAL_REPORT.md`.

No `src/` change was needed: every inspected area either was already correct or
is covered by an existing regression test.

## Notes for the other agents

- The core baseline is 681 tests. No public API changed in this mission.
- Existing integration requests remain in `TURCH_CORE_INTEGRATION_REQUESTS.md`
  (CORE-001..CORE-015); this mission adds none.

## Cross-agent findings (2026-12-16)

Read the Lab and Ecosystem reports available in the repository
(`TURCH_LAB_50_PHASE_FINDINGS.md`, `TURCH_LAB_50_PHASE_PROGRESS.md`,
`TURCH_ECOSYSTEM_50_PHASE_PROGRESS.md`, `TURCH_ECOSYSTEM_50_PHASE_REPORT.md`,
`TURCH_OVERNIGHT_*_AUDIT.md`). Findings are handled in this section.

### LAB50-001 - VM `for` loop used the visible variable as its counter (HIGH) - FIXED

- **Report:** `TURCH_LAB_50_PHASE_FINDINGS.md` (VM, VERIFIED on 2026-12-16).
- **Files changed:** `src/vm.rs` (Stmt::For compilation), `tests/parity.rs`
  (three new cases).
- **Fix:** the counter now lives in a hidden `$vm_counter_N` slot; each
  iteration copies it into the visible loop variable, so assigning to the
  variable inside the body cannot change the iteration sequence.
- **Tests executed:** `cargo test` (687 passed).
- **Verification:** both Lab reproductions now agree with the interpreter:
  `for i in 0..2 { print(i); i = 99 }` -> `0 1` in both engines, and
  `for i in 0..4 { print(i); i = i + 1 }` -> `0 1 2 3` in both.
- **Status:** RESOLVED (verified); the Lab's own regression tests can be
  un-ignored.
### LAB50-002 - Debug CLI overflowed the native stack before the call-depth guard (MEDIUM) - FIXED

- **Report:** `TURCH_LAB_50_PHASE_FINDINGS.md` (Interpreter / CLI).
- **Files changed:** `src/cli.rs` (`main` runs the CLI on a dedicated
  32 MiB-stack thread), `tests/cli.rs` (regression).
- **Fix:** the 32-frame TURCH limit now runs on a stack large enough for a
  debug build; no language limit changed.
- **Verification:** `turch run down.turch` (self-recursion) now prints
  `error[E0303]: Maximum function call depth exceeded` and exits 1 instead of
  crashing with STATUS_STACK_OVERFLOW.
- **Tests executed:** `cargo test` - 688 passed.
- **Status:** RESOLVED.
### LAB50-005 - `math.lcm` missed overflow at 2^63 (MEDIUM) - FIXED

- **Report:** `TURCH_LAB_50_PHASE_FINDINGS.md` (Standard library).
- **Files changed:** `src/interpreter.rs` (`("math", "lcm")`),
  `tests/stdlib.rs` (regression).
- **Fix:** the lcm magnitude is computed in `u128` and converted with
  `i64::try_from`, reporting `E0302` instead of wrapping to `i64::MIN`.
- **Verification:** `math.lcm(-9223372036854775807 - 1, 1)` -> `E0302`
  (previously `-9223372036854775808`); `lcm(MIN, MIN)` -> `E0302`;
  `lcm(-4, 6)` -> 12 and `lcm(0, 5)` -> 0 unchanged.
- **Tests executed:** `cargo test` - 689 passed.
- **Status:** RESOLVED.
### LAB50-010 - Int map iteration was lexicographic (LOW) - FIXED

- **Report:** `TURCH_LAB_50_PHASE_FINDINGS.md` (Interpreter).
- **Files changed:** `src/interpreter.rs` (`MapKey` now derives `Ord`;
  for-each sorts keys naturally), `tests/iteration.rs` (regression).
- **Fix:** keys are sorted by the key type's natural order instead of the
  debug-string rendering.
- **Verification:** `Map[10: "a", 2: "b", -1: "c"]` iterates `-1, 2, 10`
  (was `-1, 10, 2`); Bool keys iterate `false, true`; String keys unchanged.
- **Tests executed:** `cargo test` - 690 passed.
- **Status:** RESOLVED.
### LAB50-013 - `turch test` silently ignored non-Bool `test_*` functions (LOW) - FIXED

- **Report:** `TURCH_LAB_50_PHASE_FINDINGS.md` (CLI / test runner).
- **Files changed:** `src/cli.rs` (`test_command`), `tests/cli_tools.rs`.
- **Fix:** a `test_*` function whose return type is not `Bool` is now a
  diagnostic (`E0300`, with a help text) instead of being filtered out. If it
  is the only test, the command exits 1; if valid tests exist they still run
  and the malformed one counts as failed in the summary.
- **Verification:** `fn test_bad() -> Int { return 1 }` now prints
  `error[E0300]: Test function `test_bad` must return `Bool`` and exits 1
  (previously "No test_* functions found." and exit 0).
- **Tests executed:** `cargo test` - 691 passed.
- **Status:** RESOLVED.
### LAB50-011 - `turch help` omitted supported commands (LOW) - FIXED

- **Report:** `TURCH_LAB_50_PHASE_FINDINGS.md` (CLI).
- **Files changed:** `src/cli.rs` (`print_help`), `tests/cli.rs`.
- **Fix:** the help text now lists every dispatched command, grouped
  (compile/run, interactive tools, polyglot, project/diagnostics, other),
  including `clean`, `native`, `backends`, `deps`, `repl`, `lint`, `lsp`,
  `bridge`, `debug`, and `doc`.
- **Verification:** `turch help` contains all 18 command names, and each safe
  command is actually dispatched (no "Unknown command").
- **Tests executed:** `cargo test` - 693 passed.
- **Status:** RESOLVED.
### LAB50-012 - Unbounded LSP body allocation from `Content-Length` (LOW) - FIXED

- **Report:** `TURCH_LAB_50_PHASE_FINDINGS.md` (LSP; impact was SUSPECTED, the code path verified).
- **Files changed:** `src/lsp.rs` (`MAX_MESSAGE_BYTES` and the header check), `tests/lsp.rs`.
- **Fix:** a message body is capped at 16 MiB; a larger `Content-Length` is rejected with
  `LSP message of N bytes exceeds the 16777216-byte limit` before any allocation.
- **Verification:** `Content-Length: 999999999` and `16777217` fail with the limit error; `16777216` passes the check and fails later as a truncated body (the cap is exclusive-by-size, proving `>` not `>=`).
- **Tests executed:** `cargo test` - 695 passed.
- **Status:** RESOLVED.
### LAB50-007 - Package resolution did not feed import resolution (MEDIUM) - FIXED

- **Report:** `TURCH_LAB_50_PHASE_FINDINGS.md` (Package/compiler integration).
- **Files changed:** `src/package.rs` (`find_module`), `src/lib.rs`
  (`load_source` module lookup), `tests/package.rs`.
- **Fix:** when `name.turch` is not next to the importing file, the loader
  finds the nearest `turch.pkg` at or above it, resolves the dependency graph,
  and uses `<package>/<name>.turch` when a resolved package is named `name`.
  An unresolved module still reports `E0241`.
- **Verification:** a project with `dependency helper = ../helper` and
  `main.turch: import helper` now runs (`helper.double(21)` -> 42); a missing
  module still fails with `E0241`.
- **Tests executed:** `cargo test` - 697 passed.
- **Status:** RESOLVED (the ecosystem-side documentation of `deps` remains theirs).
### LAB50-009 - Runtime-gated tests silently passed without their toolchain (MEDIUM) - MITIGATED

- **Report:** `TURCH_LAB_50_PHASE_FINDINGS.md` (test infrastructure).
- **Files changed:** `tests/toolchains.rs` (new).
- **Fix:** a dedicated test reports the missing toolchains (node, python, gcc,
  tsc) loudly and, when `TURCH_REQUIRE_TOOLCHAINS=1` is set (CI), fails
  instead of skipping. Locally it prints `SKIP: missing toolchains: ...`.
- **Verification:** on this machine `python` on PATH is the non-spawnable
  Windows Store alias, so with `TURCH_REQUIRE_TOOLCHAINS=1` the test fails and
  names it - proving the mechanism - while a normal run prints the SKIP line.
- **Tests executed:** `cargo test` - 698 passed.
- **Status:** MITIGATED (individual gated tests still return early; the summary
  test and the CI knob make the gap visible and enforceable).

### LAB50-008 - No CI and no cross-platform execution (MEDIUM) - DEFERRED

- **Owner:** Ecosystem Engineer (developer workflow); CI configuration is a
  repository-level file outside core ownership.
- **Blocker:** cross-platform execution is impossible on this Windows-only
  machine; macOS/Linux behavior remains unverified.
- **Core side:** the code avoids platform-specific logic (uses
  `Path`/`PathBuf`, `cfg!(windows)` only in tests), and the suite is green on
  Windows. A CI matrix (`cargo fmt --check`, `cargo check`, `cargo test`, with
  optional Node/Python/gcc jobs) is recommended for the ecosystem workflow.
## Additional engineering (2026-12-16)

### Trait default method bodies (Phase 16 of the 100-phase mission) - IMPLEMENTED

- **Files changed:** `src/ast.rs` (`TraitMethod.body`), `src/parser.rs`
  (optional block after the return type), `src/checker.rs`
  (`TraitMethodSignature.default_body`, per-impl registration and body
  checking), `src/interpreter.rs` (defaults registered as `Struct.method`
  when an impl does not override them), `tests/traits.rs` (4 tests).
- **Behavior:** an omitted method uses the trait default; a default method
  that calls `self.other()` sees the override of the concrete structure; an
  explicit override wins; a type error inside a default is reported for each
  implementing structure.
- **Verified:** `English` (empty impl) prints `hello` / `hello!`; `Turkish`
  (overrides `greeting`) prints `merhaba Enes` / `merhaba Enes!`.
- **Tests executed:** `cargo test` - 702 passed.
- **Remaining for trait maturity:** associated functions and trait objects.
### Associated functions and inherent impls (Phase 16 of the 100-phase mission) - IMPLEMENTED

- **Files changed:** `src/parser.rs` (`impl S { ... }` without `for`),
  `src/checker.rs` (inherent impls skip trait conformance; associated calls
  through `Type.member(...)`; self guard kept only for trait methods that
  declare `self`), `src/interpreter.rs` (`Type.member(...)` dispatches to the
  function), `tests/traits.rs`.
- **Behavior:** `Counter.new(5)`, `Counter.zero()`, and a trait associated
  function `Counter.default_value()` all work; `impl Counter { ... }` is
  accepted; a trait method that declares `self` still requires it in the impl.
- **Verified:** `Counter.new(5).bump()` -> 6, 7; `Counter.zero().value` -> 0;
  `Counter.default_value().value` -> 7.
- **Tests executed:** `cargo test` - 703 passed.
- **Remaining for trait maturity:** trait objects (`dyn Trait`).
### Trait objects (`dyn Trait`) (Phase 16 of the 100-phase mission) - IMPLEMENTED

- **Files changed:** `src/ast.rs` (`TypeExpr::TraitObject`), `src/types.rs`
  (`Type::TraitObject`), `src/parser.rs` (`dyn Name` in type position),
  `src/checker.rs` (trait-before-function collection order, `types_compatible`,
  trait-object method checking), `src/docgen.rs` (type rendering), `tests/traits.rs`.
- **Behavior:** a structure implementing a trait can be assigned to a
  `dyn Trait` binding, passed as a `dyn Trait` argument, stored in `[dyn Trait]`,
  and methods dispatch on the runtime type. A structure that does not implement
  the trait is `E0202`; an unknown trait is `E0246`; a method returning `Self`
  is rejected on a trait object (`E0259`); an associated function called as a
  method is `E0249`.
- **Verified:** `[dyn Show] = [user, point]` prints `user Enes` and `(1, 2)`;
  `render(user)` and `render(point)` both work.
- **Tests executed:** `cargo test` - 706 passed.
- **Remaining:** `dyn` does not yet work as a structure field type (the literal
  path uses exact equality in the generic branch) - documented.
### Formatter wired to the AST printer (Phase 82 of the 100-phase mission) - DONE (subset)

- **Files changed:** `src/cli.rs` (`format_command` uses `turch::pretty::print`,
  the old reindenter and `indentation_info` removed, comment guard added),
  `tests/audit.rs`, `tests/cli_tools.rs`.
- **Behavior:** `turch fmt` parses the file (module-aware) and rewrites it in
  canonical form (normalized spacing, four-space indentation, one statement per
  line). Parse errors keep the previous behavior (diagnostics, file untouched).
- **Safety:** the printer cannot preserve comments, so a file containing
  comments is refused with `would discard comments` instead of losing them.
- **Tests:** idempotence, comment refusal, string braces preserved; the old
  brace/comment reindenter test was rewritten to the new behavior (the
  comment part became a refusal test, so its intent is preserved).
- **Verification:** `cargo test` - 707 passed.
- **Remaining:** comment-preserving formatting needs comment attachment in the
  AST (future work).
### Package lock metadata (Phase 88 of the 100-phase mission) - DONE (core part)

- **Files changed:** `src/package.rs`, `tests/package.rs`.
- **Change:** `Resolved` carries the dependency's declared version, `turch.lock`
  lines are `package <name> <version|-> <path> <hash>`, and `verify_lock`
  accepts both the new format and legacy 4-field lines.
- **Verified:** `helper` version `1.2.3` appears in the lock and `--check`
  passes; a hand-written legacy lock still verifies.
- **Tests executed:** `cargo test` - 709 passed.
- **Remaining (ecosystem-owned):** version constraints and a solver, a
  registry, cache, and `turch add/remove` workflows (CORE-014).
### Comment-preserving formatting (Phase 82 follow-up) - DONE

- **Files changed:** `src/pretty.rs` (`Comment`, `scan_comments`,
  `print_with_comments`), `src/cli.rs` (`fmt` re-emits comments), tests
  (`src/pretty.rs` unit tests, `tests/cli_tools.rs`, `tests/audit.rs`).
- **Behavior:** `turch fmt` now formats files that contain comments. Line and
  block comments (nested block comments included) are preserved in source
  order; a comment is placed before the next item or statement, or at the end
  of its enclosing block, so its exact position may be canonicalized but its
  text is never lost.
- **Verified:** a file with leading, in-function, block, and trailing comments
  formats to normalized code with every comment kept, and a second run is
  byte-identical.
- **Tests executed:** `cargo test` - 713 passed.
- **Remaining:** comments inside expressions move to the end of their
  statement; a fully position-preserving formatter would need comments
  attached to AST nodes.
### `dyn Trait` as a structure field type - DONE

- **Files changed:** `src/checker.rs` (structure-literal fields, assignment and
  method-call receivers accept trait objects via `types_compatible`; collection
  order changed to traits-before-structures so a field can name `dyn Trait`),
  `tests/traits.rs`.
- **Behavior:** a `dyn Show` field can be initialized with any implementing
  structure, reassigned to another implementing structure, and its methods
  called (`holder.item.show()`). A non-implementing structure is `E0202`.
- **Verified:** `Holder { item: User { .. } }` -> `user Enes`;
  `holder.item = Point { .. }` -> `(3, 4)`; `Ghost` -> `E0202`.
- **Tests executed:** `cargo test` - 715 passed.
- **Remaining PARTIAL phases:** 88 (package manager) and marathon 15 - both
  ecosystem-owned registry/CLI work.
### Ecosystem-reported doc-comment defect - NOT REPRODUCED (2026-12-16)

- **Report:** `TURCH_ECOSYSTEM_50_PHASE_PROGRESS.md` - "a single-line doc
  comment currently prints _No documentation._".
- **Checked:** `turch doc` on a single-line `///` before a function, struct,
  enum, and type alias - all render their documentation.
- **Conclusion:** not reproducible on the current build (the report is likely
  from an earlier binary). A regression test
  (`docgen::tests::single_line_doc_comments_are_kept`) now pins the behavior.
- **Tests executed:** `cargo test` - 716 passed.

## Current status (Core)

Every Core-owned phase is complete. The only PARTIAL records are the package
manager (100-phase Phase 88 and marathon Phase 15: registry/CLI workflows) which
belong to the Ecosystem Engineer. Core has no remaining owned work; the next
step requires the Ecosystem Engineer to finish those workflows (or a user
decision to accept the current state).
### Version constraints in the package library (2026-12-16) - DONE (core part)

- **Files changed:** `src/package.rs`, `tests/package.rs`.
- **Manifest syntax:** `dependency helper = ../helper ^1.2` - the path is the
  first token, the rest is an optional version constraint. Existing manifests
  without a constraint are unchanged (`constraint: None`).
- **Supported operators:** `=`, `^` (same major), `~` (same minor), `>=`, `>`,
  `<=`, `<`; a bare version means `=`. Versions are dotted numbers with an
  optional `v` prefix.
- **Resolution checks:** a declared constraint is verified against the
  dependency's own manifest version; a mismatch, a missing version, or a
  malformed constraint is an error naming the dependency.
- **Verified:** `^1.0` accepts `1.4.2`; `^2.0` on the same package fails;
  `>=1.0` against a versionless manifest fails; unit tests cover every
  operator and malformed input.
- **Tests executed:** `cargo test` - 719 passed.
- **Remaining (ecosystem-owned):** multiple constraints on one package from
  different roots (a real solver), a registry, a cache, and `turch add/remove`.
### Multi-constraint reconciliation (2026-12-16) - DONE (core part)

- **Files changed:** `src/package.rs`, `tests/package.rs`.
- **Change:** every constraint declared for a dependency - from the root, from
  workspace members, and from transitive manifests - is collected during
  resolution and checked against the single resolved version in `reconcile`.
  The earlier per-declaration check is gone, so a later, conflicting
  constraint is no longer skipped by the deduplication.
- **Verified:** root `^1.0` + member `^2.0` on `helper 1.4.2` fails naming
  `^2.0` and `1.4.2`; root `>=1.0` + member `^1.2` resolves to `1.4.2`.
- **Tests executed:** `cargo test` - 721 passed.
- **Remaining (ecosystem-owned):** choosing a version when several are
  available (a real solver with a registry), caching, and `turch add/remove`.
### Package workflow primitives (2026-12-16) - DONE (core part)

- **Files changed:** `src/package.rs`, `tests/package.rs`.
- **Added:**
  - `select_version(candidates, constraints)` - the highest candidate that
    satisfies every constraint (`Ok(None)` when none does, `Err` for a
    malformed constraint). This is registry-style resolution without a
    registry.
  - `add_dependency(manifest_text, name, path, constraint)` and
    `remove_dependency(manifest_text, name)` - edit a manifest while keeping
    everything else byte-identical; duplicate add and removing a missing name
    are errors.
- **Verified:** candidates `1.2.0/1.4.2/2.0.0` with `^1.0` -> `1.4.2`, with
  `~1.2` -> `1.2.0`, with `^1.0 + ^2.0` -> none; add then remove restores the
  exact original text.
- **Tests executed:** `cargo test` - 723 passed.
- **Remaining (ecosystem-owned):** wiring `turch add/remove` to these helpers,
  a real registry protocol, and a download cache. The CLI is theirs; the
  library primitives are ready.
### Package CLI: `turch add` / `turch remove` (2026-12-16) - DONE (core part)

- **Files changed:** `src/cli.rs` (dispatch, help, `package_add_command`,
  `package_remove_command`, `refresh_lock`), `tests/cli_tools.rs`.
- **Behavior:** `turch add <name> <path> [constraint]` edits `./turch.pkg` and
  refreshes `turch.lock`; `turch remove <name>` removes the declaration and
  refreshes the lock. Both report the resolved lock entry (e.g. `helper
  1.4.2`), and a conflicting constraint makes the refresh fail with exit 1.
- **Registry/cache evaluation:** a registry needs a network protocol and a
  trust model that do not exist; a download cache is meaningless for local
  path dependencies. The library primitives (`select_version`,
  content hashes, lock verification) are in place, so a future registry only
  needs a fetch layer. Not implemented deliberately.
- **Lab finding check:** `json.keys` and `json.array_length` dispatch
  correctly at runtime (`[a, b]`, `2`). There is no `string.keys` or
  `string.array_length`; the reported names do not exist and the json
  equivalents were fixed in Phase 77 - the finding is stale.
- **Tests executed:** `cargo test` - 724 passed.