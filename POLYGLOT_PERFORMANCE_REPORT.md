# TURCH Polyglot Performance Report

Date: 2026-12-12
Machine: Windows 11, Intel i5-13400F, 32 GB RAM
Build: release profile (LTO, one codegen unit, stripped)
Runtimes: Node v22.23.5, Python 3.12.10, rustc 1.100.0

All numbers are end-to-end process runs measured with
`System.Diagnostics.Stopwatch`; each row is the median of 5 runs (or 7 where
noted). Process startup is included. Nothing is extrapolated.

## 1. Headline numbers

| Case | Median |
| --- | ---: |
| `turch version` (startup floor) | 24.3 ms |
| Node baseline (equivalent plain JS) | 210.9 ms |
| `polyglot run values.js` (2 TURCH blocks) | 303.8 ms |
| Python baseline (equivalent plain Python) | ~40 ms |
| `polyglot run shared.py` (1 TURCH block) | ~119 ms |
| `polyglot build values.js` (no execution) | 24.6 ms |
| TURCH interpreter `loop_1m` | 245.6 ms |
| TURCH VM `loop_1m` | 462.7 ms |

Root causes, in order:

1. **Process startup dominates.** Every TURCH segment spawns a fresh
   `turch bridge` process. `turch version` alone costs 24.3 ms, so each
   segment costs roughly 25 ms before doing any work. A 2-block file pays it
   twice; a 10-block file pays it ten times.
2. **Host runtime startup.** Node takes ~200 ms to start on this machine;
   Python ~40 ms.
3. **JSON serialization.** Large values are copied twice per crossing
   (host JSON -> bridge parse -> TURCH, and back).

## 2. Detailed measurements

### 2.1 JavaScript adapter

`values.js` has two TURCH blocks, one of which reads six host values.

| Run | Node baseline | `polyglot run` |
| ---: | ---: | ---: |
| samples (ms) | 206.4, 210.0, 210.9, 225.8, 244.0 | 297.7, 302.0, 303.8, 304.1, 317.5 |
| median | **210.9** | **303.8** |

Overhead over the equivalent plain program: about 93 ms, of which about
50 ms is two bridge spawns and the rest is generation and module loading.

### 2.2 Python adapter

`shared.py` has one TURCH block.

| Run | Python baseline | `polyglot run` |
| ---: | ---: | ---: |
| samples (ms) | 46.2, 39.3, 39.8, 40.5, 40.1 | 119.3, 118.0, 123.6, 119.8, 116.9 |
| median | **~40** | **~119** |

Overhead: about 79 ms for one block (Python startup, one bridge spawn, and
subprocess overhead).

### 2.2 Large values

`large.js` passes a 100,000-element array and a 1,000,000-character string into
TURCH, runs a 1,000-iteration TURCH loop, and reads the string back.

| Metric | Value |
| --- | ---: |
| Total wall clock | 0.34 s |
| Time inside the program (`Date.now()` around the block) | 73 ms |
| Bridge response cap | 64 MB |

Serialization is linear in value size and was not a bottleneck at these sizes.
A value near the 64 MB cap would be dominated by JSON encode/decode.

### 2.3 Frontend / build

| Case | Median |
| --- | ---: |
| `polyglot build` (scan, classify, generate, write) | 24.6 ms |
| `turch check` 10,000 flat statements (baseline) | 33.5 ms |

Generation is negligible compared with process startup; it is a few
milliseconds for the example files.

## 3. Memory

| Process | Peak working set (sampled) |
| --- | ---: |
| `turch polyglot run` (CLI process) | ~11.4 MiB |
| Node host | ~31.6 MiB |

The TURCH CLI process is short-lived; the bridge process per segment adds its
own startup cost but exits immediately. The sample does not include child
processes.

## 4. What was not measured

- Linux and macOS startup costs (this machine is Windows only).
- A persistent-bridge design (not implemented).
- Throughput under concurrent runs (each run is a single process tree).
- Memory of the bridge process separately (it is short-lived and small).

## 5. Interpretation

The adapter is correct and usable for small files, but it is not fast: the
per-segment process spawn is the dominant cost, and it scales linearly with
the number of TURCH blocks. This is a known, measured architectural cost of
the current design, not a hidden one.

The cheapest future optimization, in order:

1. Keep one bridge process alive for the whole host program (removes ~25 ms
   per segment).
2. Batch consecutive TURCH segments into one request.
3. Avoid re-sending the full TURCH state on every request.

No optimization was applied in this audit because none of these is a small
change, and the current numbers are within the documented expectations for an
experimental subsystem.
