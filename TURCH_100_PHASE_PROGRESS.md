# TURCH 100-Phase Progress

Persistent handoff file for the 100-phase language mastery program.
Read this first after a context compaction.

## Baseline (established 2026-12-13)

- Repository: `C:\Users\User\Desktop\Projects\turch` (not a git repository).
- Version: `0.1.0-beta` (unchanged; no release is created by this mission).
- `cargo fmt --check` 0, `cargo check` 0 warnings, `cargo test` **437 passed**,
  `cargo build --release` 0, website build 0, browser demo all checks passed.
- Runtimes: rustc/cargo 1.100.0, Node v22.23.5, tsc 5.8.3, Python 3.12.10, gcc.

## Phase status

| # | Phase | Status | Evidence |
| --- | --- | --- | --- |
| 01 | Repository archaeology | DONE | Dependency map below; baseline above |
| 02 | Canonical language specification | DONE | `TURCH_LANGUAGE_SPECIFICATION.md` verified and updated |
| 03 | Semantic compatibility matrix | DONE | `TURCH_BACKEND_MATRIX.md` |
| 04 | Lexer reliability | DONE | `tests/lexer.rs` (12 tests); no defects found |
| 05 | Parser reliability | DONE | `tests/parser.rs` (15 tests); no defects found |
| 06 | AST architecture | DONE | `tests/ast_invariants.rs` (3 tests); findings recorded |
| 07 | Source mapping | DONE (audit + tests) | `tests/source_map.rs` (5); VM/IR spans remain missing |
| 08 | Diagnostic engine | DONE | `Severity`, `related` locations, structured suggestions; 2 unit tests |
| 09 | Error recovery | DONE (parser) | `parser::parse_recovering`; lexer errors stay fail-fast |
| 10 | Conformance suite | DONE | `tests/conformance.rs`: 68 spec cases (output/check/runtime) |
| 11 | Type system audit | DONE | `tests/types.rs` extended to 30; no soundness defect found |
| 12 | Type inference | DONE (expected-type context for Ok/Err) | `tests/types.rs` +1; `check_expr_with_expected` |
| 13 | Generic functions | DONE (maturity tests) | `tests/generics.rs` +5; no defects found |
| 14 | Generic data structures | DONE (structs) | `struct Box[T]`; `tests/generic_structs.rs` (13) |
| 15 | Generic constraints | DONE (trait bounds) | `fn f[T: Show]`; `tests/generic_bounds.rs` (8) |
| 16 | Trait maturity | DONE (subset) | Default bodies, inherent impls, associated fns, `dyn Trait` trait objects with dynamic dispatch |
| 17 | Trait bounds | DONE (multiple bounds) | `T: Show + Scale`; `tests/generic_bounds.rs` (11) |
| 18 | Associated types | DONE (declaration/binding subset) | type Item in traits, type Item = T in impls; tests/traits.rs (+4) |
| 19 | Type aliases | DONE | `type Name = Type`; `tests/type_aliases.rs` (8) |
| 20 | Advanced type diagnostics | DONE (generic mismatch context) | `tests/generics.rs` +1; resolved `T` shown in messages |
| 21 | Pattern matching | DONE (nested patterns) | recursive patterns, bare-variant rule, nested Result; tests/match.rs (+9) |
| 22 | Destructuring | DONE (struct/tuple patterns) | struct and tuple patterns in match; tests/match.rs (+6) |
| 23 | Optional values | DONE (Option[T] subset) | `Option[T]`, `Some`, `None`, match; `tests/option.rs` (6) |
| 24 | Result and error model | DONE (array element context) | `[Result[..]]`/`[Option[..]]` literals typed from annotations; tests/errors.rs +1 |
| 25 | Error context | DONE (ErrorContext value) | `error` stdlib module; tests/errors.rs +1 |
| 26 | Closures and captures | DONE (audit + tests) | per-iteration capture, shadowing, shared composites; tests/closures.rs (+3) |
| 27 | First-class functions | DONE | function equality by identity; tests/closures.rs (+5) |
| 28 | Iterators | DONE (design + cursor prototype) | `TURCH_ITERATOR_DESIGN.md`; concrete cursor test |
| 29 | Lazy iteration | DONE (pull-based prototype) | lazy filter cursor; assignment expected-context |
| 30 | Functional utilities | DONE (Int collections) | `map_int`, `filter_int`, `fold_int`, `sum`; tests/stdlib.rs (+2) |
| 31 | Memory model specification | DONE | `TURCH_MEMORY_MODEL_SPECIFICATION.md`; no code change |
| 32 | Allocation audit | DONE | `Rc<FunctionDecl>` removes per-call body clones; calls_100k 187→95 ms, fib_25 508→142 ms |
| 33 | Resource lifetime management | DONE | explicit `turchRelease`/`turch_release`; Python export fix; 2 tests |
| 34 | Deterministic cleanup | DONE | successful `polyglot run`s remove artifacts (`--keep` preserves); 2 tests |
| 35 | Automatic memory management research | DONE (research) | measured comparison added to `TURCH_MEMORY_MODEL_RESEARCH.md`; cyclic export regression |
| 36 | Memory management prototype | DONE (isolated) | `tests/cycle_collector.rs` trial-deletion prototype; runtime untouched |
| 37 | Cycle handling | DONE (documentation) | cycle behavior + integration requirements in `TURCH_MEMORY_MODEL_SPECIFICATION.md` §7 |
| 38 | Memory diagnostics | DONE | `turch build` reports max operand stack depth per chunk; test added |
| 39 | Memory stress tests | DONE | `tests/stress.rs` (7 bounded tests, 0.85 s) |
| 40 | Memory model decision | DONE | decision recorded; implementation status documented |
| 41 | Compiler pipeline refactor | DONE (documented + guaranteed) | `TURCH_COMPILER_PIPELINE.md`, `tests/pipeline.rs` (3) |
| 42 | Bytecode specification | DONE | `TURCH_BYTECODE_SPECIFICATION.md`; per-opcode stack-effect test |
| 43 | Bytecode verifier | DONE | call arity and cast targets validated; `tests/vm_validation.rs` (13) |
| 44 | VM semantic parity | DONE | parity corpus 29 -> 44 programs; 0 divergences |
| 45 | VM runtime reliability | DONE | VM runtime errors now carry source spans; `tests/vm.rs` +1 |
| 46 | VM optimization | DONE | no arg-Vec per call, no name clone on store; calls_100k 106.7 -> 98.6 ms |
| 47 | Constant folding | DONE | VM compiler folds pure literal expressions; overflow/division kept for runtime |
| 48 | Dead code elimination | DONE | VM skips statements after return/break/continue; test added |
| 49 | Control flow analysis | DONE | CFG successors/predecessors/reachability/validation in `src/ir.rs`; 3 tests |
| 50 | IR maturity | DONE (subset) | IR now lowers function calls/recursion/return; documented subset; 11 IR tests |
| 51 | Backend architecture | DONE | `src/backend.rs` + `turch backends` capability matrix; shared `run_engine` |
| 52 | C backend validation | DONE (research prototype) | `TURCH_C_BACKEND_VALIDATION.md`; `tests/c_backend.rs` (6, gcc) |
| 53 | Native executable pipeline | DONE (experimental) | `turch native <file> [-o exe]`: IR -> C -> gcc -> executable |
| 54 | ABI design | DONE (v0 implemented, v1 design) | `TURCH_ABI_DESIGN.md`; ABI header test |
| 55 | Runtime linking | DONE | runtime split into `turch_runtime.c/.h` and linked by `turch native`; test added |
| 56 | WASM correctness | DONE (prototype) | comparisons added; a wrong `rem` opcode was found and fixed by real Node execution |
| 57 | WASM host interfaces | DONE (prototype) | `abi_version` global export; contract documented and asserted by the Node harness |
| 58 | WASM memory model | DONE (prototype) | exported 64 KiB memory + data segment validated in Node; documented in `TURCH_WASM_RESEARCH.md` §9 |
| 59 | Backend differential testing | DONE | `tests/backend_diff.rs`: interpreter/VM/C/WASM agree on the shared subset |
| 60 | Backend capability system | DONE | `tests/backend_capabilities.rs` binds every matrix claim to real accept/reject behavior |
| 61 | Polyglot architecture audit | DONE | `TURCH_POLYGLOT_ARCHITECTURE_AUDIT.md`: 10 findings, security posture, recommendations |
| 62 | Polyglot type mapping | DONE | `tests/polyglot_types.rs` (3 tests, 16 mapping cases) |
| 63 | JavaScript adapter | DONE (callback release) | `turchRelease` also drops callbacks; test added |
| 64 | TypeScript adapter | DONE (inferred types) | TURCH scalar vars annotated in generated TS; TS2322 pinned to the host line |
| 65 | Python adapter | DONE | TURCH errors are `TurchError(RuntimeError)`; host bindings are never overwritten |
| 66 | Host callback reliability | DONE | large-payload callback tests; cancellation documented as unsupported |
| 67 | Shared reference consistency | DONE | JS/Python identity, release, ownership-boundary tests |
| 68 | Polyglot protocol versioning | DONE | JS and Python clients negotiate `hello`/protocol 1; incompatible bridge errors are explicit |
| 69 | Additional language adapter research | DONE (research) | `POLYGLOT_LANGUAGE_EXPANSION.md` §7: Go next after extracting shared client logic |
| 70 | Polyglot showcase | DONE | `polyglot/examples/showcase/` (JS, PY, TS) executed by a test |
| 71 | Standard library audit | DONE | checker/runtime mismatch on `collections.contains(Map)` fixed; findings published as CORE-008 |
| 72 | File and path APIs | DONE (audit + tests) | Platform behavior pinned; missing APIs requested as CORE-009 |
| 73 | String and Unicode APIs | DONE (subset) | `string.chars/char_at/reverse`; scalar-value model documented (CORE-010) |
| 74 | Collections | DONE (subset) | `sort_int`, `index_of_int`, `join`; published as CORE-011 |
| 75 | Math and numeric APIs | DONE (subset) | `sqrt_float`, `gcd`, `lcm`; edge tests |
| 76 | Time APIs | DONE (subset) | `sleep`, `elapsed_millis`, `format_duration`; wall-clock only |
| 77 | JSON support | DONE (typed subset) | `json.keys`, `json.array_length`; no dynamic value type |
| 78 | Serialization architecture | DONE (design + pretty) | `TURCH_SERIALIZATION_DESIGN.md`; `json.stringify_pretty` |
| 79 | Networking research | DONE (research + pure subset) | `TURCH_NETWORKING_DESIGN.md`; `net.parse_url`/`format_url` validated |
| 80 | Testing framework | DONE | `turch test` isolates failures, renders assertion diagnostics, and prints a summary |
| 81 | CLI architecture | DONE (audit) | Exit-code matrix measured; `deps` inconsistency published as CORE-012 |
| 82 | Formatter | DONE (subset) | `turch fmt` uses `turch::pretty::print`; comments preserved via `scan_comments`/`print_with_comments` (position is canonicalized) |
| 83 | Linter | DONE (3 rules) | W0001 unreachable, W0002 literal condition, W0003 empty block |
| 84 | LSP completion | DONE | `documentSymbol` (struct/fn/enum/trait/let kinds) and `completion` (keywords + identifiers) |
| 85 | REPL maturity | DONE | multiline input, `:env`, incomplete-input handling; 3 tests |
| 86 | Debugging architecture | DONE (prototype) | `turch debug`: breakpoints, step, vars, print, bt; `tests/debug.rs` (5) |
| 87 | Documentation generator | DONE | `src/docgen.rs` + `turch doc`: Markdown from declarations and `///` comments |
| 88 | Package manager | PARTIAL | Core library: path deps, workspaces, import integration, lock with versions (backward compatible). Registry/CLI workflows remain ecosystem-owned (CORE-014) |
| 89 | Workspace support | DONE (library) | `member` manifests resolved into one namespace and lock |
| 90 | Build system | DONE (incremental native) | `turch native` skips gcc when artifacts are unchanged |
| 91 | Performance benchmark suite | DONE (core runner) | `benchmarks/run_bench.py` measures all workloads in both engines + compile time |
| 92 | Optimization pass | DONE (one optimization rejected) | For-scope reuse measured -39% but rejected: it chained closure captures; reverted |
| 93 | Real-world application one | DONE | `system.args` made real (CLI args) + `examples/apps/word_count.turch` tested |
| 94 | Real-world application two | DONE | `examples/apps/sales_report.main.turch` + `sales.turch` module; module errors now name their file |
| 95 | Real-world application three | DONE | `polyglot/apps/log_analyzer.js` (JS I/O + TURCH aggregation) executed by a test |
| 96 | Compatibility and regression campaign | DONE | Full suite 680 passed, site build and demo passed, no reproducible regressions |
| 97 | Security and reliability review | DONE | `TURCH_SECURITY_BOUNDARIES.md` §9: re-verified surfaces, no sandbox claim |
| 98 | Documentation and learning experience | DONE | `TURCH_DOCUMENTATION_INDEX.md`: learning path, topic map, troubleshooting |
| 99 | Ecosystem integration | DONE (core part) | README claims corrected; shared-doc note published; website remains ecosystem-owned |
| 100 | Final engineering gate | DONE | `TURCH_100_PHASE_FINAL_REPORT.md`; final validation: fmt 0, check 0, 680 tests, release 0, site 0, demo passed |

## Phase 01 - Repository archaeology (DONE)

Inspection: all of `src/` (lexer, parser, AST, types, checker, interpreter,
VM, IR, C/WASM emitters, polyglot, bridge, CLI, REPL, LSP, lint, package),
`tests/` (24 Rust suites), `website/`, `docs/`, `examples/`, `benchmarks/`,
`research/`, `polyglot/examples/`, and the reports.

### Dependency map

```text
token <- (nothing)
lexer -> token, diagnostics
ast -> token
parser -> lexer, token, ast, diagnostics
types -> (nothing)
checker -> ast, types, diagnostics, token
interpreter -> ast, checker? (runtime only), diagnostics, token, polyglot::json
vm -> ast, diagnostics
ir -> ast (standalone prototype; not in the production path)
cli -> lib (compile/check/run), interpreter, vm, polyglot, lsp, repl, lint, package, ir (via stdlib)
lib -> lexer, parser, checker, interpreter, vm, polyglot, package, lsp, repl, lint, ir
polyglot::markers -> scanner
polyglot::scanner -> (nothing)
polyglot::extractor -> markers, scanner, source_map, bridge, mixed
polyglot::mixed -> extractor, markers, scanner, lexer, parser
polyglot::source_map -> token
polyglot::json -> (nothing)
polyglot::common -> ast, token, mixed
polyglot::javascript -> common, extractor, markers, mixed, json, diagnostics
polyglot::python -> common, extractor, markers, mixed, json, diagnostics
```

### Architectural duplication / fragile interfaces found

1. Two execution engines (interpreter, VM) with no shared production IR.
2. Method dispatch implemented twice (name-based call path and `MethodCall`
   path) in both checker and interpreter.
1. JavaScript and Python generators duplicate bridge-client logic.
2. `checker.rs` / `interpreter.rs` / `cli.rs` remain monolithic.
3. The polyglot host-declaration scan is heuristic.
4. Documentation counters are maintained by hand.
5. `E0242` is retired but still appears in historical changelog entries
   (correctly labeled).

### Technical debt

See the detailed inventory in `TURCH_ARCHITECTURE_AUDIT.md` (24 items).

### Validation

Baseline commands in the header: all green.

## Phase 02 - Canonical language specification (DONE)

- Verified `TURCH_LANGUAGE_SPECIFICATION.md` against the implementation and
  updated the standard-library table (`path`, `testing`, `json`, the new
  math/string/collections helpers) and the CLI command list.
- Status: IMPLEMENTED semantics are separated from PLANNED design (section 15).
- Validation: documentation only; the spec describes tested behavior.

## Phase 03 - Semantic compatibility matrix (DONE)

- Created `TURCH_BACKEND_MATRIX.md`: one row per language feature across the
  interpreter, VM, IR prototype, C prototype, WASM prototype, and the polyglot
  runtime, plus a backend capability summary.
- Key findings: only the interpreter covers the whole language; the VM is a
  tested scalar subset; IR/C/WASM are research prototypes sharing one subset;
  the polyglot runtime uses the interpreter through the bridge.

## Phase 04 - Lexer reliability (DONE)

- Inspected `src/lexer.rs` (numeric literals, escapes, comments, Unicode,
  spans, BOM) and probed 14 edge cases through the CLI: leading zeros, `0..3`
  vs `1.`, i64 overflow, empty string, all escapes, invalid escape, nested and
  unterminated comments, Unicode identifiers, invalid characters, CRLF-only
  input, emoji, keyword-prefixed identifiers.
- No confirmed defect: every case produced correct tokens or the expected
  `E0001`/`E0003`/`E0004`/`E0005` diagnostic.
- Documented limitation: decomposed identifiers (`e` + combining acute) are
  rejected because combining marks are not identifier characters.
- Tests: `tests/lexer.rs` (12). Full suite: 449 passed.

## Phase 05 - Parser reliability (DONE)

- Inspected `src/parser.rs` and probed precedence/associativity (`*` over `+`,
  left-associative `-`/`/`, `==` looser than `<`, `&&` tighter than `||`,
  `as` tighter than arithmetic, unary minus), 12 malformed inputs, deep
  nesting, and Unicode identifiers.
- No confirmed defect: every probe produced correct values or a structured
  `E0101`/`E0102`/`E0106` diagnostic.
- Tests: `tests/parser.rs` (15) asserting AST shapes, match bindings and
  guards, enum payload declarations, trait/impl declarations, generic type
  parameters, Unicode identifiers, error codes, deep nesting, empty input.
- Full suite: 464 passed.

## Phase 06 - AST architecture (DONE)

Review findings:

- Ownership: nodes own their data (`String`/`Vec`) and derive `Clone`,
  `Debug`, `PartialEq`. The checker borrows `&Program`; the interpreter
  borrows except for closure bodies, which clone their block and captured
  environment by design.
- Source locations: every item, statement and expression carries a Span;
  `span()` accessors are manual per-variant matches (exhaustive, so a new
  variant cannot be forgotten).
- Extensibility: a new `Expr` variant requires edits in ast, parser, checker,
  interpreter, and vm - inherent to a hand-written compiler, documented in
  `TURCH_ARCHITECTURE_AUDIT.md`.
- Cloning: no unnecessary clone was found in the parser or checker; the
  interpreter clones function declarations on call, which is a measured
  performance topic for Phase 18/92, not an AST-architecture defect.
- Tests: `tests/ast_invariants.rs` walks every item/statement/expression
  variant of representative programs and asserts spans are ordered, inside the
  source, and contained in their parent. 3 tests, all passing.
- Full suite: 467 passed.

## Phase 07 - Source mapping infrastructure (DONE)

Mapping matrix (what exists and what is missing):

| Layer | Mapping | Status |
| --- | --- | --- |
| Source -> AST | byte Span on every node | EXISTS, tested (	ests/ast_invariants.rs) |
| AST -> checker diagnostics | spans carried into Diagnostic | EXISTS |
| Host -> extracted TURCH | SourceMap byte-accurate segments | EXISTS, tested (line and column) |
| TURCH diagnostics -> host | SourceMap::map_span | EXISTS, tested |
| Generated JS -> host JS | line-level VLQ source map (Node consumes it) | EXISTS, tested (structure + stack trace) |
| TypeScript errors -> host | line map remap | EXISTS, tested |
| Python -> host | line-preserving generation | PARTIAL (best effort) |
| AST -> VM bytecode | none: Op carries no span | MISSING |
| VM runtime errors | no span (E0401 without location) | MISSING (documented L2 in AUDIT_REPORT.md) |
| AST -> IR | no spans in Instruction/Terminator | MISSING |
| IR -> C / WASM | no mapping | MISSING |

- Tests: `tests/source_map.rs` (5): exact host line and column for a TURCH error in a block, second-block mapping, offset clamping, Unicode columns, and the JS source-map artifact structure (valid JSON, version 3, sources, non-empty mappings).
- Fixing the VM span gap is a real compiler change (a pc-to-span table plus error plumbing) and belongs with VM runtime reliability (Phase 45), where it is recorded as remaining work.
- Full suite: 472 passed.

## Phase 08 - Diagnostic engine (DONE)

- `Diagnostic` now has an explicit `severity()` (`Severity::Error`/`Warning`, derived from the `W` code family), `related` locations (`with_related(span, message)`), and a structured `suggestion` (`with_suggestion(span, replacement)`). Both render with file:line:column in the existing format.
- All existing construction sites keep working (the new fields are initialized in `Diagnostic::new`).
- Found while validating: the debug-build recursion-limit test overflowed the default 2 MiB test-thread stack at 32 call frames (~64 KiB per frame). Fixed by running that test on a 16 MiB thread and documenting that the effective safe depth depends on the host stack size.
- Tests: 2 new unit tests (severity, related/suggestion rendering). Full suite: 474 passed.

## Phase 09 - Error recovery (DONE)

- Added `parser::parse_recovering`: parses items/statements, records a diagnostic, synchronizes at the next item starter (or a closing brace), and continues, capped at `MAX_RECOVERED_ERRORS` (20). `parse` keeps its fail-fast contract for callers that need it.
- `load_source` uses recovery, so `turch check/run` reports several independent syntax errors; a recovered program is never executed (`run` returns the diagnostics).
- Lexer errors remain fail-fast (only parser errors recover) - documented and tested.
- Tests: 4 new in `tests/frontend.rs` (multiple errors, single error, cap, no execution, lexer fail-fast). Full suite: 479 passed.

## Phase 10 - Language conformance suite (DONE)

- Added `tests/conformance.rs`: a permanent, data-driven suite of 68 cases derived from `TURCH_LANGUAGE_SPECIFICATION.md`, each naming its specification section and expecting exact output, a checker code, or a runtime code.
- Sections covered: lexical structure, types and declarations, functions and generics, structures and enums, statements, expressions, closures, collections and iteration, Result propagation, numeric behavior, strings and conversions, modules/stdlib, traits, runtime model, and depth limits.
- Running the suite inside a 16 MiB thread keeps the call-depth case safe in debug builds (same host-stack finding as Phase 08).
- Full suite: 480 passed.

## Phase 11 - Type system audit (DONE)

Audited type forms and their checking paths:

| Form | Finding |
| --- | --- |
| Primitive (`Int`/`Float`/`String`/`Bool`/`Void`) | Mismatches are `E0202`; `Void` in value position `E0205` |
| Compound (`[T]`, tuple, `Map[K,V]`, `Result`) | Element/key/ok/err types checked; empty literals need annotation (`E0227`) |
| Generic parameters | Unification at call sites, opaque in bodies, `E0243` when uninferable |
| Function types | Checked in params, returns, struct fields, generic arguments |
| Enum payloads | Any resolved type, including composites; construction checks arity and type |
| Structs | Field types checked at construction/access/assignment; module structures type-checked (Phase 05 fix) |
| Traits | Method signatures checked against impls (`E0251`), argument types at call sites |
| Inferred types | Local inference only; no cross-function inference |

- No soundness defect found in this pass; every invalid probe was rejected before execution.
- Documented grammar limitation: a function stored in a struct field cannot be called directly (`h.f(2)` parses as a method call, `E0250`); extract it first.
- Tests: `tests/types.rs` extended to 30 (6 new: generic function types, composite enum payloads, map of arrays, trait argument types, function-valued fields, Result match binding types).
- Full suite: 486 passed.

## Phase 12 - Type inference improvements (DONE)

- Smallest coherent improvement: Ok(...)/Err(...) now infer from the expected context. Before, they were only accepted inside a Result-returning function (E0237 even for let x: Result[Int, String] = Ok(5) or consume(Ok(7))). The checker now propagates the annotated let type and function-argument parameter type through check_expr_with_expected. It never applies to generic parameter types (unification handles those).
- No implicit conversions were introduced: a mismatched payload is still E0202 with the exact expected type.
- Tests: `tests/types.rs` +1 (ok_and_err_infer_from_the_expected_context). Full suite: 487 passed.

## Phase 13 - Generic function maturity (DONE)

Tested: multiple type parameters, nested generic calls, recursive and mutually recursive functions, generic functions across modules, tuples containing type parameters, Result with a type parameter, and argument consistency across parameters. No defect was found: every supported shape works in the interpreter and (where in the scalar core) in the VM.

Documented limits (tested as rejections): type parameters have no trait constraints (`value.show()` on `T` is `E0249`), and explicit type arguments (`id[Int](1)`) are a parse error.

- Tests: 5 new in `tests/generics.rs` (16 total). Full suite: 492 passed.

## Phase 14 - Generic data structures (DONE)

- `struct Box[T] { value: T }` and multi-parameter `struct Pair[A, B]` are parsed, checked, and reported as `Type::Instance(name, args)`.
- `Box[Int]` type references work in annotations, parameters, returns, and nested positions; construction infers arguments from field values; field access substitutes the instance arguments.
- Generic functions unify against instances (`fn unbox[T](box: Box[T]) -> T`). Box[Int] and Box[String] are distinct types (E0202).
- Diagnostics: `E0254` bare generic name, `E0255` wrong type-argument count, `E0219` unknown type, `E0243` uninferable parameter.
- The runtime is unchanged: structures are untyped at runtime, so the interpreter and VM need no modification (the VM still rejects structures).
- Old limitation test updated to pin the new behavior (`generic_structs_are_now_supported`).
- Tests: `tests/generic_structs.rs` (13). Full suite: 505 passed.
- Not implemented: generic enums, methods on generic structures, explicit type arguments at construction (`Box[Int] { ... }`).

## Phase 15 - Generic constraints (DONE)

- Design: the smallest coherent constraint is a single trait bound per type parameter, n render[T: Show](value: T) -> String. Inside the body, alue.show() is checked against the trait''s method signature (with Self bound to T). At call sites the checker requires the substituted argument type to implement the trait (E0256).
- Implemented in AST (TypeParam.bound), parser ([T: Show]), checker (FunctionSignature.bounds, 	ype_param_bounds, check_bound_method, call-site enforcement).
- Diagnostics: E0249 (unbounded parameter used as receiver), E0250 (method not in the trait), E0246 (unknown trait), E0256 (argument does not implement the bound), E0202/E0204 (argument types/arity).
- Runtime unchanged: dispatch is still by the concrete structure name.
- Tests: `tests/generic_bounds.rs` (8). Full suite: 513 passed.
- Not implemented: multiple traits per parameter (T: A + B), bounds on generic structures (parsed but not enforced), bounds on module-level functions, trait objects.

## Phase 16 - Trait system maturity (PARTIAL)

- Audited trait declarations, impl conformance, and method resolution. Resolution already works for arbitrary receivers (field access, call results, indexed elements), verified with tests.
- Fixed a real inconsistency: a trait method without `self` was accepted by the checker but crashed at runtime because the receiver is always passed as argument 0. Trait methods now require `self` first (`E0257`), and impl methods must match (`E0251`).
- Not implemented: default method bodies, associated functions (`impl S { fn new() -> S }`), trait objects, multiple bounds.
- Tests: 4 new in `tests/traits.rs` (self rules, arbitrary receivers, duplicate impl method). Full suite: 517 passed.

## Phase 17 - Trait bounds (DONE)

- Multiple bounds per parameter: `fn describe[T: Show + Scale](value: T)`. Each bound''s methods are available; a method declared by more than one bound is ambiguous (`E0258`).
- Every bound is enforced at the call site (`E0256` names the missing trait).
- The same bound syntax is parsed on structure type parameters, but structure bounds are not enforced yet (documented).
- Tests: 3 new in `tests/generic_bounds.rs` (11 total). Full suite: 520 passed.

## Phase 18 - Associated types (DONE, subset)

- Design decision: associated types are checked through the existing
  substitution machinery. A trait declares `type Item`; the name is in scope
  in the trait's method signatures (as `Param("Item")` alongside `Self`). An
  impl binds `type Item = Int`; conformance substitutes the bindings before
  comparing method signatures. The registered `Struct.method` signature stays
  concrete, so call sites need no change.
- Diagnostics: `E0259` missing binding, `E0260` binding not declared by the
  trait, `E0251` method/signature mismatch after substitution, `E0252`
  duplicate binding.
- Tests: 4 new in `tests/traits.rs` (22 total): two impls with different
  `Item` types, missing/extra binding, mismatch. Full suite: 524 passed.
- Not implemented: `Self.Item` in source type annotations (write the concrete
  type in impl bodies), associated types on generic traits, associated
  functions.

## Phase 19 - Type aliases (DONE)

- `type Name = Type` at top level, resolved everywhere a type is used
  (bindings, parameters, returns, fields, collection elements, generic
  arguments).
- Chained aliases resolve; cyclic aliases are `E0261`; duplicate aliases are
  `E0262`.
- Aliases are program-wide and are expanded during resolution, so the runtime
  is unchanged.
- Tests: `tests/type_aliases.rs` (8).
- Not implemented: aliases inside modules (module programs do resolve them,
  since each module is checked by a nested checker with its own alias table),
  visibility modifiers, generic aliases (`type Pair[T] = ...`).
