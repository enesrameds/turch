//! Every runtime diagnostic must carry a source span so the CLI can point at
//! the failing code.

use turch::run_source;

fn code_and_span(source: &str) -> (&'static str, bool) {
    let mut output = Vec::new();
    let errors = run_source(source, &mut output).expect_err("program should fail at runtime");
    (errors[0].code, errors[0].span.is_some())
}

#[test]
fn runtime_diagnostics_carry_spans() {
    let cases: &[(&str, &str)] = &[
        ("let zero = 0\nprint(1 / zero)\n", "E0301"),
        ("let big = 9223372036854775807\nprint(big + 1)\n", "E0302"),
        (
            "let values = [1]\nlet index = 5\nprint(values[index])\n",
            "E0320",
        ),
        (
            "let ages = Map[\"a\": 1]\nlet key = \"b\"\nprint(ages[key])\n",
            "E0328",
        ),
        ("let text = \"x\"\nprint(text as Int)\n", "E0330"),
        ("import math\nprint(math.sqrt(-1))\n", "E0336"),
        ("import testing\ntesting.assert_eq(1, 2)\n", "E0338"),
    ];
    let mut failures = Vec::new();
    for (source, expected) in cases {
        let (code, has_span) = code_and_span(source);
        if code != *expected {
            failures.push(format!("{source:?}: expected {expected}, got {code}"));
        }
        if !has_span {
            failures.push(format!("{source:?}: {code} has no span"));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

#[test]
fn call_depth_diagnostic_carries_a_span() {
    // Runs on a large stack: the 32-frame limit is legitimate recursion.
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
            assert!(errors[0].span.is_some(), "E0303 has no span");
        })
        .unwrap();
    handle.join().unwrap();
}
