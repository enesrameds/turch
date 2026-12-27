//! Standard library behavior tests (lab phase 9).
//!
//! These treat the stdlib as a black-box contract: every call is checked and
//! executed through the public library API. Known defects stay in
//! `known_defects.rs` instead of being silently encoded here.

use std::path::PathBuf;

use turch::run_source;

fn run(source: &str) -> String {
    let mut output = Vec::new();
    run_source(source, &mut output).expect("program should run");
    String::from_utf8(output).unwrap()
}

fn temp_path(label: &str) -> PathBuf {
    std::env::temp_dir().join(format!(
        "turch_lab_stdlib_{label}_{}_{}.txt",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ))
}

#[test]
fn math_functions_and_boundaries() {
    assert_eq!(
        run("import math\nprint(math.sqrt(81))\nprint(math.min(-2, 3))\nprint(math.max(-2, 3))\nprint(math.sign(-9))\nprint(math.pow(2, 10))\nprint(math.floor(2.9))\nprint(math.ceil(-2.1))\nprint(math.round(2.5))\n"),
        "9\n-2\n3\n-1\n1024\n2\n-2\n3\n"
    );
    let errors = run_source("import math\nprint(math.pow(2, 63))\n", &mut Vec::new()).unwrap_err();
    assert_eq!(errors[0].code, "E0302");
}

#[test]
fn string_functions_are_unicode_aware() {
    assert_eq!(
        run("import string\nprint(string.length(\"héllo\"))\nprint(string.upper(\"ıi\"))\nprint(string.lower(\"İI\"))\nprint(string.contains(\"abcdef\", \"cd\"))\nprint(string.index_of(\"héllo\", \"llo\"))\nprint(string.starts_with(\"abc\", \"ab\"))\nprint(string.ends_with(\"abc\", \"bc\"))\nprint(string.replace(\"a-b-c\", \"-\", \"+\"))\n"),
        "5\nII\ni\u{307}i\ntrue\n2\ntrue\ntrue\na+b+c\n"
    );
    assert_eq!(
        run("import string\nprint(string.parse_int(\"42\"))\nprint(string.parse_int(\"nope\"))\n"),
        "Ok(42)\nErr(\"Cannot parse `nope` as Int\")\n"
    );
    let errors = run_source(
        "import string\nprint(string.repeat(\"ab\", -1))\n",
        &mut Vec::new(),
    )
    .unwrap_err();
    assert_eq!(errors[0].code, "E0336");
    let errors = run_source(
        "import string\nprint(string.repeat(\"ab\", 1000000000))\n",
        &mut Vec::new(),
    )
    .unwrap_err();
    assert_eq!(errors[0].code, "E0336");
}

#[test]
fn collection_functions() {
    assert_eq!(
        run("import collections\nlet values = [1, 2, 3, 4]\nprint(collections.len(values))\nprint(collections.contains(values, 3))\nprint(collections.sum(values))\nprint(collections.map_int(values, fn(x: Int) -> Int { return x * 2 }))\nprint(collections.filter_int(values, fn(x: Int) -> Bool { return x % 2 == 0 }))\nprint(collections.fold_int(values, 0, fn(acc: Int, x: Int) -> Int { return acc + x }))\nprint(collections.reverse(values)[0])\n"),
        "4\ntrue\n10\n[2, 4, 6, 8]\n[2, 4]\n10\n4\n"
    );
}

#[test]
fn json_functions() {
    assert_eq!(
        run("import json\nprint(json.is_valid(\"[1,2]\"))\nprint(json.is_valid(\"[1,]\"))\nprint(json.get(\"{\\\"a\\\": 1}\", \"a\"))\nprint(json.get(\"{\\\"a\\\": 1}\", \"b\"))\nprint(json.at(\"[10,20]\", 1))\nprint(json.parse_int(\"7\"))\nprint(json.parse_float(\"1.5\"))\nprint(json.parse_bool(\"true\"))\nprint(json.parse_string(\"\\\"hi\\\"\"))\n"),
        "true\nfalse\nOk(\"1\")\nErr(\"No key `b`\")\nOk(\"20\")\nOk(7)\nOk(1.5)\nOk(true)\nOk(\"hi\")\n"
    );
}

#[test]
fn path_functions_against_a_real_file() {
    let path = temp_path("path");
    std::fs::write(&path, "x").unwrap();
    let text = path.to_string_lossy().replace('\\', "\\\\");
    let source = format!(
        "import path\nprint(path.exists(\"{text}\"))\nprint(path.extension(\"{text}\"))\nprint(path.file_name(\"{text}\"))\nprint(path.join(\"a\", \"b\"))\n"
    );
    let output = run(&source);
    let lines: Vec<&str> = output.lines().collect();
    assert_eq!(lines[0], "true");
    assert_eq!(lines[1], "txt");
    assert!(lines[2].starts_with("turch_lab_stdlib_path_"));
    assert!(lines[3] == "a\\b" || lines[3] == "a/b");
    std::fs::remove_file(&path).ok();
}

#[test]
fn file_io_and_error_context() {
    let path = temp_path("io");
    let text = path.to_string_lossy().replace('\\', "\\\\");
    let source = format!(
        "import io\nlet written = io.write_file(\"{text}\", \"hello\")\nprint(written)\nlet read = io.read_file(\"{text}\")\nprint(read)\n"
    );
    assert_eq!(run(&source), "Ok(0)\nOk(\"hello\")\n");
    std::fs::remove_file(&path).ok();

    assert_eq!(
        run("import error\nlet context = error.context(\"outer\", \"inner\")\nprint(error.message(context))\nprint(error.cause(context))\nprint(error.render(context))\n"),
        "outer\ninner\nouter: inner\n"
    );
}

#[test]
fn testing_helpers_succeed_and_fail_visibly() {
    assert_eq!(
        run("import testing\ntesting.assert(true)\ntesting.assert_eq(1, 1)\ntesting.assert_eq_str(\"a\", \"a\")\nprint(\"ok\")\n"),
        "ok\n"
    );
    let errors =
        run_source("import testing\ntesting.assert_eq(1, 2)\n", &mut Vec::new()).unwrap_err();
    assert_eq!(errors[0].code, "E0338");
    let errors = run_source(
        "import testing\ntesting.assert_eq_str(\"a\", \"b\")\n",
        &mut Vec::new(),
    )
    .unwrap_err();
    assert_eq!(errors[0].code, "E0338");
}

#[test]
fn time_and_system_are_available() {
    assert_eq!(
        run("import time\nimport system\nlet now = time.now()\nprint(now > 0)\nprint(system.platform() != \"\")\nprint(collections_len())\nfn collections_len() -> Int { return 0 }\n"),
        "true\ntrue\n0\n"
    );
}
