//! Edge-case hardening: tricky inputs must produce a value or a diagnostic,
//! never a panic, a stack overflow, or a non-TURCH process crash.
//!
//! Runs on a large stack because the recursion case legitimately reaches the
//! 32-frame limit in a debug build.

use turch::run_source;

fn check(source: &str) -> Result<String, &'static str> {
    let mut output = Vec::new();
    match run_source(source, &mut output) {
        Ok(()) => Ok(String::from_utf8(output).unwrap().replace("\r\n", "\n")),
        Err(diagnostics) => Err(diagnostics[0].code),
    }
}

#[test]
fn edge_cases_never_panic() {
    let handle = std::thread::Builder::new()
        .stack_size(16 * 1024 * 1024)
        .spawn(|| {
            // (source, expected: Ok(output) or Err(first code))
            let cases: Vec<(&str, Result<&str, &str>)> = vec![
                (
                    "for i in 9223372036854775806..9223372036854775807 { print(i) }",
                    Ok("9223372036854775806\n"),
                ),
                ("import string\nprint(string.char_at(\"\", 0))", Err("E0336")),
                ("import string\nprint(string.repeat(\"\", 5))", Ok("\n")),
                (
                    "let a = -9223372036854775807 - 1\nprint(a / -1)",
                    Err("E0302"),
                ),
                (
                    "let a = -9223372036854775807 - 1\nprint(a % -1)",
                    Err("E0302"),
                ),
                ("let m = Map[\"a\": 1]\nprint(m[\"b\"])", Err("E0328")),
                ("let t = (1, 2)\nprint(t.9)", Err("E0229")),
                ("import path\nprint(path.file_name(\"/\"))", Err("E0336")),
                (
                    "import json\nprint(json.at(\"[]\", 0))",
                    Ok("Err(\"Index 0 is out of bounds\")\n"),
                ),
                (
                    "print(1000000000000000000000.0 as Int)",
                    Err("E0330"),
                ),
                ("let a = [1]\nprint(a[-1])", Err("E0320")),
                (
                    "fn f(n: Int) -> Int {\n    let g = fn(x: Int) -> Int { return f(x) }\n    return g(n + 1)\n}\nprint(f(0))",
                    Err("E0303"),
                ),
            ];
            for (source, expected) in cases {
                match (check(source), expected) {
                    (Ok(actual), Ok(expected)) => assert_eq!(actual, expected, "{source}"),
                    (Err(actual), Err(expected)) => assert_eq!(actual, expected, "{source}"),
                    (actual, expected) => {
                        panic!("{source}: expected {expected:?}, got {actual:?}")
                    }
                }
            }
            // Deeply nested literals are a depth diagnostic, not a crash.
            let deep = format!("let x = {}1{}", "[".repeat(40), "]".repeat(40));
            assert!(check(&deep).is_err());
        })
        .unwrap();
    handle.join().unwrap();
}
