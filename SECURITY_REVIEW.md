# TURCH Security Review

Review date: 2026-12-09
Scope: `0.1.0-beta`, current development snapshot
Question this document answers: **can TURCH run untrusted code safely?**

**No. TURCH is not a sandbox.** Running a `.turch` program is equivalent to
running a small native program with the permissions of the user who started it.
The runtime does not restrict filesystem access, CPU time, memory, or wall-clock
time. Nothing in this repository should be described as sandboxed, isolated, or
safe for untrusted input.

This review states what the runtime can and cannot do, with file and line
references, so the boundary is explicit rather than implied.

## 1. Trust model

| Asset | Exposure |
| --- | --- |
| Local files readable by the user | Readable and writable through `io` |
| CPU and wall-clock time | Unbounded; no instruction budget |
| Process memory | Unbounded until the OS kills the process |
| Environment variables | Not exposed |
| Command-line arguments | Not exposed (`system.args` returns an empty array) |
| Network | Not exposed; no socket API |
| Native code / FFI / `eval` | Not exposed; there is no such construct |
| Subprocesses | Not exposed; the stdlib never spawns a process |

The compiler itself is a single Rust binary with no third-party dependencies
(`Cargo.lock` contains only the `turch` package). There is no plugin loading and
no build script that executes downloaded code.

## 2. Findings

### S1 — Unrestricted filesystem access (HIGH)

Affected: `src/interpreter.rs`, `io.read_file` and `io.write_file`.

```turch
import io

let secret = io.read_file("C:/Users/User/.ssh/id_rsa")
io.write_file("C:/Users/User/Desktop/overwritten.txt", "data")
```

Both functions pass the path directly to `std::fs::read_to_string` /
`std::fs::write`. There is no root directory, no allow-list, no canonicalization
check, and no confirmation. `write_file` creates or truncates the target file.
Errors are returned as `Result` values, so a failed read is not even noisy.

Impact: a malicious or careless program can read any file the user can read and
overwrite any file the user can write. On Windows this includes the user's
profile, documents, and startup folder.

Recommendation: if TURCH is ever used for untrusted code, add an explicit
capability model (`--allow-io=<dir>`) that canonicalizes paths and rejects
escapes from the allowed root. Until then, document the trust boundary at every
entry point.

### S2 — No CPU or wall-clock limit (HIGH)

Affected: `src/interpreter.rs` evaluation loop, `src/vm.rs` execution loop.

```turch
while true {
    // spin forever
}
```

The process runs until it is killed. There is no fuel counter, timeout, or
watchdog, and the CLI exposes no limit flag. A file served to a CI job or an
editor plugin can hang the host indefinitely.

Recommendation: add an instruction budget or a `--timeout` flag before any
long-running or automated use. A checked counter in the interpreter loop is a
small change.

### S3 — Unbounded memory growth (HIGH, same class as S2)

Strings concatenate without a cap, maps grow without a cap, and closure
environments clone values. A loop that doubles a string each iteration exhausts
memory quickly:

```turch
let s = "x"
while true {
    s = s + s
}
```

There is no allocator hook, memory quota, or graceful `E03xx` diagnostic for
allocation failure; Rust aborts the process on allocation failure.

### S4 — Self-referential structures leak (MEDIUM)

Affected: `Value::Struct`, `Array`, `Tuple`, `Map`, `Closure` — all
`Rc<RefCell<...>>` (`src/interpreter.rs`).

```turch
struct S {
    f: fn() -> Int
}

let s = S { f: fn() -> Int { return 1 } }
s.f = fn() -> Int {
    let t = s      // the closure captures `s`
    return 1
}
// s -> closure -> captured environment -> s is a reference cycle
```

A loop that builds such values repeatedly grows without bound in a
long-running process. Reference counting cannot reclaim a cycle. This is a
correctness and availability issue, not memory corruption: Rust's borrow
checker still prevents use-after-free.

### S5 — Information disclosure through `system` and `time` (LOW)

`system.platform` returns `std::env::consts::OS` and `time.now` returns the
wall clock in milliseconds since the Unix epoch. Both are benign in isolation
but leak host details to a program that is otherwise filesystem-only. There is
no environment-variable, username, or hostname access.

### S6 — Import path traversal is structurally limited (LOW, by accident)

Affected: `src/lib.rs` module loader.

The loader builds `base.join(format!("{}.turch", import.module))`. Because
`import.module` comes from the lexer's identifier rule, it cannot contain `/`,
`\`, `..`, or `:`. An import like `import ../evil` is a lex error, not a path
escape. This is a real mitigation, but it is a side effect of identifier
lexing rather than an explicit security check; a symlink named `helper.turch`
inside the source directory can still point anywhere, and `io` bypasses this
entirely.

### S7 — Panic surface (LOW)

The audit fixed the one reproducible host panic it found: `i64::MIN / -1` in
the VM (see `AUDIT_REPORT.md`, C1). Arithmetic is otherwise checked and reports
`E0301`/`E0302`.

A search of `src/` for `panic!`, `unreachable!`, `unwrap`, and `expect` finds no
user-triggerable panic in the final build. The remaining sites are:

- one `unreachable!()` in the VM's comparison helper, guarded by the caller's
  operator match;
- scope-stack `unwrap`/`expect` calls in the checker and interpreter that assume
  the scope stack is non-empty (an internal invariant, not source-dependent);
- test-only unwraps.

Remaining crash paths are allocation failure (S3) and an internal invariant
violation, which would be a compiler bug rather than a language-level error.
The parser and checker depth limits (C2) removed the stack-overflow class
entirely.

### S8 — Compiler input handling (INFORMATIONAL)

- Source is read as UTF-8; invalid UTF-8 is a read error (`E0241` for modules,
  CLI exit code 2 for the main file), not a panic.
- A leading UTF-8 BOM is accepted (fixed in the audit after it was found to be
  rejected as `E0001`).
- There is no macro, `include`, or `eval` facility, so source text cannot
  trigger code generation or host execution beyond the program itself.
- Nesting is capped at 32 in the parser and checker; the AST fed to both
  engines is therefore bounded.

## 3. What is *not* a vulnerability

- **No shell injection**: the stdlib never invokes a shell or a subprocess.
- **No network**: there is no socket, HTTP, or DNS API.
- **No unsafe Rust in the audited modules**: `src/` contains no `unsafe` blocks.
  Memory safety rests on the Rust compiler.
- **No dependency supply chain**: zero third-party crates.
- **No dynamic loading**: no `dlopen`, `libloading`, or plugin ABI.

## 4. Recommendations, in priority order

1. **State the boundary everywhere.** README, getting-started page, and CLI help
   should say that TURCH runs with the user's permissions and is not a sandbox.
   This review and `AUDIT_REPORT.md` now do; the CLI help still does not.
2. **Add a capability flag before untrusted use.** `--allow-io=<dir>` with
   canonicalized paths and an explicit deny-by-default mode. Keep the current
   behavior as the default for local development.
3. **Add a fuel/time limit.** A counter in the interpreter and VM loops, exposed
   as `--max-steps` or `--timeout`. This also makes fuzzing and CI safe.
4. **Add a memory quota or at least a documented limit.** A simple allocation
   counter around string and collection growth is enough to fail gracefully.
5. **Decide on cycles.** Either document `Rc` cycles as a known leak (current
   state) or add `Weak` fields / a cycle collector. Do not claim automatic
   memory management until then.
6. **Keep the zero-dependency posture.** It is a genuine security advantage for
   a language this size; do not add a crate for convenience without review.

## 5. Verification

- `io.read_file` / `io.write_file` behavior confirmed by executing the examples
  above on the audit machine (Windows 11).
- Infinite loop and memory growth confirmed to hang/grow until killed.
- `system.args` confirmed to return an empty array (`src/interpreter.rs`).
- No `unsafe` blocks: `Select-String -Path src\*.rs -Pattern '\bunsafe\b'`
  returns nothing.
- Import traversal rejected at the lexer, confirmed with `import ../evil`.

## 6. Bottom line

TURCH is a language implementation, not a security boundary. Its compiler is
small, dependency-free, and free of `unsafe`, which is a good starting point.
Its runtime is deliberately unrestricted and offers no isolation, no resource
limits, and no cycle collection. Treat every `.turch` file as code you chose to
run, because that is exactly what it is.
