# TURCH Lab Benchmarks

Independent measurements by the Research, Quality & Performance lab.
Nothing here is estimated: every row comes from `lab/src/bin/lab_bench.rs`.

## Environment

| Item | Value |
| --- | --- |
| OS | Windows 11 Home |
| CPU | 13th Gen Intel Core i5-13400F, 10 cores / 16 logical, 2.5 GHz base |
| Memory | 34,142,842,880 bytes (~32 GiB) |
| Rust | rustc/cargo 1.100.0 |
| Profile | lab release: `opt-level = 3`, LTO, one codegen unit |
| Date | 2026-12-15 |

## Method

- One warm-up run per case, then **5 measured runs**; median reported with
  min/max.
- Each sample is an in-process call through the public `turch` library
  (`run_source`, `run_vm_source`, `check_source`, `lexer::lex`,
  `parser::parse`). Process startup is excluded, unlike the older
  `BENCHMARK_REPORT.md`.
- Every workload prints a checksum; the output length is passed through
  `std::hint::black_box`.
- The machine was otherwise idle. Windows background activity still causes
  variance; min/max are shown rather than hidden.
- Reproduce with:
  ```sh
  cargo run --release --manifest-path lab/Cargo.toml --bin lab-bench
  ```

## Execution (milliseconds)

| Workload | Engine | Median | Min | Max |
| --- | --- | ---: | ---: | ---: |
| `arith_1m` | interpreter | 299.68 | 255.14 | 375.67 |
| `calls_100k` | interpreter | 84.92 | 74.26 | 102.36 |
| `fib_25` | interpreter | 158.94 | 150.62 | 164.90 |
| `string_growth_16` | interpreter | 0.30 | 0.26 | 0.34 |
| `array_update_100k` | interpreter | 39.26 | 30.14 | 46.29 |
| `map_update_50k` | interpreter | 24.69 | 18.83 | 30.81 |
| `struct_alloc_100k` | interpreter | 71.72 | 64.10 | 75.06 |
| `closure_create_call_20k` | interpreter | 28.25 | 26.93 | 34.33 |
| `arith_1m` | VM | 284.91 | 239.62 | 351.06 |
| `calls_100k` | VM | 76.08 | 71.26 | 92.22 |
| `fib_25` | VM | 184.47 | 180.98 | 189.73 |
| `micro_loop_add_1m` | interpreter | 202.45 | 199.79 | 210.38 |
| `micro_call0_100k` | interpreter | 37.49 | 36.50 | 40.29 |
| `micro_array_read_100k` | interpreter | 26.33 | 26.01 | 27.62 |
| `micro_map_read_50k` | interpreter | 14.32 | 13.68 | 14.81 |
| `micro_string_concat_5k` | interpreter | 2.61 | 2.55 | 2.68 |

### Interpreter vs VM

| Workload | Interpreter | VM | VM / interpreter |
| --- | ---: | ---: | ---: |
| `arith_1m` | 299.68 ms | 284.91 ms | 0.95x |
| `calls_100k` | 84.92 ms | 76.08 ms | 0.90x |
| `fib_25` | 158.94 ms | 184.47 ms | 1.16x |

The VM is marginally faster on the loop and call workloads and slower on
recursive Fibonacci in this build. The difference is small; bytecode dispatch
is not yet paying for itself. A previous run of the same binary measured VM
`fib_25` at 375 ms, so run-to-run variance on this machine is large enough that
only the direction "VM is not decisively faster" is safe.

## Frontend scaling (`check_source`)

| Statements | Median | Min | Max |
| ---: | ---: | ---: | ---: |
| 1,000 | 0.75 | 0.72 | 0.77 |
| 5,000 | 3.91 | 3.55 | 4.28 |
| 10,000 | 8.93 | 8.32 | 9.83 |
| 20,000 | 18.80 | 18.78 | 19.79 |

Scaling is linear: 20x the statements costs about 25x the time, with the small
constant factor of a single-pass lexer, recursive-descent parser and
tree-walking checker.

## Frontend phases (10,000 statements)

| Phase | Median | Min | Max |
| --- | ---: | ---: | ---: |
| lex | 1.71 | 1.65 | 2.46 |
| parse | 5.08 | 4.47 | 5.18 |
| check (lex+parse+check) | 9.92 | 9.44 | 11.38 |

Parsing is the largest frontend phase (~51% of the total), followed by
checking (~32%) and lexing (~17%).

## Five most significant measured cost centers

These are cost centers supported by the numbers above, not guesses about
internals:

1. **Checked arithmetic + remainder in hot loops.** `arith_1m` (with `% 97`)
   is 299.68 ms versus 202.45 ms for a plain `+ 1` loop: about 97 ms, or 32%,
   attributable to the extra checked remainder path.
2. **Function-call setup in the interpreter.** `calls_100k` with two
   arguments is 84.92 ms, while zero-argument calls are 37.49 ms: argument
   handling and frame setup roughly double the per-call cost. Recursion
   (`fib_25`, 158.94 ms) compounds it.
3. **Composite allocation.** 100,000 short-lived structures cost 71.72 ms,
   versus 26.33 ms for 100,000 array reads. Each structure is an
   `Rc<RefCell<...>>` allocation.
4. **VM dispatch does not beat the tree-walker.** The VM is 0.90x-1.16x the
   interpreter across the three comparable workloads: the stack machine's
   clone-heavy, string-keyed design has no decisive advantage yet.
5. **Collection mutation.** 50,000 map updates cost 24.69 ms and 100,000
   array updates 39.26 ms, both above their read-only counterparts
   (14.32 ms / 26.33 ms), consistent with borrow/check/write overhead.

## Threats to validity

- Windows-only, one machine, no CPU pinning.
- Five samples per case; enough to rank large differences, not to claim tight
  confidence intervals.
- In-process measurement excludes startup but includes allocator behavior
  shared with the rest of the process.
- The VM only covers the scalar subset, so no composite comparison is
  possible.
