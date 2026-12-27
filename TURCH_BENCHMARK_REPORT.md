# TURCH Benchmark Report

Phase 29 of the 30-phase mission. Date: 2026-12-13.
Machine: Windows 11, Intel i5-13400F, 32 GB RAM, rustc/cargo 1.100.0,
Node v22.23.5, Python 3.12.10. Release profile (LTO, one codegen unit,
stripped).

Method: end-to-end process runs, 5-7 repetitions, **median** reported,
startup included, output discarded. Absolute numbers vary with machine load,
so comparisons within one table were measured in the same session and are more
trustworthy than comparisons across sections. No result is extrapolated.

## 1. Engine comparison (interpreter vs bytecode VM)

| Workload | Interpreter | VM | VM / interpreter |
| --- | ---: | ---: | ---: |
| `loop_1m` (1,000,000 iterations) | 304.0 ms | 363.4 ms | 1.20x slower |
| `calls_100k` (100,000 calls) | 95.1 ms | 144.0 ms | VM slower after the Phase 32 interpreter optimization |
| `fib_25` (recursive Fibonacci) | 142.1 ms | 256.0 ms | VM slower after the Phase 32 interpreter optimization |
| `version` (startup floor) | ~24 ms | ~24 ms | - |

The VM wins on call-heavy code and loses on tight loops. It is not the
default engine.

Earlier in the same project the `loop_1m` ratio was 1.88 before the Phase 15
dispatch optimization; the same-session ratio is now 1.14-1.20 depending on
load. The improvement is real, the exact value is noisy.

## 2. Language feature costs (interpreter)

| Workload | Median |
| --- | ---: |
| `structs_100k` (construction + field access) | 127.4 ms |
| `foreach_100k` (10,000 x 10-element array loop) | 69.3 ms |
| `fib_25` (242,785 calls) | 508.3 ms |

The VM cannot run the structure or for-each workloads (rejected with
`E0400`); only the interpreter numbers are reported for them.

## 3. Polyglot bridge

| Case | Median |
| --- | ---: |
| Node baseline (equivalent plain JS) | 210.9 ms |
| `polyglot run` JS, 2 TURCH blocks | 303.8 ms |
| Python baseline (equivalent) | ~40 ms |
| `polyglot run` Python, 1 TURCH block | ~119 ms |
| `polyglot build` (no execution) | 24.6 ms |

## 4. Persistent vs one-shot bridge

| Workload | One-shot | Persistent | Change |
| --- | ---: | ---: | ---: |
| JS 10 segments | 318 ms | 143 ms | 55% faster |
| JS 50 segments | 1281 ms | 171 ms | 87% faster |
| JS 20 TURCH calls | 538 ms | 145 ms | 73% faster |
| PY 10 segments | 317 ms | 138 ms | 56% faster |
| PY 50 segments | 1201 ms | 122 ms | 90% faster |

Crossover is at 2-3 segments; a single segment is slightly slower with the
persistent client (client setup).

## 5. Callbacks and shared references

| Case | Median |
| --- | ---: |
| 100 host-callback invocations (persistent) | dominated by round trips; measured with the 20-call workload above |
| 100 reference property reads | 64 ms |
| 100 local copy reads | 8 ms |

A reference read costs one bridge round trip (~0.6 ms), about 8x a local copy
read. A reference is O(1) to pass regardless of object size, while a copy is
O(size).

## 6. Large values and frontend

| Case | Value |
| --- | ---: |
| 100,000-element array + 1 MB string into TURCH | 73 ms in-program, 0.34 s total |
| `turch check`, 1,000 statements | 24.2 ms |
| `turch check`, 5,000 statements | 29.8 ms |
| `turch check`, 10,000 statements | 33.5 ms |
| Release binary | 1,162,752 bytes (before the 30-phase additions) |

The frontend scales linearly (~1 ms per 1,000 flat statements above the
~22 ms startup floor).

## 7. Threats to validity

- Windows-only measurements.
- High machine-load variance; medians of few samples.
- Process startup dominates small workloads.
- The VM measurements exclude features it cannot run, so the engine
  comparison is not uniform across workloads.
- Numbers from different sections may have been taken under different load;
  prefer ratios measured together.

## 8. Reproduction

```sh
cargo build --release
./target/release/turch run benchmarks/loop_1m.turch
./target/release/turch run --vm benchmarks/loop_1m.turch
./target/release/turch run benchmarks/fib_25.turch
./target/release/turch run --vm benchmarks/fib_25.turch
./target/release/turch run benchmarks/structs_100k.turch
./target/release/turch run benchmarks/foreach_100k.turch
```

On Windows PowerShell use `.\target\release\turch.exe` and wrap each command
in `Measure-Command` to include process startup. Run each case at least five
times and take the median.

## 9. What was not measured

- Memory peaks per workload (only sampled earlier: ~11 MiB TURCH CLI,
  ~32 MiB Node).
- Linux/macOS.
- Concurrent runs.
- Compile time of the release build (earlier: ~15 s incremental).

## 10. Reproducible suite runner (2026-12-15)

`benchmarks/run_bench.py` measures every workload in both engines (where the VM
supports it) and the compilation time, and prints a Markdown table:

```sh
cargo build --release
python benchmarks/run_bench.py --runs 7
```

Latest run (`--runs 5`, median ms, this machine):

| workload | interpreter | vm |
| --- | ---: | ---: |
| `empty` | 32.3 | 31.8 |
| `loop_1m` | 273.7 | 276.4 |
| `calls_100k` | 100.1 | 127.6 |
| `fib_25` | 157.1 | 293.4 |
| `structs_100k` | 100.3 | - |
| `foreach_100k` | 58.9 | - |

Compilation (`turch check`, 10,000 statements): 40.4 ms.

Reading: after the interpreter''s function-table fix (Phase 32) the VM is no
longer faster on call-heavy workloads; `-` means the VM rejects the construct.
Absolute numbers vary with machine load; the runner reports the environment
with every table.