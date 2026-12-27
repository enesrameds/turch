# TURCH Benchmark Report

Version: `0.1.0-beta` (current development snapshot)
Measured: 2026-12-09/10 on the audit machine
Purpose: report what the current build actually costs, including results that
are unflattering.

## 1. Environment

| Item | Value |
| --- | --- |
| OS | Windows 11 |
| CPU | Intel Core i5-13400F |
| Memory | 32 GB |
| Rust | rustc 1.100.0, cargo 1.100.0 |
| Profile | release: `opt-level = 3`, LTO, one codegen unit, stripped |
| Binary | `target/release/turch.exe`, 1,162,752 bytes |

## 2. Method

- Seven process runs per case; the **median** is reported, with min and max.
- Each sample includes process startup, file read, lexing, parsing, checking,
  and execution (or checking only, for `turch check`). This is end-to-end
  behavior, not a microbenchmark inside the interpreter.
- Output is redirected to `$null`; the workloads print a checksum so the work
  cannot be optimized away.
- The same binary is used for every row. No tuning was applied between cases.
- The machine was otherwise idle; Windows background tasks still introduce
  variance, which is why min/max are shown.

Workloads (`benchmarks/`):

```turch
// loop_1m.turch
let total = 0
for n in 0..1000000 {
    total = total + n % 97
}
print(total)
```

```turch
// calls_100k.turch
fn add(a: Int, b: Int) -> Int {
    return a + b
}

let total = 0
for n in 0..100000 {
    total = add(total, n % 13)
}
print(total)
```

`empty.turch` contains a single comment.

## 3. Results

### 3.1 Execution

| Workload | Engine | Median | Min | Max |
| --- | --- | ---: | ---: | ---: |
| `turch version` | startup only | 24.3 ms | 22.6 ms | 67.9 ms |
| `empty` | interpreter | 23.6 ms | 22.3 ms | 24.6 ms |
| `empty` | VM | 22.2 ms | 21.7 ms | 24.4 ms |
| `loop_1m` | interpreter | **245.6 ms** | 227.8 ms | 253.2 ms |
| `loop_1m` | VM | **462.7 ms** | 443.3 ms | 482.9 ms |
| `calls_100k` | interpreter | 153.1 ms | 146.9 ms | 197.8 ms |
| `calls_100k` | VM | **134.0 ms** | 127.4 ms | 145.8 ms |

Subtracting the ~23 ms startup floor:

| Workload | Interpreter | VM | VM / interpreter |
| --- | ---: | ---: | ---: |
| `loop_1m` | 222 ms | 440 ms | **1.98× slower** |
| `calls_100k` | 130 ms | 111 ms | **1.17× faster** |

### 3.2 Frontend scaling (`turch check`)

Files of 1,000, 5,000, and 10,000 flat `let` statements:

| Statements | Median | Min | Max |
| ---: | ---: | ---: | ---: |
| 1,000 | 24.2 ms | 23.3 ms | 27.5 ms |
| 5,000 | 29.8 ms | 28.0 ms | 36.7 ms |
| 10,000 | 33.5 ms | 31.5 ms | 59.9 ms |

The fixed cost (startup plus reading the binary) is roughly 22 ms. The marginal
cost is about **1.0 ms per 1,000 statements**, consistent with a linear
single-pass lexer, recursive-descent parser, and tree-walking checker. No
super-linear behavior was observed at these sizes; the nesting limit of 32
prevents the deep-recursion shapes that used to crash.

### 3.3 Artifacts

| Artifact | Size |
| --- | ---: |
| Release binary | 1,162,752 bytes |
| Generated documentation site (`docs/index.html`) | 396,121 bytes |
| Source directories (`src/`, `tests/`, `website/`, `examples/`, `benchmarks/`, `polyglot/`, `research/`) | 748,878 bytes |

The project has no third-party dependencies; `Cargo.lock` contains only the
`turch` package.

## 4. Interpretation

- **The VM is not faster overall.** On a loop of one million iterations it is
  about twice as slow as the interpreter. The VM dispatches a
  `Vec<Op>` in a loop, clones values eagerly, uses a flat variable map with
  string keys, and has no constant pool or register allocation. Bytecode alone
  does not make an interpreter fast.
- **The VM is faster on named calls.** 100,000 calls are about 17% cheaper in
  the VM. Call setup in the tree-walker clones an environment for each call;
  the VM uses a simpler frame path for the scalar subset it supports.
- **Frontend cost is dominated by process startup.** For small files, `check`
  is essentially the cost of launching the binary. Large flat files scale
  linearly.
- **These numbers are not a language comparison.** The earlier report included
  Rust and Python context rows measured end-to-end; those are not reproduced
  here because they depend on toolchain versions and measurement scripts, and
  they do not change the conclusion: TURCH is a tree-walking interpreter for
  small programs, not a performance language.
- **The VM's subset matters.** It cannot run the composite-value benchmarks, so
  the comparison is limited to scalar loops and calls. A fairer VM benchmark
  needs composite values and scope frames, which do not exist yet.

## 5. Threats to validity

- Windows-only measurement; Linux and macOS may differ, especially process
  startup.
- Process startup and antivirus scanning are included in every sample and
  dominate the small workloads.
- Seven samples are enough to see the loop and call gap, but not enough for
  tight confidence intervals. The min/max spread is reported rather than
  hidden.
- Background OS activity produced at least one outlier (`version` max 67.9 ms);
  medians are used for this reason.
- The debug build is much slower and is not representative; all rows use
  `--release`.

## 6. Reproduction

```sh
cargo build --release
./target/release/turch run benchmarks/loop_1m.turch
./target/release/turch run --vm benchmarks/loop_1m.turch
./target/release/turch run benchmarks/calls_100k.turch
./target/release/turch run --vm benchmarks/calls_100k.turch
```

On Windows PowerShell, use `.\target\release\turch.exe` and wrap each command
in `Measure-Command` (or the `bench.ps1` script used for this report) to
include process startup. Run each case at least five times and take the median.

## 7. Bottom line

The current build executes about 4.5 million loop iterations per second in the
interpreter (1,000,000 iterations in 222 ms excluding startup) and about 2.3
million per second in the VM. It handles 100,000 named calls in roughly 130 ms
(interpreter) or 111 ms (VM). Those are reasonable numbers for a dependency-free
tree-walker and an unoptimized stack VM, and they are reported without
comparing TURCH to production compilers.
