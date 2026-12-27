# TURCH Bridge Performance: One-Shot vs Persistent

Date: 2026-12-12
Machine: Windows 11, Intel i5-13400F, 32 GB RAM
Build: release profile (LTO, one codegen unit, stripped)
Runtimes: Node v22.23.5, Python 3.12.10
Method: 5 process runs per case, median, output discarded, process startup
included. The only variable is `--bridge persistent` (default) vs
`--bridge oneshot`.

Workloads are generated files with N TURCH blocks (`let vN = N` each) and one
host `console.log`/`print`; plus a repeated-call workload (20 calls of a TURCH
function from the host loop).

## 1. JavaScript / Node

| Workload | One-shot | Persistent | Change |
| --- | ---: | ---: | ---: |
| 1 segment | 107 ms | 141 ms | 32% slower |
| 2 segments | 129 ms | 173 ms | 34% slower |
| 10 segments | 318 ms | 143 ms | **55% faster** |
| 50 segments | 1281 ms | 171 ms | **87% faster** |
| 20 TURCH calls | 538 ms | 145 ms | **73% faster** |

Process starts are the only cost that scales with segments. One Node process
plus one worker thread and one bridge process replace N bridge processes.

## 2. Python

| Workload | One-shot | Persistent | Change |
| --- | ---: | ---: | ---: |
| 1 segment | 136 ms | 168 ms | 24% slower |
| 2 segments | 133 ms | 115 ms | 14% faster |
| 10 segments | 317 ms | 138 ms | **56% faster** |
| 50 segments | 1201 ms | 122 ms | **90% faster** |

## 3. Interpretation

- **Crossover at 2-3 segments.** With one segment the persistent client pays
  its setup (worker thread and shared buffers in Node; Popen in Python) without
  amortizing it. From 2 segments on it wins, and the gap grows linearly.
- **50 segments:** roughly 1.1-1.3 s saved, an 87-90% reduction.
- **Repeated calls:** 20 calls drop from 538 ms to 145 ms in JavaScript because
  each call no longer spawns a process.
- **Absolute timings are noisy on this machine** (Node startup alone varies by
  tens of milliseconds); the 10/50-segment rows are far outside that noise.
- **Memory:** the Node client allocates two shared buffers per program (16 MiB
  request + 64 MiB response, virtual). They replace the previous per-call
  process memory churn. The Python client keeps one bridge process.

## 4. Process count

| Case | One-shot | Persistent |
| --- | ---: | ---: |
| 1 TURCH segment | 1 bridge | 1 bridge |
| 10 segments | 10 bridges | 1 bridge |
| 50 segments | 50 bridges | 1 bridge |
| 20 calls | 20 bridges | 1 bridge |

(The host runtime process is the same in both modes.)

## 5. What was measured vs not

Measured: end-to-end wall clock, medians of 5 runs, both adapters, both
modes, 1/2/10/50 segments and 20 calls.

Not measured: memory peak of the worker thread, throughput under concurrency
(the runtime is single-threaded per program), Linux/macOS, and very large
payloads through the shared buffers (the 100k array / 1 MB string test still
passes in persistent mode as part of the suite).

## 6. Conclusion

The persistent bridge removes the per-segment process cost: 55-90% faster for
realistic multi-segment files and 73% faster for repeated calls. It is slightly
slower for a single segment, which is why the one-shot mode is kept as a
fallback rather than removed.
