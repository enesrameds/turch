# TURCH Interpreter vs VM Compatibility Matrix

Phase 14 of the 30-phase mission. Date: 2026-12-13.
Status: the interpreter is the semantic reference; the stack bytecode VM
(`turch run --vm`, `turch build`) is EXPERIMENTAL and supports a subset.
Pinned by `tests/vm_compat.rs`.

Legend: YES = accepted, with identical output to the interpreter (tested);
NO = rejected at VM compile time with `E0400`, never silently divergent.

## 1. Language features

| Feature | VM | Notes |
| --- | --- | --- |
| Int/Float/String/Bool literals | YES | |
| `Void` values | YES | |
| Arithmetic `+ - * / %` | YES | Checked; overflow is `E0401` |
| String concatenation and comparison | YES | |
| Comparisons and equality | YES | |
| Unary `-`, `!` | YES | |
| Short-circuit `&&` / `||` | YES | Jump-based (fixed in the 0.2 audit) |
| `as` scalar conversions | YES | Added in Phase 14 (`Op::Cast`) |
| `let`, reassignment | YES | |
| `if` / `else` | YES | |
| `while` | YES | |
| `for` over an integer range | YES | |
| `break` / `continue` | YES | |
| Named function calls, recursion | YES | |
| Generic functions | YES | Types are erased |
| Early `return` | YES | |
| Top-level statements | YES | |
| Structures, arrays, tuples, maps | NO | Composite values |
| Field/index access, struct literals | NO | |
| Closures and function values | NO | |
| `Result`, `Ok`, `Err`, `?` | NO | |
| Enums, `match` | NO | |
| `for` over a collection | NO | |
| Variable shadowing in nested scopes | NO | The VM uses a flat variable map |
| Shadowing a named function | NO | |
| Qualified/module calls, imports, stdlib | NO | |
| Trait method dispatch | NO | |
| Host callbacks / references (bridge) | NO | Bridge-only feature |

## 2. Error behavior

| Situation | Interpreter | VM |
| --- | --- | --- |
| Integer overflow | `E0302` | `E0401` (documented difference) |
| Division by zero | `E0301` | `E0301` |
| Unsupported construct | n/a | `E0400` at compile time |
| Internal VM failure | n/a | `E0401` |
| Source location | span on every diagnostic | span attached from the failing instruction (Phase 45) |

The VM never runs a construct it cannot model: rejection happens before
execution.

## 3. Performance (release, this machine)

| Workload | Interpreter | VM |
| --- | ---: | ---: |
| `loop_1m` | 258.1 ms | 102.1 ms |
| `calls_100k` | 98.4 ms | 68.6 ms |
| `fib_25` | 148.9 ms | 141.8 ms |

(Median of 7, release, 2026-12-28, after slot-based locals; two consecutive
benchmark runs agreed within ~1 ms. Before slots the same workloads measured
VM 357.9 / 112.9 / 212.7 ms against interpreter 260.3 / 96.7 / 146.7 ms.)

The VM is now faster than the interpreter on these workloads, narrowly on
`fib_25`. It is still not the default engine: the tree-walking interpreter
remains the semantic reference and covers constructs the VM rejects.

## 4. Why the remaining gaps are not small additions

Composite values (structures, arrays, maps, tuples) need a heap value model,
not just new instructions; closures need captured environments; `Result` and
enums need tagged values. Those are the same reasons the VM uses a flat
slot-indexed frame today. Expanding the VM is tracked as future work, and the
interpreter stays the reference.
