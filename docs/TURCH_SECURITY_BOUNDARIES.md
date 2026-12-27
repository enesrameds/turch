# TURCH Security Boundaries

Phase 25 of the 30-phase mission. Date: 2026-12-13.
This is the consolidated trust model for the TURCH project. It complements
`SECURITY_REVIEW.md` (runtime) and `POLYGLOT_SECURITY_BOUNDARIES.md` (host
embedding). Nothing here claims isolation that does not exist.

## 1. Core statement

**TURCH is not a sandbox.** The compiler and runtime do not restrict
filesystem access, CPU time, memory, or wall-clock time. Running a TURCH
program is equivalent to running a small native program with the invoking
user's permissions.

## 2. Trust model

| Input | Trust | Why |
| --- | --- | --- |
| `.turch` source | Must be trusted | Executed with user permissions |
| Host files (JS/TS/PY) | Must be trusted | Executed by their own runtime |
| Module names | Constrained | Identifiers only; no paths |
| Bridge JSON | Untrusted structure | Depth-limited, validated, errors are values |
| Host values into TURCH | Untrusted data | Explicit conversion, no silent coercion |
| `TURCH_BIN`, `PYTHON` | Trusted configuration | Select which executable runs |

## 3. Attack surface and current handling

| Surface | Handling |
| --- | --- |
| Lexer/parser on arbitrary text | Bounded recursion (depth 32), fuzz-tested, no panics found |
| Checker on arbitrary AST | Depth limit (`E0239`), fuzz-tested through `check_source` |
| VM on arbitrary bytecode | Out-of-range jumps and stack underflow are diagnostics; **no instruction budget**, so adversarial bytecode can loop forever by design (see §5) |
| CLI argument handling | Validated; no shell, `Command` with argv arrays |
| Module resolution | Names are identifiers; `../evil` is a parse error |
| File I/O (`io`) | Unrestricted by design |
| Polyglot scanning | Line-bounded; random input fuzzed across 16 presets |
| Bridge JSON | Nesting limit 64, malformed input answered with an error, session survives |
| Generated host code | All embedded strings JSON-encoded; no shell |
| Temp/artifact files | Written next to the source with truncate-in-place |

## 4. Verified properties

- No `unsafe` blocks in `src/` (search of `src/*.rs`).
- No third-party Rust dependencies (`Cargo.lock` contains only `turch`).
- No panic found by the bounded fuzz suites: lexer, parser/checker, VM
  bytecode, polyglot host scanner, JSON parser, JSON round-trip.
- No shell invocation anywhere in the execution paths.
- `import ../evil` fails at parse time.
- A malformed bridge message does not kill the session.

## 5. Resource exhaustion (accepted risk)

- **No CPU, memory, or wall-clock limits.** A TURCH program can loop or
  allocate until killed. This includes a legitimate `while true { }`.
- The VM has no instruction budget either: a backward jump is a legal loop, so
  arbitrary bytecode can run forever. The fuzz harness therefore only emits
  forward jumps; this is a property of the test, not a VM protection.
- The polyglot bridge caps a single response at 64 MiB (JS client) and the
  shared buffers at 16 MiB request / 64 MiB response.
- Recommended mitigation for untrusted use: an OS container, a restricted
  user, or a VM.

## 6. Memory safety

The implementation is safe Rust (no `unsafe`), so memory safety rests on the
compiler. Reference-counted values leak cycles; that is an availability issue,
not memory corruption. Host callbacks and references are JSON-copied across
processes.

## 7. What is explicitly NOT claimed

- No sandbox, capability system, or permission model.
- No thread safety (the bridge is single-threaded per program).
- No protection against malicious host code - the host is native code.
- No cryptographic integrity for package content hashes (FNV-1a prototype).
- No protection against a hostile `TURCH_BIN` or `PYTHON`.

## 8. Fuzz coverage summary

| Target | Suite | Bounded by |
| --- | --- | --- |
| Lexer/checker | `tests/audit.rs` | 500 inputs |
| Interpreter vs VM | `tests/audit.rs` | 200 programs |
| VM bytecode | `tests/vm_fuzz.rs` | 300 chunks, forward jumps |
| Polyglot scanner | `tests/polyglot_fuzz.rs` | 16 presets x 40 sources |
| JSON parser | `tests/polyglot_fuzz.rs` | 500 inputs |
| JSON round-trip | `tests/polyglot_fuzz.rs` | 300 values |

All deterministic with fixed seeds, offline, and bounded.

## 9. Review 2026-12-15 (Phase 97 of the 100-phase mission)

Re-verified after the latest changes; no sandbox claim is made.

| Area | State |
| --- | --- |
| `unsafe` code | None in `src/*.rs` (verified again) |
| Third-party Rust dependencies | None (`Cargo.lock` contains only `turch`) |
| Parser robustness | Depth limited (32), recovery capped (20 diagnostics), fuzzed |
| Bytecode validation | Stack balance, jump and call targets, call arity, cast targets, fall-through (`E0400`) before execution |
| Resource exhaustion | No CPU/memory/time limit in the language; bridge buffers bounded (16 MiB request / 64 MiB response); no VM instruction budget (backward jumps are legal loops) |
| Host callbacks | Registered per program, invoked through the bridge; exceptions become `E0336`; async rejected |
| Host references | Per-program registry, explicit release, unknown ids rejected; process-shared permissions |
| Module loading | Import names are identifiers (no path traversal); modules read from the importing file's directory |
| File operations | `io.read_file`/`write_file`: any path the user can access; no sandbox |
| Package manager | Local path dependencies only; no downloads; no install scripts; FNV-1a hashes are not cryptographic |
| Native backend | `turch native` invokes the system C compiler - it executes code just like any build tool |
| Polyglot runtime | Host code is native code with the user's permissions (`POLYGLOT_SECURITY_BOUNDARIES.md`) |
| Generated artifacts | Written next to the source; successful polyglot runs clean up; `turch clean` removes the rest |

Trust model (unchanged): run only code you trust; use an OS container, a
restricted user, or a VM if isolation is required.