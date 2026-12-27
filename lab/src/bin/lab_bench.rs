//! Dependency-free benchmark driver for the TURCH lab.
//!
//! Method: one warm-up run, then a fixed number of measured runs per case.
//! Reported values are the median with min/max, in milliseconds. Every
//! workload prints a checksum so the work cannot be optimized away; the output
//! is fed through `black_box`.
//!
//! Run with:
//!   cargo run --release --manifest-path lab/Cargo.toml --bin lab-bench

use std::hint::black_box;
use std::time::{Duration, Instant};

use turch::{check_source, run_source, run_vm_source};

#[derive(Clone, Copy)]
struct Stats {
    median: f64,
    min: f64,
    max: f64,
}

fn measure(runs: usize, mut work: impl FnMut()) -> Stats {
    work(); // warm-up
    let mut samples = Vec::with_capacity(runs);
    for _ in 0..runs {
        let start = Instant::now();
        work();
        samples.push(start.elapsed());
    }
    samples.sort();
    Stats {
        median: ms(samples[samples.len() / 2]),
        min: ms(samples[0]),
        max: ms(samples[samples.len() - 1]),
    }
}

fn ms(duration: Duration) -> f64 {
    duration.as_secs_f64() * 1000.0
}

fn row(workload: &str, engine: &str, stats: Stats) {
    println!(
        "| `{workload}` | {engine} | {:.2} | {:.2} | {:.2} |",
        stats.median, stats.min, stats.max
    );
}

fn run_interpreter(source: &str) -> usize {
    let mut output = Vec::new();
    run_source(source, &mut output).expect("interpreter workload should run");
    black_box(output.len())
}

fn run_vm(source: &str) -> usize {
    let mut output = Vec::new();
    run_vm_source(source, &mut output).expect("VM workload should run");
    black_box(output.len())
}

fn main() {
    let runs = 5;
    println!("## Execution (milliseconds)");
    println!("| Workload | Engine | Median | Min | Max |");
    println!("| --- | --- | ---: | ---: | ---: |");

    let arithmetic =
        "let total = 0\nfor i in 0..1000000 {\n    total = total + i % 97\n}\nprint(total)\n";
    row(
        "arith_1m",
        "interpreter",
        measure(runs, || {
            run_interpreter(arithmetic);
        }),
    );

    let calls = "fn add(a: Int, b: Int) -> Int {\n    return a + b\n}\nlet total = 0\nfor n in 0..100000 {\n    total = add(total, n % 13)\n}\nprint(total)\n";
    row(
        "calls_100k",
        "interpreter",
        measure(runs, || {
            run_interpreter(calls);
        }),
    );

    let fib = "fn fib(n: Int) -> Int {\n    if n < 2 { return n }\n    return fib(n - 1) + fib(n - 2)\n}\nprint(fib(25))\n";
    row(
        "fib_25",
        "interpreter",
        measure(runs, || {
            run_interpreter(fib);
        }),
    );

    let strings = "import string\nlet text = \"ab\"\nfor i in 0..16 {\n    text = text + text\n}\nprint(string.length(text))\n";
    row(
        "string_growth_16",
        "interpreter",
        measure(runs, || {
            run_interpreter(strings);
        }),
    );

    let collections = "let items = [0]\nfor i in 0..100000 {\n    items[0] = items[0] + i % 7\n}\nprint(items[0])\n";
    row(
        "array_update_100k",
        "interpreter",
        measure(runs, || {
            run_interpreter(collections);
        }),
    );

    let maps = "let m = Map[\"k\": 0]\nfor i in 0..50000 {\n    m[\"k\"] = m[\"k\"] + i % 5\n}\nprint(m[\"k\"])\n";
    row(
        "map_update_50k",
        "interpreter",
        measure(runs, || {
            run_interpreter(maps);
        }),
    );

    let structs = "struct Point {\n    x: Int,\n    y: Int,\n}\nlet total = 0\nfor i in 0..100000 {\n    let point = Point { x: i, y: i % 5 }\n    total = total + point.x % 7\n}\nprint(total)\n";
    row(
        "struct_alloc_100k",
        "interpreter",
        measure(runs, || {
            run_interpreter(structs);
        }),
    );

    let closures = "let total = 0\nfor i in 0..20000 {\n    let add = fn(x: Int) -> Int { return x + i }\n    total = total + add(1)\n}\nprint(total)\n";
    row(
        "closure_create_call_20k",
        "interpreter",
        measure(runs, || {
            run_interpreter(closures);
        }),
    );

    // VM workloads: only the scalar subset.
    row(
        "arith_1m",
        "vm",
        measure(runs, || {
            run_vm(arithmetic);
        }),
    );
    row(
        "calls_100k",
        "vm",
        measure(runs, || {
            run_vm(calls);
        }),
    );
    row(
        "fib_25",
        "vm",
        measure(runs, || {
            run_vm(fib);
        }),
    );

    // Micro-variants that isolate one cost at a time.
    let loop_add = "let total = 0\nfor i in 0..1000000 {\n    total = total + 1\n}\nprint(total)\n";
    row(
        "micro_loop_add_1m",
        "interpreter",
        measure(runs, || {
            run_interpreter(loop_add);
        }),
    );
    let call0 = "fn one() -> Int {\n    return 1\n}\nlet total = 0\nfor n in 0..100000 {\n    total = total + one()\n}\nprint(total)\n";
    row(
        "micro_call0_100k",
        "interpreter",
        measure(runs, || {
            run_interpreter(call0);
        }),
    );
    let array_read = "let a = [1, 2, 3]\nlet total = 0\nfor i in 0..100000 {\n    total = total + a[i % 3]\n}\nprint(total)\n";
    row(
        "micro_array_read_100k",
        "interpreter",
        measure(runs, || {
            run_interpreter(array_read);
        }),
    );
    let map_read = "let m = Map[\"k\": 1]\nlet total = 0\nfor i in 0..50000 {\n    total = total + m[\"k\"]\n}\nprint(total)\n";
    row(
        "micro_map_read_50k",
        "interpreter",
        measure(runs, || {
            run_interpreter(map_read);
        }),
    );
    let concat = "let text = \"\"\nfor i in 0..5000 {\n    text = text + \"x\"\n}\nprint(text)\n";
    row(
        "micro_string_concat_5k",
        "interpreter",
        measure(runs, || {
            run_interpreter(concat);
        }),
    );

    println!();
    println!("## Frontend scaling (milliseconds, `check_source`)");
    println!("| Statements | Median | Min | Max |");
    println!("| ---: | ---: | ---: | ---: |");
    for count in [1_000usize, 5_000, 10_000, 20_000] {
        let mut source = String::new();
        for index in 0..count {
            source.push_str(&format!("let v{index} = {index}\n"));
        }
        let stats = measure(3, || {
            check_source(black_box(&source)).expect("generated source should check");
        });
        println!(
            "| {count} | {:.2} | {:.2} | {:.2} |",
            stats.median, stats.min, stats.max
        );
    }

    println!();
    println!("## Frontend phases (milliseconds, 10,000 statements)");
    println!("| Phase | Median | Min | Max |");
    println!("| --- | ---: | ---: | ---: |");
    let mut source = String::new();
    for index in 0..10_000 {
        source.push_str(&format!("let v{index} = {index}\n"));
    }
    let lex_stats = measure(3, || {
        black_box(turch::lexer::lex(black_box(&source)).expect("lex"));
    });
    println!(
        "| lex | {:.2} | {:.2} | {:.2} |",
        lex_stats.median, lex_stats.min, lex_stats.max
    );
    let tokens = turch::lexer::lex(&source).unwrap();
    let parse_stats = measure(3, || {
        black_box(turch::parser::parse(black_box(&tokens)).expect("parse"));
    });
    println!(
        "| parse | {:.2} | {:.2} | {:.2} |",
        parse_stats.median, parse_stats.min, parse_stats.max
    );
    let check_stats = measure(3, || {
        check_source(black_box(&source)).expect("check");
    });
    println!(
        "| check (lex+parse+check) | {:.2} | {:.2} | {:.2} |",
        check_stats.median, check_stats.min, check_stats.max
    );
}
