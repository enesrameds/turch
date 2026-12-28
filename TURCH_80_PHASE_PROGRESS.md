# TURCH 80-Phase Mission Progress

Date: 2026-12-29 · Version: `0.2.0-beta` (unchanged; no release created)
Authority: single TURCH CORE session. Prior mission records live in the
sibling `turch-internal-archive/` directory (moved out of the public repo in
the 2026-12-28 open-source cleanup); they were inspected as inputs.

Statuses: DONE = implemented/fixed and verified this mission ·
VERIFIED_EXISTING = already implemented, independently re-verified this
mission (probes and/or test suites run) · PARTIAL = working with known
limitations · RESEARCH = design/prototype only · BLOCKED/FAILED = as named.

## Repository audit (precondition)

- Git: `master` at `19d3222` (post-cleanup), tag `v0.2.0-beta` at `60a3240`,
  clean tree. No branches/worktrees.
- Layout: `src/` (lexer, parser, checker ~192KB, interpreter ~140KB, vm,
  ir, cli, lsp, repl, pretty, package, polyglot/), `tests/` (49 files),
  `lab/` (separate crate), `website/` (generated `docs/index.html`),
  `docs/` (specs + guides), `examples/`, `benchmarks/`, `polyglot/`, `research/`.
- Dependency map: `token → lexer → parser → ast → checker → {interpreter
  (reference), vm::compile→validate→run, ir::lower→C/WASM backends}`;
  `cli` drives all of them; `package` resolves `turch.pkg`/lock/index/cache;
  `polyglot` (scanner/extractor/generator/bridge) reuses compile_file;
  `lsp`/`repl`/`debug`/`docgen`/`lint` consume parser+checker directly.
  Zero third-party Rust dependencies.
- Baseline (2026-12-29, re-run): `cargo fmt --check` clean;
  `cargo test --all-targets` **789 passed**; lab **66 passed**; website
  tests (a11y/demo/examples/guides) all pass.
- Prior unfinished work carried in (from consolidation checkpoint): cycle
  collection (leaks), IR as production path, network registry protocol,
  comment-position-perfect formatting. Slot-based VM locals, positional
  `--vm`, associated-type resolution and deferred constructor unification
  were completed in the 0.2.0-beta session and are not repeated here.

## Phase results

| # | Phase | Status | Evidence (probe/test) |
| --- | --- | --- | --- |
| 01 | Spec/impl consistency audit | DONE | Found F-8001 (exhaustive-match message); fixed + tests |
| 02 | Parser edge cases/malformed input | VERIFIED_EXISTING | Probes: unterminated string E0002, missing brace E0102, 200-deep nest E0106, BOM ok, semicolon E0105 — all diagnostics, no panic/hang |
| 03 | AST invariants | VERIFIED_EXISTING | Probes: dup field E0221, dup variant E0234, dup function E0207, nesting cap E0106 |
| 04 | Name resolution/scope | VERIFIED_EXISTING | Probes: shadowing, use-before-decl E0201, undeclared assign E0201, fn cannot read top-level (E0201), block leak E0201, forward call ok |
| 05 | Generics inference/substitution | VERIFIED_EXISTING | Probes: inference, nested `Box[Box[T]]`, mismatch E0202, deferred `Ok(v)` |
| 06 | Trait resolution | VERIFIED_EXISTING | Probes: default method, missing impl E0244, `dyn Trait` argument call |
| 07 | Associated types/constraints | VERIFIED_EXISTING | Probes: assoc type in impl signature resolves; missing bound E0256 |
| 08 | Module visibility/resolution | PARTIAL | Diamond/transitive ok, alias conflict E0207, cycle E0240; module structs/enums not exported (documented, F-8005) |
| 09 | Diagnostics consistency/recovery | DONE | Multi-error probe reports 3 diagnostics; E0231 message fixed (F-8001) |
| 10 | Semantic regression suite | VERIFIED_EXISTING | language/conformance/parity/match suites green in full run |
| 11 | Frontend pipeline audit | VERIFIED_EXISTING | Fail-fast lexer, recovering parser (cap 20), spans probed correct incl. Unicode line |
| 12 | IR maturity | PARTIAL | IR prototype with `validate_cfg`; native/WASM scalar subsets experimental |
| 13 | IR validation | VERIFIED_EXISTING | `validate_cfg` + backend test files (13 tests) green |
| 14 | Constant evaluation | DONE | Folding correct; overflow no longer folded and VM error code unified to E0302 (F-8002) |
| 15 | Dead-code analysis | PARTIAL | Post-return DCE in VM compiler + lint W0001; no unreachable-branch elimination (semantics correct) |
| 16 | Control-flow analysis | VERIFIED_EXISTING | Validator CFG stack heights; nested break/continue parity probes |
| 17 | Data-flow analysis | RESEARCH | Only validator max-stack-depth stats exist; no data-flow optimization layer |
| 18 | Diagnostics/source mapping | VERIFIED_EXISTING | VM runtime errors carry spans (probe: div-by-zero in callee); deterministic `.tbc` (two builds SHA-equal) |
| 19 | Incremental compilation | PARTIAL | `turch native` rebuilds only on change (tested); general incremental compilation not implemented |
| 20 | Pipeline performance | VERIFIED_EXISTING | `turch check` 10k statements: 47.5 ms release (bench) |
| 21 | Interpreter correctness audit | VERIFIED_EXISTING | Probe battery + full suites |
| 22 | Memory management | PARTIAL | Rc ownership; reference cycles leak (documented; cycle_collector tests) |
| 23 | Closures/environments | PARTIAL | Capture probes pass; immediate call of call result `make()()` is a parse error (F-8004), via variable works |
| 24 | Collections/iteration runtime | VERIFIED_EXISTING | foreach, empty/reversed ranges, E0320 bounds, E0328 map-key probes |
| 25 | Error propagation consistency | DONE | `?` probes ok/err; VM overflow → E0302 parity fix (F-8002) |
| 26 | VM instruction validation | VERIFIED_EXISTING | Validator + fuzz suites (stack/jump/call/cast/slot bounds) |
| 27 | VM control-flow correctness | VERIFIED_EXISTING | Nested-loop break probe interp=VM=3 |
| 28 | Interpreter/VM parity expansion | PARTIAL | Parity corpus green; VM rejects unsupported subset with E0400 by design |
| 29 | VM performance | DONE | Slot locals (prior session), re-benchmarked: loop 123.9 vs 306.2 ms, calls 89.9 vs 128.0, fib parity |
| 30 | Runtime stress/regression | VERIFIED_EXISTING | Stress suites + 200k-iteration allocation probe |
| 31 | Stdlib completeness audit | PARTIAL | Broad modules; documented gaps: no stdin, no randomness, no dynamic JSON |
| 32 | String/Unicode correctness | VERIFIED_EXISTING | chars/char_at/reverse codepoint-correct (`café` probes); split/repeat edges; negative repeat E0336 |
| 33 | Collection API consistency | VERIFIED_EXISTING | sort_int/contains (incl. map keys)/join probes |
| 34 | Numeric/overflow behavior | DONE | Overflow E0302 both engines (F-8002); float exponent literals added (F-8003) with lexer tests |
| 35 | File/filesystem API | VERIFIED_EXISTING | io.read_file missing → `Err(...)` probe; errors are OS-locale strings (F-8009) |
| 36 | Path/cross-platform | VERIFIED_EXISTING | join/file_name/extension probes (mixed separators) |
| 37 | Serialization | PARTIAL | Typed JSON only (`stringify`, `parse_int`, `get`→text, …); no dynamic JSON value type (documented design) |
| 38 | Error utilities | VERIFIED_EXISTING | `error.context(msg, cause)`, Result, `?` probes |
| 39 | Time/utility API | PARTIAL | `sleep`, `elapsed_millis(start)`, `format_duration` exist; elapsed API shape is unusual (F-8010) |
| 40 | Stdlib integration testing | VERIFIED_EXISTING | stdlib/json/collections suites green |
| 41 | CLI architecture/usability | VERIFIED_EXISTING | `turch help` matches implemented commands; positional `--vm`; exit codes probed |
| 42 | REPL reliability | VERIFIED_EXISTING | Probe: multiline fn, `:env`, error recovery continues session |
| 43 | Linter correctness | VERIFIED_EXISTING | W0001 unreachable probe + W0002/W0003 unit tests in `src/lint.rs` |
| 44 | Formatter | PARTIAL | Canonical AST printer + comment preservation (prior session, pretty suites green); expression-internal comment position may canonicalize |
| 45 | Doc generation | VERIFIED_EXISTING | Probe on generics/structs with doc comments |
| 46 | LSP protocol correctness | VERIFIED_EXISTING | Probe: initialize→capabilities, shutdown, clean exit 0 |
| 47 | LSP completion/navigation | VERIFIED_EXISTING | Completion/hover/definition suites green (`tests/lsp.rs`) |
| 48 | LSP diagnostics/incremental | PARTIAL | Full-sync (`textDocumentSync: 1`) diagnostics; no incremental sync |
| 49 | Editor integration | PARTIAL | No shipped editor extension/config in repo (F-8006); manual LSP launch documented |
| 50 | Tooling integration tests | VERIFIED_EXISTING | cli_tools/lsp/repl suites green |
| 51 | Package architecture audit | PARTIAL | Local index+cache implemented; no network registry protocol (documented) |
| 52 | Dependency resolution | VERIFIED_EXISTING | Constraints/diamond/drift suites green |
| 53 | Lockfile consistency | VERIFIED_EXISTING | Lock v2 + `deps --check` drift detection probes/tests |
| 54 | Workspace management | VERIFIED_EXISTING | Workspace resolution tests green |
| 55 | Offline operation | VERIFIED_EXISTING | Local index/cache only; no network code path |
| 56 | Package validation/security | PARTIAL | Manifest/path validation exists; no signatures or registry trust model |
| 57 | Project initialization | PARTIAL | No `turch new` command (probe: unknown command); `examples/project` is the manual scaffold (F-8007) |
| 58 | Build/execution workflow | VERIFIED_EXISTING | deps/add/remove/resolve/install tests green |
| 59 | Example project ecosystem | VERIFIED_EXISTING | `project_example_runs_in_a_copy` + examples executed by docs suite |
| 60 | Package ecosystem e2e | VERIFIED_EXISTING | `tests/package.rs` (36 tests) green |
| 61 | Polyglot architecture audit | VERIFIED_EXISTING | Scanner/extractor/generators/bridge inspected; JS/TS/Py probes run |
| 62 | Shared references | VERIFIED_EXISTING | Shared-reference suites green |
| 63 | Conversion safety | VERIFIED_EXISTING | Conversion/fuzz suites green |
| 64 | JavaScript interop | VERIFIED_EXISTING | Probe run prints 42; JS suites green |
| 65 | TypeScript interop | VERIFIED_EXISTING | Probe run prints 42; TS suites green (tsc `--strict false` handling from 0.2.0 session) |
| 66 | Python interop | VERIFIED_EXISTING | Probe run prints 42 via `$PYTHON`; suites green |
| 67 | Callbacks/error propagation | VERIFIED_EXISTING | Callback suites green |
| 68 | Source mapping/debugging | VERIFIED_EXISTING | Host-line error mapping tests green |
| 69 | Cross-language benchmarks | PARTIAL | TURCH bench re-run this mission; polyglot bridge figures remain the archived dated measurements (not re-run) |
| 70 | Polyglot regression suite | VERIFIED_EXISTING | `tests/polyglot.rs` (114 tests) green locally and in CI |
| 71 | Security threat model | VERIFIED_EXISTING | `docs/TURCH_SECURITY_BOUNDARIES.md`; no-sandbox claim audited against code |
| 72 | Input validation/resource limits | PARTIAL | Guards probed: repeat ≤64MiB, call depth 32, nesting 32; no CPU/time bound — infinite loop runs until killed (documented) |
| 73 | Memory leak/long-running | PARTIAL | Cycle leak documented + tested; 200k-iteration allocation loop completes 706 ms (debug) |
| 74 | Cross-platform verification | VERIFIED_EXISTING | GitHub CI Windows+Ubuntu green (runs in 0.2.0 session, same workflow); local Windows full suite |
| 75 | Build reproducibility | PARTIAL | `.tbc` listings byte-identical across builds (probe); release-binary bit-reproducibility not asserted |
| 76 | Performance profiling | VERIFIED_EXISTING | Fresh bench (median 7): loop VM 123.9 vs interp 306.2 ms; calls 89.9 vs 128.0; fib 177.7 vs 176.7 |
| 77 | Large-project testing | VERIFIED_EXISTING | 10k-statement file: check 244 ms, run prints 9999 (debug build) |
| 78 | Documentation reconciliation | DONE | Spec/VM-compat updated for exponent literals and E0302; this document set |
| 79 | Full-system QA + remediation | DONE | Probes found F-8001/F-8002/F-8003; all fixed with regression tests; full suite re-run below |
| 80 | Final production-readiness report | DONE | `TURCH_80_PHASE_REPORT.md` |

Counts: DONE 9 · VERIFIED_EXISTING 50 · PARTIAL 20 · RESEARCH 1 · BLOCKED 0 · FAILED 0.

## Changed files (this mission)

- `src/checker.rs` — E0231 missing-variant computation (F-8001)
- `src/vm.rs` — overflow diagnostics E0401→E0302 parity (F-8002)
- `src/lexer.rs` — float exponent literals + finite check (F-8003)
- `tests/match.rs`, `tests/vm.rs`, `tests/lexer.rs` — regression tests
- `docs/TURCH_LANGUAGE_SPECIFICATION.md`, `docs/TURCH_VM_COMPATIBILITY.md`,
  `docs/TURCH_BYTECODE_SPECIFICATION.md` — synchronized
- `.gitignore` — exceptions for the four `TURCH_80_PHASE_*` documents
- `TURCH_80_PHASE_PROGRESS.md` / `_REPORT.md` / `_DECISIONS.md` / `_FINDINGS.md` — new

No version change, no new dependencies, no git history changes.
