# TURCH Architecture Audit

Phase 01 of the 30-phase mission. Date: 2026-12-13.
This audit is based on the actual repository state, not on earlier reports.

## 1. Repository layout

```text
turch/
├── Cargo.toml, Cargo.lock        zero third-party dependencies
├── src/
│   ├── main.rs                  thin binary entry (3 lines)
│   ├── lib.rs                   crate root, module loader (180 lines)
│   ├── token.rs                 tokens and spans (156)
│   ├── lexer.rs                 UTF-8 lexer (440)
│   ├── ast.rs                   AST (376)
│   ├── parser.rs                recursive descent (1208)
│   ├── types.rs                 type representation (83)
│   ├── checker.rs               static checker (1933)
│   ├── interpreter.rs           tree-walking interpreter + bridge session (2123)
│   ├── vm.rs                    stack bytecode VM (748)
│   ├── diagnostics.rs           diagnostic rendering (200)
│   ├── cli.rs                   command dispatch and tools (1066)
│   └── polyglot/                host embedding subsystem (2900 total)
│       ├── markers.rs, scanner.rs, extractor.rs, source_map.rs
│       ├── mixed.rs, common.rs, bridge.rs, json.rs
│       └── javascript.rs, python.rs
├── tests/                       12 integration suites (~3100 lines)
├── examples/, benchmarks/, website/, docs/, research/, polyglot/examples/
└── *.md                         audit and design reports
```

## 2. Component diagram

```text
                    +---------------------------------------------+
host .js/.ts/.py -->| polyglot: markers/scanner/extractor/mixed  |
                    |   source map, JSON, JS and Python adapters  |
                    +---------------------+-----------------------+
                                          | extracted TURCH text
                                          v
 source .turch -------------------> lexer -> parser -> AST
                                          |
                                          v
                                     checker (types, scopes)
                                          |
                     +--------------------+--------------------+
                     |                                         |
                     v                                         v
              interpreter (reference)                   bytecode VM (subset)
                     |                                         |
                     +------------------+----------------------+
                                        |
                                   diagnostics
                                        |
                              cli (run/check/build/test/fmt/polyglot)
                                        |
                     bridge session <--> host adapters (JSON lines)
```

## 3. Subsystem status

| Subsystem | State | Evidence |
| --- | --- | --- |
| Lexer / parser | IMPLEMENTED | 30 language tests, 1200+ parser lines |
| Static checker | IMPLEMENTED | Two-phase checking, depth limits `E0106`/`E0239` |
| Interpreter | IMPLEMENTED (reference) | Complete semantics |
| Bytecode VM | EXPERIMENTAL | Scalar subset; rejects others with `E0400` |
| Standard library | IMPLEMENTED (small) | `math`, `string`, `collections`, `io`, `time`, `system` |
| Modules | IMPLEMENTED (flat) | No nested imports (`E0242`) |
| CLI | IMPLEMENTED | `run`, `check`, `build`, `test`, `fmt`, `polyglot`, `version`, `help`, internal `bridge` |
| Polyglot scanning | IMPLEMENTED | 16 presets |
| Mixed TURCH/host syntax | IMPLEMENTED (`--mixed`) | Deterministic classification, `E0508` |
| JavaScript/TypeScript adapter | IMPLEMENTED (limited) | Real Node execution |
| Python adapter | IMPLEMENTED (limited) | Real Python execution |
| Host callbacks | IMPLEMENTED (persistent bridge) | `E0336` errors |
| Shared references | EXPERIMENTAL prototype | Opt-in handles |
| Persistent bridge | IMPLEMENTED | `--bridge oneshot` fallback |
| Native compilation | RESEARCH | No backend |
| WebAssembly | RESEARCH | No output |
| Memory management | Rust ownership + Rc | No GC, cycles leak |
| LSP / package manager | NOT IMPLEMENTED | Documented as planned |

## 4. Technical debt inventory

### Architecture
1. **Two execution engines.** The VM supports only a scalar subset; every new
   language feature must be mirrored or explicitly rejected. There is no IR
   between the AST and either engine (`TURCH_IR_DESIGN.md` is future work).
2. **Monolithic modules.** `checker.rs` (1933), `interpreter.rs` (2123), and
   `cli.rs` (1066) each contain several separable concerns (bridge session,
   JS generation, Python generation, tooling).
3. **Flat module system.** A module cannot import another module; module
   structures/enums are not exported.
4. **No package manager, no LSP, no REPL, no debugger.**

### Language and type system
5. **No generics and no traits.** `Result` is the only parameterized type.
6. **No pattern destructuring or guards**; enum variants carry no payloads.
7. **No null/optional type**; absence must be modeled with sentinels or
   `Result`.
8. **Enums cannot carry payloads**, which limits `match`.
9. **Fixed collections**: arrays/tuples cannot grow; maps cannot be iterated.
10. **No array/map iteration** in `for` (ranges only).

### Runtime
11. **No automatic memory management.** `Rc<RefCell<...>>` leaks cycles.
12. **Call depth capped at 32**, parser/checker nesting at 32.
13. **No stdin**, no command-line arguments (`system.args` returns `[]`).
14. **No resource limits**; untrusted code is not sandboxed (documented).
15. **`i64` to `f64` conversions** can lose precision; JSON hosts are limited
    to 2^53.

### Tooling and quality
16. **Formatter is a reindenter**, not a formatter.
17. **Diagnostic code split between engines**: interpreter `E0302` vs VM
    `E0401` for integer overflow.
18. **Bridge protocol has no version field or capability handshake.**
19. **Host adapters duplicate logic** (JS and Python generators); only
    declaration collection and JSON are shared.
20. **Python traceback alignment** depends on blocks not expanding.
21. **Heuristic host declaration scan** for collision detection (not a JS/PY
    parser).
22. **Documentation counts drift** after every change; byte counts and test
    counts are updated manually.

### Safety
23. **No `unsafe` blocks** in `src/` (verified).
24. **No sandbox**: file I/O and process execution are unrestricted by design;
    documented in `SECURITY_REVIEW.md` and `POLYGLOT_SECURITY_BOUNDARIES.md`.

## 5. Prioritized recommendations

1. **Keep the interpreter as the reference; grow the VM only behind a
   compatibility matrix** (Phases 14-15).
2. **Language surface first**: generics and traits unlock the rest of the
   planned type system (Phases 5-6), but they are invasive - do them with a
   written design and a documented subset if necessary.
3. **Collections and iteration** (Phase 11) give the largest practical
   expressiveness per unit of risk.
4. **Split the monoliths along existing seams** (bridge session, adapters)
   without changing behavior.
5. **Standard library**: path, JSON, and string utilities (Phase 10).
6. **Tooling**: a real REPL (Phase 27) reuses `Session` and would be a strong
   developer-experience win.
7. **Keep documentation honest**: label experimental vs stable everywhere.

## 6. Verification

The audit was read-only. The repository builds and the suite passes at the
time of writing (`cargo test`: 232 passed, 0 failed).
