# Overnight Progress

Persistent handoff document for the 30-phase TURCH evolution mission.
Read this first after a context compaction.

## Rules of engagement

- Repository: `C:\Users\User\Desktop\Projects\turch`, **not a git repository**.
  No tags, no commits, no reset. All changes are local files.
- Version stays `0.1.0-beta`. No release, no tag, no version bump.
- Every phase must leave the repository buildable: `cargo fmt --check`,
  `cargo check`, `cargo test`, `cargo build --release` must pass.
- Never delete or weaken tests.

## Baseline at mission start

- 232 tests passing (`cargo test`), release build OK, website build and demo OK.
- Node v22.23.5, tsc 5.8.3, Python 3.12.10, rustc/cargo 1.100.0.
- Existing subsystem docs: `AUDIT_REPORT.md`, `POLYGLOT_*.md`, `RELEASE_HISTORY_AUDIT.md`,
  `IMPLEMENTATION_REPORT.md`.

## Phase status

| Phase | Status | Deliverable / evidence |
| --- | --- | --- |
| 01 Repository and architecture audit | DONE | `TURCH_ARCHITECTURE_AUDIT.md` |
| 02 Language specification | DONE | `TURCH_LANGUAGE_SPECIFICATION.md` |
| 03 Compiler frontend quality | DONE | `tests/frontend.rs` (17 tests); multi-error recovery documented as missing |
| 04 Type system hardening | DONE | `TURCH_TYPE_SYSTEM.md`, `tests/types.rs` (23 tests) |
| 05 Generics | DONE (function subset) | `tests/generics.rs` (11 tests); generic structs/enums and explicit type args not implemented |
| 06 Traits / interfaces | DONE (static-dispatch subset) | `tests/traits.rs` (14 tests); no trait objects/bounds |
| 07 Pattern matching and control flow | DONE (payload enums, destructuring, guards) | `tests/match.rs` (11 tests); no struct destructuring |
| 08 Error handling evolution | DONE | `TURCH_ERROR_MODEL.md`, `tests/errors.rs` (10 tests); VM now rejects Ok/Err at compile time |
| 09 Module system and visibility | DONE (transitive imports; visibility unchanged) | `tests/modules.rs` (+5 tests); aliases global |
| 10 Standard library expansion | DONE (partial JSON) | `tests/stdlib.rs` (+4 tests); `path` module, string/collection helpers |
| 11 Collections and iteration | DONE (iteration; no growth) | `tests/iteration.rs` (10 tests) |
| 12 Closures and function system | DONE (audit + tests) | `tests/closures.rs` (11 tests); no bugs found |
| 13 Memory model research | DONE (research only) | `TURCH_MEMORY_MODEL_RESEARCH.md`; no code change |
| 14 Bytecode VM expansion | DONE (casts added; matrix documented) | `TURCH_VM_COMPATIBILITY.md`, `tests/vm_compat.rs` (2 tests) |
| 15 VM performance | DONE | Instruction clone removed, stack pre-sized; loop_1m VM/interpreter ratio 1.88 -> 1.14 |
| 16 Intermediate representation | DONE (prototype) | `TURCH_IR_DESIGN.md`, `src/ir.rs` (CFG + constant folding + differential tests) |
| 17 Native compilation research | DONE (research + C prototype) | `TURCH_NATIVE_BACKEND_RESEARCH.md`, `IrProgram::emit_c` with a gcc-gated test |
| 18 WebAssembly research | DONE (research + validated prototype) | `TURCH_WASM_RESEARCH.md`, `IrProgram::emit_wasm` (Node-validated) |
| 19 Polyglot shared references | DONE (audit + tests) | handle identity, mutation sync, circular refs, unknown handles verified |
| 20 Polyglot protocol and reliability | DONE | `hello` handshake; malformed/token-mismatch callback regressions |
| 21 Polyglot language expansion | DONE (research) | `POLYGLOT_LANGUAGE_EXPANSION.md`; Go recommended next, no adapter added |
| 22 CLI and project workspace | DONE | `turch clean [dir]`; help text; `tests/cli_tools.rs` (+1) |
| 23 Package manager design | DONE (local prototype) | `TURCH_PACKAGE_MANAGER_DESIGN.md`, `src/package.rs`, `turch deps [--check]`, `tests/package.rs` (6) |
| 24 Testing framework and property testing | DONE | `testing` stdlib module; 2 CLI tests; existing fuzz suites documented |
| 25 Fuzzing and security boundaries | DONE | `TURCH_SECURITY_BOUNDARIES.md`, `tests/vm_fuzz.rs` (2) |
| 26 LSP and editor experience | DONE (minimal LSP) | `src/lsp.rs`, `turch lsp`, `tests/lsp.rs` (3) |
| 27 Debugger and REPL | DONE (REPL; no debugger) | `src/repl.rs`, `turch repl`, `Session::eval_render` |
| 28 Formatter, linter, documentation generator | DONE (linter) | `src/lint.rs`, `turch lint`, W0001; doc generator not done |
| 29 Performance and benchmark suite | DONE | `TURCH_BENCHMARK_REPORT.md`; 3 new workloads (fib_25, structs_100k, foreach_100k) |
| 30 Integration, documentation, release readiness | DONE | `TURCH_30_PHASE_FINAL_REPORT.md` |

## Phase 01 record

- Inspected: repository layout, all `src/` modules, polyglot subsystem, tests,
  docs, website, benchmarks, research notes.
- Findings: clean dependency-free Rust codebase; two execution engines
  (interpreter is the reference, VM is a scalar subset); no IR; no unsafe code;
  monolith risk in `checker.rs`, `interpreter.rs`, `cli.rs`; documented limits
  (32 call depth, 32 nesting, flat modules, no GC, no stdin, fixed collections).
- Result: `TURCH_ARCHITECTURE_AUDIT.md` written.
- Next: Phase 02 (language specification).

## Phase 02 record

- Audited lexical structure, types, declarations, statements, expressions,
  closures, collections, Result/`?`, numerics, strings, modules, stdlib,
  evaluation order, and engine differences against the implementation.
- Documented semantic consistency findings (closure capture, shadowing, module
  qualification, nested imports, engine error-code split, bare-return issue).
- Result: `TURCH_LANGUAGE_SPECIFICATION.md` written; it separates IMPLEMENTED
  semantics from PLANNED design.
- Next: Phase 03 (frontend quality).

## Phase 03 record

- Probed invalid tokens, unterminated strings/comments, unexpected EOF,
  missing names, dangling else, invalid escapes, Unicode identifiers, CRLF,
  BOM, 5000-line files, and deep nesting. No panic and no wrong diagnostic.
- Added `tests/frontend.rs` (17 tests). Parser error recovery (multiple syntax
  errors per file) remains unimplemented and is documented as fail-fast.
- Next: Phase 04.

## Phase 04 record

- Probed 23 type-checking cases (annotations, arity, returns, struct fields,
  enums, collections, maps, tuples, conditions, closures, `?`, duplicates,
  reserved names, module boundaries). All produced the expected diagnostic.
- Added `tests/types.rs` (23 tests).
- Wrote `TURCH_TYPE_SYSTEM.md` with implemented rules, diagnostic codes, and
  known gaps.
- Next: Phase 05 (generics).

## Phase 05 record

- Implemented generic **functions**: `fn name[T, U](...)`, `Type::Param`,
  parser support, checker signature collection, call-site unification and
  return substitution, `E0243` (uninferable), `E0209` (duplicate params).
- Interpreter and VM need no changes: types are erased at runtime.
- Tests: `tests/generics.rs` (11). Full suite: 283 passed.
- Not implemented (documented): generic structs/enums, explicit type
  arguments (`f[Int](x)`), generic functions as values, traits.
- Next: Phase 06 (traits/interfaces).

## Phase 06 record

- Implemented a static-dispatch trait subset: `trait` declarations with
  `self` method signatures, `impl Trait for Struct` blocks, `self` keyword,
  method resolution `value.method(args)` in the checker and interpreter,
  conformance checks (`E0244`-`E0252`).
- Impl method bodies are checked like functions; methods are registered as
  `Struct.method`; the interpreter dispatches on the runtime structure name.
- The VM rejects method dispatch with `E0400`.
- Tests: `tests/traits.rs` (14). Full suite: 297 passed.
- Not implemented (documented): trait objects, default methods, trait bounds,
  generic traits, operator overloading.
- Next: Phase 07 (pattern matching and control flow).

## Phase 07 record

- Enum variants can carry payloads (`Circle(Int)`), constructed as
  `Shape.Circle(2)` and destructured in `match` (`Rect(w, h)`), with `_`
  bindings and `if` guards. Exhaustiveness lists the missing variants; guarded
  arms do not count as coverage. Match arms now run in source order.
- Uppercase-qualified names now go to the enum path instead of the
  module-call path; lowercase module calls are unchanged.
- Tests: `tests/match.rs` (11). Full suite: 308 passed.
- Not implemented (documented): struct destructuring, nested patterns,
  payload enum in the VM, pattern guards on the VM.
- Next: Phase 08 (error handling evolution).

## Phase 08 record

- Audited `Result`/`?`, runtime diagnostics, VM codes, and polyglot boundaries.
- Fixed: the VM accepted `Ok(...)`/`Err(...)` and failed at runtime with
  `E0401: VM undefined function`; it now rejects them at compile time with
  `E0400`.
- Tests: `tests/errors.rs` (10). Document: `TURCH_ERROR_MODEL.md`.
- Known gaps documented: no error chaining, no TURCH stack traces, E0302/E0401
  overflow split, Python traceback shifts.
- Next: Phase 09 (module system and visibility).

## Phase 09 record

- Removed the `E0242` nested-import rejection. The loader now flattens the
  module tree: every transitive module and stdlib alias is promoted to the root
  program, so all aliases are globally visible (matching TURCH's flat
  namespace). Diamond imports are deduplicated by (alias, path); the same alias
  bound to different files is `E0207`.
- Checker module collection is now two-pass: register every module's
  functions first, then check each module's bodies with the full namespace.
- Interpreter needs no change because functions were already registered per
  module alias in one table.
- Tests: 5 new module tests; the old `nested_module_imports_are_rejected_explicitly`
  became `nested_module_imports_resolve_transitively`. Full suite: 322 passed.
- Not implemented (documented): visibility modifiers (public/private),
  package manager. Module structures/enums are still not exported.
- Next: Phase 10 (standard library expansion).

## Phase 10 record

- Added `path` (`join`, `file_name`, `parent`, `extension`, `exists`),
  `string` (`trim`, `starts_with`, `ends_with`, `replace`, `split`,
  `parse_int`), and `collections` (`contains`, `reverse`).
- `collections.contains`/`reverse` are type-checked specially (any element
  type), like `len`.
- JSON parse/serialize was NOT added: TURCH has no dynamic JSON value type and
  a typed design is needed first. Documented in the changelog.
- Tests: `tests/stdlib.rs` (6 total, 4 new). Full suite: 326 passed.
- Next: Phase 11 (collections and iteration).

## Phase 11 record

- `for name in value` now iterates arrays and tuples (uniform element type)
  and binds map keys sorted deterministically. `break`/`continue` and loop
  scoping preserved.
- New `Stmt::ForEach`; the checker types the loop variable, the interpreter
  iterates, the VM rejects with `E0400`.
- Tests: `tests/iteration.rs` (10). Full suite: 336 passed.
- Not implemented: collection growth (`push`/`pop`), iterators, index access
  during iteration.

## Phase 12 record

- Audited: capture by value for scalars (documented, a closure counter does not
  persist state), shared Rc captures for composites, nested and escaping
  closures, higher-order composition, closures in structures/arrays, recursion,
  VM rejection.
- No implementation bugs found; the documented semantics matched the behavior.
- Tests: `tests/closures.rs` (11). Full suite: 347 passed.
- Documented grammar limits: no direct call of an indexed/returned closure
  (bind it first), and a closure cannot refer to itself.
- Next: Phase 13 (memory model research).

## Phase 13 record

- Wrote `TURCH_MEMORY_MODEL_RESEARCH.md`: current Rc/RefCell model, cycle
  leaks, and a comparison of cycle collection, tracing GC, arenas, and
  copy-on-write.
- Recommendation: keep the current model; add a trial-deletion cycle collector
  later behind a flag; tracing GC only with a dedicated runtime.
- No code changed: a cycle collector is a project, not a safe drive-by patch.
- Next: Phase 14 (bytecode VM expansion).

## Phase 14 record

- Audited VM coverage against the interpreter: scalar core accepted, composite
  and advanced constructs rejected with E0400.
- Implemented the one practical scalar gap: `as` conversions (`Op::Cast`),
  including checked Float-to-Int and string parsing.
- Documented the matrix in `TURCH_VM_COMPATIBILITY.md`; pinned it with
  `tests/vm_compat.rs` (accepted programs must match the interpreter exactly;
  rejected ones must be E0400).
- Remaining gaps are architectural (heap values, closures, tagged enums), not
  missing instructions.
- Next: Phase 15 (VM performance).

## Phase 15 record

- Bottleneck found: `execute_chunk` cloned every instruction (`chunk.code.get(pc).cloned()`)
  including its `String` payloads, once per dispatched instruction.
- Fix: match on the borrowed instruction (no clone), pre-size the operand stack,
  and clone only the variable name on stores.
- Measured (release, alternating 7 runs, same machine load): `loop_1m`
  VM/interpreter ratio improved from 1.88 (462.7 ms vs 245.6 ms, earlier
  session) to 1.14 (338.8 ms vs 296.0 ms). `calls_100k`: VM 144.2 ms vs
  interpreter 187.4 ms.
- No behavior changed; all VM tests pass. Full suite: 349 passed.
- Next: Phase 16 (intermediate representation).

## Phase 16 record

- Wrote `TURCH_IR_DESIGN.md` comparing typed AST, HIR, CFG, and SSA; chose a
  CFG of basic blocks with a path to SSA.
- Implemented `src/ir.rs`: stack-based instructions, terminators, lowering for
  statements/expressions of the scalar subset, constant folding, a tiny
  evaluator, and differential tests against `run_source`.
- The production pipeline is unchanged (no wiring into the VM yet).
- Full suite: 353 passed.
- Next: Phase 17 (native compilation research).

## Phase 17 record

- Wrote `TURCH_NATIVE_BACKEND_RESEARCH.md` comparing LLVM, Cranelift, a custom
  backend, and C code generation.
- Recommendation: C code generation for the prototype (no Rust dependency),
  Cranelift later for a production backend, LLVM only if maximum code quality
  becomes a requirement.
- Implemented the experimental `IrProgram::emit_c` for the scalar IR subset
  with checked arithmetic helpers; a gcc-gated differential test compiles and
  runs the C and compares it with the interpreter.
- Not wired into the CLI; not a supported backend.
- Full suite: 354 passed.
- Next: Phase 18 (WebAssembly research).

## Phase 18 record

- Wrote `TURCH_WASM_RESEARCH.md` comparing browser embedding, WASI command
  modules, a linear-memory runtime, and host-import bridging.
- Implemented `IrProgram::emit_wasm` for the straight-line scalar IR subset
  (i64 arithmetic, locals, print via an `env.print` import, exported `run`).
- The test validates the binary with Node's real `WebAssembly.Module` and
  executes it, comparing output with the interpreter.
- Not a TURCH compiler: no memory, strings, collections, closures, Result, or
  WASI yet. Not wired into the CLI.
- Full suite: 355 passed.
- Next: Phase 19 (polyglot shared references audit).

## Phase 19 record

- Audited the shared-reference prototype: handle identity (same object -> same
  id), mutation visibility host->TURCH on the next read, nested objects and
  arrays, circular objects (reading a parent returns the same handle, no
  recursion), unknown handle ids (explicit error), and session cleanup (registry
  dies with the host process).
- No implementation bugs found; the documented semantics matched.
- Added 3 regression tests (JS mutation/cycle, Python mutation, Python unknown
  handle). Full suite: 358 passed.
- Known limitation unchanged: no explicit `ref_release`; handles live until the
  program exits.
- Next: Phase 20 (polyglot protocol reliability).

## Phase 20 record

- Audited the protocol: line-delimited JSON, ordered responses, echoed ids,
  structured errors, shutdown/EOF lifecycle, per-program isolation, client
  timeouts.
- Added an optional `hello` handshake reporting protocol version 1 and the
  capabilities `callbacks`, `references`, `shutdown`.
- Added regression tests: a malformed callback reply and a token mismatch both
  become `E0336` and the session survives a later request.
- Protocol doc updated (`POLYGLOT_BRIDGE_PROTOCOL.md`).
- Full suite: 361 passed.
- Next: Phase 21 (polyglot language expansion).

## Phase 21 record

- Checked which runtimes are actually installed (go, java runtime without
  javac, dotnet, rustc, gcc).
- Wrote `POLYGLOT_LANGUAGE_EXPANSION.md` evaluating Go, Java, C#, Rust, and
  C/C++.
- Recommendation: a Go adapter next (runtime present, simple synchronous IPC,
  stdlib JSON), following the JavaScript architecture. No prototype added:
  the supported set stays JavaScript/TypeScript/Python.
- Next: Phase 22 (CLI and project workspace).

## Phase 22 record

- Reviewed every CLI command and its argument validation.
- Added `turch clean [dir]`: recursively removes generated artifacts
  (`.tbc`, `.polyglot.mjs`, `.polyglot.mjs.map`, `.polyglot.bridge.mjs`,
  `.polyglot.mts`, `.polyglot.mts.map`, `.polyglot.py`); never removes sources.
- Updated the help text and the CLI reference page.
- Test: `clean_removes_only_generated_artifacts`. Full suite: 362 passed.
- Not added: package/workspace commands (no package system), `turch new/init`
  (no project format is defined yet).
- Next: Phase 23 (package manager design).

## Phase 23 record

- Wrote `TURCH_PACKAGE_MANAGER_DESIGN.md`: line-based `turch.pkg` manifest,
  `turch.lock` with content hashes, depth-first resolution with cycle and
  conflict detection, version-constraint/registry/cache designs, no install
  scripts.
- Implemented the local prototype in `src/package.rs` with the `turch deps`
  and `turch deps --check` CLI commands (offline integrity check).
- Tests: `tests/package.rs` (6) plus unit tests. Full suite: 371 passed.
- Not implemented (documented): registry, downloads, version constraints,
  cache, import integration.
- Next: Phase 24 (testing framework and property testing).

## Phase 24 record

- Added the `testing` standard-library module: `assert(Bool)`,
  `assert_eq(Int, Int)`, `assert_eq_str(String, String)`. A failed assertion is
  the `E0338` diagnostic with the exact source span, so `turch test` exits 1.
- Property/fuzz coverage already exists and was re-verified: deterministic
  lexer fuzz, interpreter-vs-VM differential fuzz (`tests/audit.rs`), polyglot
  host-scanner/JSON fuzz and JSON round-trip (`tests/polyglot_fuzz.rs`).
- Tests: `testing_module_assertions_work`, `failing_assertion_fails_the_run`.
  Full suite: 373 passed.
- Not added: test discovery across files, parameterized/fixture tests.
- Next: Phase 25 (fuzzing and security boundaries).

## Phase 25 record

- Consolidated the trust model in `TURCH_SECURITY_BOUNDARIES.md`.
- Added bounded VM bytecode fuzzing (`tests/vm_fuzz.rs`): 300 random chunks
  and a truncated-jump case, all diagnostics, no panics.
- Finding: the VM has no instruction budget, so arbitrary bytecode with
  backward jumps can loop forever by design; the fuzz generator emits only
  forward jumps. A hung fuzz run during development confirmed this and was
  killed; it is documented as an accepted risk, not a bug.
- Existing fuzz suites re-verified: lexer/checker, interpreter-vs-VM,
  polyglot scanner, JSON parser, JSON round-trip.
- Next: Phase 26 (LSP and editor experience).

## Phase 26 record

- Implemented a minimal LSP server (`src/lsp.rs`, `turch lsp`): JSON-RPC
  framing, initialize, didOpen/didChange, publishDiagnostics from the existing
  checker, hover, definition, shutdown, exit, and JSON-RPC errors for unknown
  methods.
- Positions are converted between byte offsets and LSP UTF-16 positions.
- Definition is a declaration search, not full semantic resolution; hover shows
  the declaration kind.
- Tests: `tests/lsp.rs` (3) driving the server over framed messages.
- Not implemented: completion, semantic tokens, formatting, incremental sync,
  rename, references, workspace folders; not tested against a real editor.
- Next: Phase 27 (debugger and REPL).

## Phase 27 record

- Implemented a REPL (`src/repl.rs`, `turch repl`) over the persistent
  `Session`: variables and functions persist, a single expression echoes its
  rendered value (`Session::eval_render`), errors are rendered and do not end
  the session, and `:help`, `:reset`, `:quit` commands exist. Prompts appear
  only on a terminal.
- Tests: 3 unit tests in `repl.rs`. Full suite: 382 passed.
- No debugger was built: the phase rule forbids a debugger that only prints
  source lines without controlling execution, and no breakpoint/step
  infrastructure exists. Documented as not implemented.
- Known limits: no cross-line static type checking (the session executes like
  the bridge), no imports, one statement per line.
- Next: Phase 28 (formatter, linter, documentation generator).

## Phase 28 record

- Added a linter (`src/lint.rs`, `turch lint <file>`): `W0001` unreachable
  statement after `return`/`break`/`continue` in the same block. Warnings do
  not change the exit code; the renderer now prints `warning[W...]` for W codes.
- Not done: a full formatter (the existing `fmt` reindents only) and a doc
  generator. Documented as remaining.
- Tests: 2 CLI tests plus 3 unit tests in `lint.rs`. Full suite: 387 passed.
- Next: Phase 29 (benchmark suite).

## Phase 29 record

- Added benchmark workloads: `fib_25.turch` (recursion), `structs_100k.turch`
  (structure construction/field access), `foreach_100k.turch` (array loop).
- Measured interpreter vs VM: loop 304.0 vs 363.4 ms, calls 195.2 vs 144.0 ms,
  fib_25 508.3 vs 256.0 ms. Structures 127.4 ms, for-each 69.3 ms
  (interpreter only).
- `TURCH_BENCHMARK_REPORT.md` consolidates engine, language, polyglot,
  persistent-bridge, callback/reference, large-value, and frontend numbers,
  with threats to validity and reproduction commands.
- Full suite: 387 passed (new benchmark files do not change tests).
- Next: Phase 30 (final integration report).

## Phase 30 record

- Final validation: fmt 0, check 0, 387 tests passed, release build 0,
  website build 0, browser demo passed, `turch version` still 0.1.0-beta.
- Documentation consistency: version metadata unchanged; no document claims a
  release after 0.1.0-beta; the release history stays corrected.
- Wrote `TURCH_30_PHASE_FINAL_REPORT.md` (summary, completed/partial/blocked
  phases, features, research, exact counts, builds, benchmarks, architecture,
  breaking changes, limitations, debt, next steps).
- Mission complete: all 30 phases executed; several delivered documented
  subsets or research (see the final report).

## Architectural decisions made during the mission

1. The interpreter stays the semantic reference; the VM never becomes the
   default without full compatibility evidence.
2. New features must be representable in both engines or explicitly rejected by
   the VM with a diagnostic.
3. Documentation labels: IMPLEMENTED / EXPERIMENTAL / PLANNED / RESEARCH /
   UNSUPPORTED.
4. No new third-party Rust dependencies unless a phase justifies it in writing.
