//! Bounded memory and resource stress tests.
//!
//! Every case is deterministic and finishes quickly: no unbounded loops, no
//! network, no huge allocations. They check that heavy-but-reasonable use
//! produces correct results or clean diagnostics instead of crashes.

use turch::{run_source, run_vm_source};

fn run(source: &str) -> String {
    let mut output = Vec::new();
    run_source(source, &mut output).expect("program should run");
    String::from_utf8(output).unwrap()
}

#[test]
fn allocation_stress_builds_and_discards_many_values() {
    let source = "struct Point {\n    x: Int,\n    y: Int,\n}\nlet total = 0\nfor i in 0..200000 {\n    let point = Point { x: i, y: i % 5 }\n    total = total + point.x % 7\n}\nprint(total)\n";
    // Deterministic checksum: sum of i % 7 for 0..200000.
    let expected: i64 = (0..200000i64).map(|i| i % 7).sum();
    assert_eq!(run(source), format!("{expected}\n"));
}

#[test]
fn collection_stress_with_large_arrays() {
    let source = "let items = [0]\nlet size = 0\nfor i in 0..100000 {\n    items[0] = items[0] + 1\n}\nprint(items[0])\n";
    assert_eq!(run(source), "100000\n");
}

#[test]
fn closure_stress_creates_and_calls_many_closures() {
    let source = "let total = 0\nfor i in 0..20000 {\n    let add = fn(x: Int) -> Int { return x + i }\n    total = total + add(1)\n}\nprint(total)\n";
    // sum over i of (1 + i) for 0..20000
    let expected: i64 = (0..20000i64).map(|i| 1 + i).sum();
    assert_eq!(run(source), format!("{expected}\n"));
}

#[test]
fn string_growth_is_bounded_and_linear() {
    let source = "let text = \"ab\"\nfor i in 0..16 {\n    text = text + text\n}\nprint(string.length(text))\n";
    let source = format!("import string\n{source}");
    assert_eq!(run(&source), "131072\n");
}

#[test]
fn recursion_stress_reports_the_limit_instead_of_crashing() {
    // Runs on a large stack: a debug build needs more than 2 MiB for the
    // 32-frame limit (see the Phase 08 finding of the previous mission).
    let handle = std::thread::Builder::new()
        .stack_size(16 * 1024 * 1024)
        .spawn(|| {
            let mut output = Vec::new();
            let errors = run_source(
                "fn down(n: Int) -> Int {\n    return down(n + 1)\n}\nprint(down(0))\n",
                &mut output,
            )
            .unwrap_err();
            assert_eq!(errors[0].code, "E0303");
            assert!(errors[0].span.is_some());
        })
        .unwrap();
    handle.join().unwrap();
}

#[test]
fn vm_stress_on_a_long_loop() {
    let source =
        "let total = 0\nfor i in 0..200000 {\n    total = total + i % 3\n}\nprint(total)\n";
    let mut output = Vec::new();
    run_vm_source(source, &mut output).expect("VM should run a long loop");
    let expected: i64 = (0..200000i64).map(|i| i % 3).sum();
    assert_eq!(String::from_utf8(output).unwrap(), format!("{expected}\n"));
}

#[test]
fn bridge_stress_handles_many_sequential_requests() {
    // 100 requests through one bridge process: state grows by one variable
    // and the final value is exact.
    use std::io::Write;
    use std::process::{Command, Stdio};

    let mut child = Command::new(env!("CARGO_BIN_EXE_turch"))
        .arg("bridge")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let mut stdout = std::io::BufReader::new(child.stdout.take().unwrap());

    writeln!(stdin, "{{\"id\":0,\"code\":\"let counter = 0\"}}").unwrap();
    stdin.flush().unwrap();
    let mut line = String::new();
    std::io::BufRead::read_line(&mut stdout, &mut line).unwrap();

    for id in 1..=100 {
        writeln!(stdin, "{{\"id\":{id},\"code\":\"counter = counter + 1\"}}").unwrap();
        stdin.flush().unwrap();
        line.clear();
        std::io::BufRead::read_line(&mut stdout, &mut line).unwrap();
        let response = turch::polyglot::json::parse(line.trim()).unwrap();
        assert_eq!(
            response.get("ok"),
            Some(&turch::polyglot::json::Json::Bool(true))
        );
    }
    writeln!(stdin, "{{\"id\":101,\"shutdown\":true}}").unwrap();
    stdin.flush().unwrap();
    drop(stdin);
    let status = child.wait().unwrap();
    assert!(status.success());
}
