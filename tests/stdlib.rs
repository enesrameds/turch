use std::fs;
use std::sync::atomic::{AtomicU64, Ordering};

use turch::run_source;

static NEXT_ID: AtomicU64 = AtomicU64::new(0);

fn first_code(source: &str) -> &'static str {
    turch::check_source(source)
        .err()
        .and_then(|diagnostics| diagnostics.first().map(|d| d.code))
        .unwrap_or("OK")
}

fn execute(source: &str) -> String {
    let mut output = Vec::new();
    run_source(source, &mut output).unwrap();
    String::from_utf8(output).unwrap()
}

#[test]
fn string_utilities_work() {
    let output = execute(
        r#"
        import string
        print(string.trim("  hi  "))
        print(string.starts_with("turch", "tu"))
        print(string.ends_with("turch", "ch"))
        print(string.replace("a-b-c", "-", "+"))
        let parts = string.split("a,b,c", ",")
        print(parts[1])
        print(string.parse_int("42"))
        print(string.parse_int("nope"))
        "#,
    );
    assert_eq!(
        output.replace("\r\n", "\n"),
        "hi\ntrue\ntrue\na+b+c\nb\nOk(42)\nErr(\"Cannot parse `nope` as Int\")\n"
    );
}

#[test]
fn collection_utilities_work() {
    let output = execute(
        r#"
        import collections
        let numbers = [3, 1, 2]
        print(collections.contains(numbers, 2))
        print(collections.contains(numbers, 9))
        print(collections.reverse(numbers))
        print(numbers)
        "#,
    );
    assert_eq!(
        output.replace("\r\n", "\n"),
        "true\nfalse\n[2, 1, 3]\n[3, 1, 2]\n"
    );
}

#[test]
fn networking_parsing_helpers() {
    let output = execute(
        r#"
        import net
        let parsed = net.parse_url("https://example.com:8443/api/x")
        match parsed {
            Ok(parts) => print(parts),
            Err(message) => print(message),
        }
        let defaulted = net.parse_url("http://example.com/")
        match defaulted {
            Ok(parts) => print(parts.2),
            Err(message) => print(message),
        }
        print(net.format_url("https", "example.com", 8443, "api"))
        print(net.format_url("123", "example.com", 80, "/"))
        print(net.format_url("https", "", 80, "/"))
        print(net.format_url("https", "example.com", 0, "/"))
        let bad_scheme = net.parse_url("123://host/")
        match bad_scheme {
            Ok(parts) => print(parts),
            Err(message) => print(message),
        }
        "#,
    );
    let normalized = output.replace("\r\n", "\n");
    let mut lines = normalized.lines();
    assert_eq!(lines.next(), Some("(https, example.com, 8443, /api/x)"));
    assert_eq!(lines.next(), Some("80"));
    assert_eq!(lines.next(), Some("Ok(\"https://example.com:8443/api\")"));
    assert_eq!(lines.next(), Some("Err(\"Invalid scheme `123`\")"));
    assert_eq!(lines.next(), Some("Err(\"Missing host\")"));
    assert_eq!(lines.next(), Some("Err(\"Port 0 is out of range\")"));
    assert_eq!(lines.next(), Some("Invalid scheme `123`"));
}

#[test]
fn networking_parsing_errors_are_result_values() {
    for source in [
        "import net\nlet r = net.parse_url(\"no scheme\")\n",
        "import net\nlet r = net.parse_url(\"https://:443/\")\n",
        "import net\nlet r = net.parse_url(\"https://example.com:99999/\")\n",
        "import net\nlet r = net.parse_url(\"https://example.com:abc/\")\n",
    ] {
        let mut output = Vec::new();
        run_source(source, &mut output).expect("parsing errors are values, not diagnostics");
    }
    let rendered = execute("import net\nlet r = net.parse_url(\"no scheme\")\nprint(r)\n");
    assert!(rendered.contains("Err("), "{rendered}");
}

#[test]
fn system_args_are_the_program_arguments() {
    turch::interpreter::set_program_args(vec!["one".to_owned(), "two".to_owned()]);
    let output = execute("import system\nprint(system.args())");
    turch::interpreter::set_program_args(Vec::new());
    assert_eq!(output.trim(), "[one, two]");
}

#[test]
fn lcm_reports_overflow_at_the_i64_boundary() {
    // Lab finding LAB50-005: 2^63 does not fit in Int.
    for source in [
        "import math\nprint(math.lcm(-9223372036854775807 - 1, 1))\n",
        "import math\nprint(math.lcm(-9223372036854775807 - 1, -9223372036854775807 - 1))\n",
    ] {
        let mut output = Vec::new();
        let errors = run_source(source, &mut output).unwrap_err();
        assert_eq!(errors[0].code, "E0302", "{source}");
    }
    let output = execute("import math\nprint(math.lcm(-4, 6))\nprint(math.lcm(0, 5))\n");
    assert_eq!(output.replace("\r\n", "\n"), "12\n0\n");
}

#[test]
fn special_cased_stdlib_arities_are_enforced() {
    // `collections.len/contains/reverse` and `json.stringify` bypass the
    // signature table in the checker; their arity must match the runtime.
    for source in [
        "import collections\nprint(collections.len())",
        "import collections\nprint(collections.len(1, 2))",
        "import collections\nprint(collections.contains([1]))",
        "import collections\nprint(collections.contains([1], 1, 2))",
        "import collections\nprint(collections.reverse())",
        "import collections\nprint(collections.reverse([1], [2]))",
        "import json\nprint(json.stringify())",
        "import json\nprint(json.stringify(1, 2))",
        "import json\nprint(json.stringify_pretty())",
    ] {
        assert_eq!(first_code(source), "E0204", "{source}");
    }

    // Wrong collection kinds are rejected by the checker, not at runtime.
    assert_eq!(
        first_code("import collections\nprint(collections.reverse(Map[\"a\": 1]))"),
        "E0202"
    );
    assert_eq!(
        first_code("import collections\nprint(collections.len(1))"),
        "E0202"
    );
}

#[test]
fn time_helpers() {
    let output = execute(
        r#"
        import time
        let start = time.now()
        time.sleep(10)
        print(time.elapsed_millis(start) >= 10)
        print(time.format_duration(250))
        print(time.format_duration(1500))
        print(time.format_duration(61000))
        "#,
    );
    assert_eq!(
        output.replace("\r\n", "\n"),
        "true\n250ms\n1s 500ms\n1m 1s\n"
    );
}

#[test]
fn time_helpers_reject_negative_values() {
    let mut output = Vec::new();
    let errors = run_source("import time\ntime.sleep(-1)\n", &mut output).unwrap_err();
    assert_eq!(errors[0].code, "E0336");

    let mut output = Vec::new();
    let errors = run_source(
        "import time\nprint(time.format_duration(-5))\n",
        &mut output,
    )
    .unwrap_err();
    assert_eq!(errors[0].code, "E0336");
}

#[test]
fn math_numeric_coverage() {
    let output = execute(
        r#"
        import math
        print(math.gcd(12, 18))
        print(math.gcd(-12, 18))
        print(math.gcd(0, 5))
        print(math.lcm(4, 6))
        print(math.lcm(0, 5))
        print(math.sqrt_float(2.25))
        "#,
    );
    assert_eq!(output.replace("\r\n", "\n"), "6\n6\n5\n12\n0\n1.5\n");
}

#[test]
fn math_numeric_errors_are_diagnostics() {
    let mut output = Vec::new();
    let errors =
        run_source("import math\nprint(math.sqrt_float(-1.0))\n", &mut output).unwrap_err();
    assert_eq!(errors[0].code, "E0336");

    let mut output = Vec::new();
    let errors = run_source(
        "import math\nprint(math.lcm(9223372036854775807, 2))\n",
        &mut output,
    )
    .unwrap_err();
    assert_eq!(errors[0].code, "E0302");
}

#[test]
fn collection_ergonomics() {
    let output = execute(
        r#"
        import collections
        let numbers = [3, 1, 2]
        print(collections.sort_int(numbers))
        print(numbers)
        print(collections.index_of_int(numbers, 1))
        print(collections.index_of_int(numbers, 9))
        print(collections.join(["a", "b", "c"], "-"))
        "#,
    );
    assert_eq!(
        output.replace("\r\n", "\n"),
        "[1, 2, 3]\n[3, 1, 2]\n1\n-1\na-b-c\n"
    );
}

#[test]
fn collection_ergonomics_types_are_checked() {
    assert_eq!(
        first_code("import collections\nprint(collections.sort_int([\"a\"]))\n"),
        "E0202"
    );
    assert_eq!(
        first_code("import collections\nprint(collections.join([1], \",\"))\n"),
        "E0202"
    );
}

#[test]
fn string_unicode_helpers() {
    let output = execute(
        r#"
        import string
        let text = "dünya ✓ 😀"
        print(string.length(text))
        print(string.char_at(text, 6))
        print(string.reverse("ab✓"))
        print(string.index_of(text, "✓"))
        let characters = string.chars(text)
        print(characters[0])
        "#,
    );
    assert_eq!(output.replace("\r\n", "\n"), "9\n✓\n✓ba\n6\nd\n");
}

#[test]
fn string_char_at_out_of_bounds_is_a_diagnostic() {
    let mut output = Vec::new();
    let errors = run_source(
        "import string\nprint(string.char_at(\"ab\", 5))\n",
        &mut output,
    )
    .unwrap_err();
    assert_eq!(errors[0].code, "E0336");
}

#[test]
fn path_edge_cases() {
    let output = execute(
        r#"
        import path
        print(path.extension("archive.tar.gz"))
        print(path.file_name("a/b/"))
        print(path.exists("."))
        print(path.exists("no/such/thing"))
        "#,
    );
    assert_eq!(output.replace("\r\n", "\n"), "gz\nb\ntrue\nfalse\n");
}

#[test]
fn path_join_with_an_absolute_second_part() {
    let output = execute("import path\nprint(path.join(\"a\", \"C:/b\"))\n");
    let expected = if cfg!(windows) { "C:/b\n" } else { "a/C:/b\n" };
    assert_eq!(output.replace("\r\n", "\n"), expected);
}

#[test]
fn path_file_name_of_an_empty_path_is_a_diagnostic() {
    let mut output = Vec::new();
    let errors = run_source("import path\nprint(path.file_name(\"\"))\n", &mut output).unwrap_err();
    assert_eq!(errors[0].code, "E0336");
}

#[test]
fn functional_utilities_work() {
    let output = execute(
        r#"
        import collections
        let numbers = [1, 2, 3, 4, 5]
        print(collections.map_int(numbers, fn(x: Int) -> Int { return x * 2 }))
        print(collections.filter_int(numbers, fn(x: Int) -> Bool { return x % 2 == 0 }))
        print(collections.fold_int(numbers, 0, fn(acc: Int, x: Int) -> Int { return acc + x }))
        print(collections.fold_int(numbers, 1, fn(acc: Int, x: Int) -> Int { return acc * x }))
        print(collections.sum(numbers))
        fn square(x: Int) -> Int { return x * x }
        print(collections.map_int([2, 3], square))
        "#,
    );
    assert_eq!(
        output.replace("\r\n", "\n"),
        "[2, 4, 6, 8, 10]\n[2, 4]\n15\n120\n15\n[4, 9]\n"
    );
}

#[test]
fn functional_utility_types_are_checked() {
    assert_eq!(
        first_code("import collections\nlet xs = [1]\nprint(collections.map_int(xs, fn(x: Int) -> String { return \"s\" }))\n"),
        "E0202"
    );
    assert_eq!(
        first_code("import collections\nprint(collections.sum([\"a\"]))\n"),
        "E0202"
    );
}

#[test]
fn collections_contains_works_on_maps() {
    let output = execute(
        r#"
        import collections
        let ages = Map["ada": 30, "can": 20]
        print(collections.contains(ages, "ada"))
        print(collections.contains(ages, "zoe"))
        "#,
    );
    assert_eq!(output.replace("\r\n", "\n"), "true\nfalse\n");
}

#[test]
fn path_utilities_work() {
    let output = execute(
        r#"
        import path
        print(path.file_name("a/b.txt"))
        print(path.parent("a/b.txt"))
        print(path.extension("a/b.txt"))
        print(path.extension("a/noext"))
        print(path.exists("Cargo.toml"))
        print(path.exists("definitely/not/here"))
        "#,
    );
    assert_eq!(
        output.replace("\r\n", "\n"),
        "b.txt\na\ntxt\n\ntrue\nfalse\n"
    );
}

#[test]
fn path_join_uses_the_host_separator() {
    let joined = execute("import path\nprint(path.join(\"a\", \"b.txt\"))\n");
    let expected = if cfg!(windows) {
        "a\\b.txt\n"
    } else {
        "a/b.txt\n"
    };
    assert_eq!(joined.replace("\r\n", "\n"), expected);
}

#[test]
fn math_helpers_and_boundaries() {
    let output = execute(
        r#"
        import math
        print(math.clamp(15, 0, 10))
        print(math.clamp(-5, 0, 10))
        print(math.clamp(5, 0, 10))
        print(math.sign(-3))
        print(math.sign(0))
        print(math.sign(4))
        print(math.floor(2.9))
        print(math.ceil(2.1))
        print(math.round(2.5))
        print(math.round(-2.5))
        print(math.sqrt(0))
        "#,
    );
    assert_eq!(
        output.replace("\r\n", "\n"),
        "10\n0\n5\n-1\n0\n1\n2\n3\n3\n-3\n0\n"
    );
}

#[test]
fn math_boundary_errors_are_diagnostics() {
    let mut output = Vec::new();
    let errors = run_source("import math\nprint(math.sqrt(-1))\n", &mut output).unwrap_err();
    assert_eq!(errors[0].code, "E0336");

    let mut output = Vec::new();
    let errors = run_source("import math\nprint(math.clamp(1, 10, 0))\n", &mut output).unwrap_err();
    assert_eq!(errors[0].code, "E0336");

    let mut output = Vec::new();
    let errors = run_source(
        "import math\nlet huge = 1000000000000000000000.0\nprint(math.floor(huge))\n",
        &mut output,
    )
    .unwrap_err();
    assert_eq!(errors[0].code, "E0302");
}

#[test]
fn string_helpers_and_boundaries() {
    let output = execute(
        r#"
        import string
        print(string.index_of("hello", "ll"))
        print(string.index_of("hello", "z"))
        print(string.index_of("héllo", "llo"))
        print(string.repeat("ab", 3))
        print(string.repeat("x", 0))
        print(string.parse_int("+5"))
        print(string.parse_int("9223372036854775808"))
        print(string.parse_int(" 5"))
        "#,
    );
    let lines: Vec<&str> = output.replace("\r\n", "\n").lines().map(|_| "").collect();
    let _ = lines;
    let normalized = output.replace("\r\n", "\n");
    let mut lines = normalized.lines();
    assert_eq!(lines.next(), Some("2"));
    assert_eq!(lines.next(), Some("-1"));
    assert_eq!(lines.next(), Some("2"));
    assert_eq!(lines.next(), Some("ababab"));
    assert_eq!(lines.next(), Some(""));
    assert_eq!(lines.next(), Some("Ok(5)"));
    assert_eq!(
        lines.next(),
        Some("Err(\"Cannot parse `9223372036854775808` as Int\")")
    );
    assert_eq!(lines.next(), Some("Err(\"Cannot parse ` 5` as Int\")"));
}

#[test]
fn string_repeat_rejects_negative_and_oversized_counts() {
    let mut output = Vec::new();
    let errors = run_source(
        "import string\nprint(string.repeat(\"a\", -1))\n",
        &mut output,
    )
    .unwrap_err();
    assert_eq!(errors[0].code, "E0336");

    let mut output = Vec::new();
    let errors = run_source(
        "import string\nprint(string.repeat(\"abcdefghij\", 10000000))\n",
        &mut output,
    )
    .unwrap_err();
    assert_eq!(errors[0].code, "E0336");
}

#[test]
fn collection_and_path_boundaries() {
    let output = execute(
        r#"
        import collections
        import path
        let empty: [Int] = []
        print(collections.len(empty))
        print(path.extension("noext"))
        print(path.parent("a/b.txt"))
        "#,
    );
    assert_eq!(output.replace("\r\n", "\n"), "0\n\na\n");
}

#[test]
fn math_string_collections_and_system_modules_work() {
    let output = execute(
        r#"
        import math
        import string
        import collections
        import system
        import time

        print(math.abs(-7))
        print(math.sqrt(17))
        print(math.min(4, 2))
        print(math.max(4, 2))
        print(math.pow(2, 5))
        print(string.length("héllo"))
        print(string.upper("abc"))
        print(string.lower("ABC"))
        print(string.contains("hello", "ell"))
        print(collections.len([1, 2, 3]))
        print(collections.len(("a", "b")))
        print(collections.len(Map["a": 1]))
        print(system.platform() != "")
        print(system.args())
        print(time.now() > 0)
        "#,
    );
    assert_eq!(
        output,
        "7\n4\n2\n4\n32\n5\nABC\nabc\ntrue\n3\n2\n1\ntrue\n[]\ntrue\n"
    );
}

#[test]
fn json_at_rejects_negative_and_out_of_bounds_indices() {
    // Regression for IR-002: a negative index was clamped to 0 and silently
    // returned the first element instead of an out-of-bounds error.
    let output = execute(
        r#"
        import json
        let data = "[10,20,30]"
        print(json.at(data, 0))
        print(json.at(data, 2))
        print(json.at(data, -1))
        print(json.at(data, 3))
        print(json.at(data, -100))
        print(json.at("{\"a\":1}", 0))
        "#,
    );
    assert_eq!(
        output.replace("\r\n", "\n"),
        "Ok(\"10\")\nOk(\"30\")\nErr(\"Index -1 is out of bounds\")\nErr(\"Index 3 is out of bounds\")\nErr(\"Index -100 is out of bounds\")\nErr(\"Not a JSON array\")\n"
    );
}

#[test]
fn io_module_produces_result_values() {
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!("turch_stdio_{}_{}.txt", std::process::id(), id));

    let source = format!(
        r#"
        import io
        let written = io.write_file("{}", "hello file")
        print(written)
        let read = io.read_file("{}")
        print(read)
        "#,
        path.display().to_string().replace('\\', "/"),
        path.display().to_string().replace('\\', "/"),
    );
    let output = execute(&source);
    assert_eq!(output, "Ok(0)\nOk(\"hello file\")\n");
    fs::remove_file(path).unwrap();
}
