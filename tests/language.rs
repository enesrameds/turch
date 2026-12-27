use turch::diagnostics::{render_all, Diagnostic};
use turch::{check_source, run_source};

fn execute(source: &str) -> Result<String, Vec<Diagnostic>> {
    let mut output = Vec::new();
    run_source(source, &mut output)?;
    Ok(String::from_utf8(output).expect("interpreter output must be UTF-8"))
}

fn errors(source: &str) -> Vec<Diagnostic> {
    execute(source).expect_err("source should fail")
}

#[test]
fn evaluates_literals_and_print() {
    let output = execute(
        r#"
        print(42)
        print(-7)
        print(2.5)
        print("text")
        print(true)
        print(false)
        "#,
    )
    .unwrap();
    assert_eq!(output, "42\n-7\n2.5\ntext\ntrue\nfalse\n");
}

#[test]
fn evaluates_integer_and_float_arithmetic() {
    let output = execute(
        r#"
        print(2 + 3 * 4)
        print((2 + 3) * 4)
        print(20 / 6)
        print(20 % 6)
        print(2.5 * 4.0)
        print(7.5 - 2.5)
        "#,
    )
    .unwrap();
    assert_eq!(output, "14\n20\n3\n2\n10.0\n5.0\n");
}

#[test]
fn supports_strings_and_string_concatenation() {
    let output = execute(
        r#"
        let greeting = "Hello" + ", " + "TURCH"
        print(greeting)
        print(greeting == "Hello, TURCH")
        print("alpha" < "beta")
        "#,
    )
    .unwrap();
    assert_eq!(output, "Hello, TURCH\ntrue\ntrue\n");
}

#[test]
fn short_circuits_boolean_operators() {
    let output = execute(
        r#"
        if false && (1 / 0 == 0) {
            print("unreachable")
        }
        if true || (1 / 0 == 0) {
            print("short-circuited")
        }
        print(!false)
        "#,
    )
    .unwrap();
    assert_eq!(output, "short-circuited\ntrue\n");
}

#[test]
fn reassigns_variables_and_obeys_block_scope() {
    let output = execute(
        r#"
        let value = 1
        value = 2
        if true {
            let value = 3
            print(value)
        }
        print(value)
        "#,
    )
    .unwrap();
    assert_eq!(output, "3\n2\n");
}

#[test]
fn calls_functions_and_supports_recursion() {
    let output = execute(
        r#"
        fn factorial(n: Int) -> Int {
            if n <= 1 {
                return 1
            }
            return n * factorial(n - 1)
        }
        fn label(name: String) -> String {
            return "Hello, " + name
        }
        print(factorial(6))
        print(label("TURCH"))
        "#,
    )
    .unwrap();
    assert_eq!(output, "720\nHello, TURCH\n");
}

#[test]
fn runs_conditions_and_else_if() {
    let output = execute(
        r#"
        let age = 17
        if age >= 18 {
            print("adult")
        } else if age >= 13 {
            print("teen")
        } else {
            print("child")
        }
        "#,
    )
    .unwrap();
    assert_eq!(output, "teen\n");
}

#[test]
fn iterates_integer_ranges_with_break_and_continue() {
    let output = execute(
        r#"
        let total = 0
        for n in 1..6 {
            if n == 2 {
                continue
            }
            if n == 5 {
                break
            }
            total = total + n
        }
        print(total)

        let count = 0
        while count < 3 {
            print(count)
            count = count + 1
        }
        "#,
    )
    .unwrap();
    assert_eq!(output, "8\n0\n1\n2\n");
}

#[test]
fn reports_division_by_zero_after_preserving_output() {
    let mut output = Vec::new();
    let result = run_source("print(\"before\")\nprint(10 / 0)\n", &mut output);
    let diagnostics = result.unwrap_err();
    assert_eq!(diagnostics[0].code, "E0301");
    assert_eq!(String::from_utf8(output).unwrap(), "before\n");
}

#[test]
fn reports_integer_overflow() {
    let diagnostics = errors("print(9223372036854775807 + 1)");
    assert_eq!(diagnostics[0].code, "E0302");
}

#[test]
fn rejects_static_type_errors() {
    let diagnostics = errors(r#"let count: Int = "three""#);
    assert_eq!(diagnostics[0].code, "E0202");
    assert_eq!(diagnostics[0].span.unwrap().start, 17);
}

#[test]
fn rejects_mixed_numeric_types() {
    let diagnostics = errors("print(1 + 2.0)");
    assert_eq!(diagnostics[0].code, "E0214");
}

#[test]
fn rejects_undefined_names() {
    let diagnostics = errors("print(missing)\nmissing_function(1)");
    assert_eq!(diagnostics[0].code, "E0201");
    assert!(diagnostics.iter().any(|error| error.code == "E0203"));
}

#[test]
fn rejects_wrong_argument_types_and_counts() {
    let diagnostics = errors(
        r#"
        fn add(a: Int, b: Int) -> Int { return a + b }
        print(add(1))
        print(add("one", "two"))
        "#,
    );
    assert!(diagnostics.iter().any(|error| error.code == "E0204"));
    assert!(diagnostics.iter().any(|error| error.code == "E0202"));
}

#[test]
fn rejects_missing_return_paths() {
    let diagnostics = errors("fn bad(n: Int) -> Int { if n > 0 { return n } }");
    assert_eq!(diagnostics[0].code, "E0213");
}

#[test]
fn rejects_functions_that_read_globals() {
    let diagnostics = errors("let x = 1\nfn show() -> Void { print(x) }");
    assert_eq!(diagnostics[0].code, "E0201");
}

#[test]
fn rejects_invalid_syntax_with_a_real_location() {
    let diagnostics = errors("fn broken() -> Void {\n    print(1)\n");
    assert_eq!(diagnostics[0].code, "E0102");
    assert!(diagnostics[0].message.contains("expected `}`"));
    let rendered = render_all(
        &diagnostics,
        "broken.turch",
        "fn broken() -> Void {\n    print(1)\n",
    );
    assert!(rendered.contains("broken.turch:3:1"));
}

#[test]
fn rejects_invalid_character_and_semicolons() {
    let lexical = errors("let x = 1 @");
    assert_eq!(lexical[0].code, "E0001");

    let semicolon = errors("let x = 1;");
    assert_eq!(semicolon[0].code, "E0105");
}

#[test]
fn supports_comments_and_escapes() {
    let output = execute(
        r#"
        // Line comment
        /* block /* nested */ comment */
        print("line\nbreak")
        print("tab\there")
        print("quote: \"")
        "#,
    )
    .unwrap();
    assert_eq!(output, "line\nbreak\ntab\there\nquote: \"\n");
}

#[test]
fn runs_structures_and_collections() {
    let output = execute(
        r#"
        struct Point { x: Int, y: Int }
        let origin = Point { x: 0, y: 0 }
        let point = Point { x: 3, y: 4 }
        print(point.x)
        print(point.y)
        let numbers = [10, 20, 30]
        print(numbers[1])
        let pair = ("Enes", 17)
        print(pair.0)
        print(pair.1)
        let scores = Map["Enes": 17, "Ada": 20]
        print(scores["Ada"])
        "#,
    )
    .unwrap();
    assert_eq!(output, "3\n4\n20\nEnes\n17\n20\n");
}

#[test]
fn supports_annotated_empty_collections() {
    let output = execute(
        r#"
        let values: [Int] = []
        print(values)
        values = [1, 2]
        print(values)
        let table: Map[String, Int] = Map[]
        table["a"] = 1
        print(table["a"])
        let empty: () = ()
        print(empty)
        "#,
    )
    .unwrap();
    assert_eq!(output, "[]\n[1, 2]\n1\n()\n");
}

#[test]
fn supports_closures_and_first_class_functions() {
    let output = execute(
        r#"
        fn multiplier(x: Int) -> fn(Int) -> Int {
            return fn(y: Int) -> Int {
                return x * y
            }
        }

        fn apply(f: fn(Int) -> Int, value: Int) -> Int {
            return f(value)
        }

        let double = multiplier(2)
        print(double(5))
        print(apply(double, 6))

        let add = fn(a: Int, b: Int) -> Int {
            return a + b
        }
        print(add(3, 4))
        "#,
    )
    .unwrap();
    assert_eq!(output, "10\n12\n7\n");

    let invalid = errors("let f = 1\nprint(f(2))");
    assert!(invalid
        .iter()
        .any(|error: &turch::diagnostics::Diagnostic| {
            matches!(error.code, "E0201" | "E0202" | "E0203" | "E0238")
        }));
}

#[test]
fn supports_recoverable_result_errors() {
    let output = execute(
        r#"
        fn divide(a: Int, b: Int) -> Result[Int, String] {
            if b == 0 {
                return Err("Division by zero")
            }
            return Ok(a / b)
        }

        fn compute(a: Int, b: Int) -> Result[Int, String] {
            let value = divide(a, b)?
            return Ok(value + 1)
        }

        print(divide(10, 2))
        print(divide(10, 0))
        print(compute(9, 3))
        print(compute(9, 0))
        "#,
    )
    .unwrap();
    assert_eq!(
        output,
        "Ok(5)\nErr(\"Division by zero\")\nOk(4)\nErr(\"Division by zero\")\n"
    );

    let bad = errors(
        r#"
        fn bad() -> Int {
            let x = Ok(1)?
            return x
        }
        "#,
    );
    assert_eq!(bad[0].code, "E0237");
}

#[test]
fn supports_enums_and_pattern_matching() {
    let output = execute(
        r#"
        enum Status { Success, Failure, Pending }
        let status = Status.Success
        match status {
            Success => print("Completed"),
            Failure => print("Failed"),
            _ => print("Waiting"),
        }
        "#,
    )
    .unwrap();
    assert_eq!(output, "Completed\n");

    let missing = errors(
        r#"
        enum Status { Success, Failure }
        let status = Status.Success
        match status {
            Success => print("ok"),
        }
        "#,
    );
    assert_eq!(missing[0].code, "E0231");

    let unreachable = errors(
        r#"
        enum Status { Success, Failure }
        let status = Status.Success
        match status {
            _ => print("any"),
            Success => print("ok"),
        }
        "#,
    );
    assert_eq!(unreachable[0].code, "E0232");
}

#[test]
fn supports_explicit_scalar_conversions() {
    let output = execute(
        r#"
        print(17 as Float)
        print(2.9 as Int)
        print(1 as Bool)
        print(0 as Bool)
        print("42" as Int)
        print(2.5 as String)
        print(true as String)
        print("true" as Bool)
        "#,
    )
    .unwrap();
    assert_eq!(output, "17.0\n2\ntrue\nfalse\n42\n2.5\ntrue\ntrue\n");

    let invalid = errors("print(\"oops\" as Int)");
    assert_eq!(invalid[0].code, "E0330");
}

#[test]
fn checks_structures_and_collections() {
    let unknown = errors("struct User { name: String }\nlet u = User { name: \"A\", role: \"B\" }");
    assert_eq!(unknown[0].code, "E0224");

    let missing = errors("struct User { name: String, age: Int }\nlet u = User { name: \"A\" }");
    assert_eq!(missing[0].code, "E0225");

    let duplicate = errors("struct User { name: String, name: String }");
    assert_eq!(duplicate[0].code, "E0221");

    let bounds = execute("let values = [1, 2]\nprint(values[5])")
        .unwrap_err()
        .iter()
        .any(|error| error.code == "E0320");
    assert!(bounds);

    let index_type = errors("let values = [1, 2]\nprint(values[\"a\"])");
    assert_eq!(index_type[0].code, "E0202");

    let bad_key = errors("let values = Map[[1]: 2]");
    assert_eq!(bad_key[0].code, "E0223");
}

#[test]
fn runs_nested_structures_and_mutation() {
    let output = execute(
        r#"
        struct Address { city: String }
        struct User { name: String, address: Address }
        let user = User { name: "Enes", address: Address { city: "Istanbul" } }
        print(user.address.city)
        user.address = Address { city: "Ankara" }
        print(user.address.city)
        let numbers = [1, 2, 3]
        numbers[1] = 20
        print(numbers)
        let scores = Map["a": 1]
        scores["b"] = 2
        print(scores["b"])
        "#,
    )
    .unwrap();
    assert_eq!(output, "Istanbul\nAnkara\n[1, 20, 3]\n2\n");
}

#[test]
fn renders_the_documented_diagnostic_format() {
    let source = "let count = 1\nprint(username)\n";
    let diagnostics = errors(source);
    let rendered = render_all(&diagnostics, "hello.turch", source);
    assert!(rendered.contains("error[E0201]: Undefined variable `username`"));
    assert!(rendered.contains("--> hello.turch:2:7"));
    assert!(rendered.contains("2 | print(username)"));
    assert!(rendered.contains("|       ^^^^^^^^"));
    assert!(rendered.contains("help: Declare the variable"));
}

#[test]
fn check_source_does_not_require_or_run_output() {
    assert!(check_source("print(\"this is not executed by check\")").is_ok());
}

#[test]
fn executable_examples_match_expected_output() {
    let examples = [
        ("hello.turch", "Hello, TURCH!\n"),
        (
            "calculator.turch",
            "add:\n24\nsubtract:\n12\nmultiply:\n108\ndivide:\n3\n",
        ),
        (
            "variables.turch",
            "Enes\n17\n1.82\ntrue\nAfter one year:\n18\nShadowed\nEnes\n",
        ),
        ("functions.turch", "Hello, TURCH\n720\n42\n"),
        ("conditions.turch", "Minor\nEntry denied\nTeenager\n"),
        (
            "loops.turch",
            "Sum from 1 to 10:\n55\n3\n2\n1\nLiftoff\n1\n3\n5\n7\n9\n",
        ),
        (
            "fizzbuzz.turch",
            "1\n2\nFizz\n4\nBuzz\nFizz\n7\n8\nFizz\nBuzz\n11\nFizz\n13\n14\nFizzBuzz\n",
        ),
        ("structures.turch", "Square\n2\n3\n10\n20\n"),
        ("collections.turch", "10\n[10, 99, 30]\nEnes\n17\n20\n21\n"),
    ];

    for (file, expected) in examples {
        let source = std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("examples")
                .join(file),
        )
        .unwrap_or_else(|error| panic!("could not read {file}: {error}"));
        let output = execute(&source).unwrap_or_else(|diagnostics| {
            panic!(
                "{file} failed:\n{}",
                diagnostics
                    .iter()
                    .map(|diagnostic| diagnostic.render(file, &source))
                    .collect::<String>()
            )
        });
        assert_eq!(output, expected, "unexpected output from {file}");
    }
}

#[test]
fn chained_tuple_indexing_is_lexed_correctly() {
    // Lab finding LAB-LIVE-035: `t.0.1` used to lex `0.1` as a float.
    let source = "let t = ((1, 2), 3)\nprint(t.0.1)\nprint(t.0.0)\nprint(t.1)\n";
    let mut output = Vec::new();
    run_source(source, &mut output).unwrap();
    assert_eq!(String::from_utf8(output).unwrap(), "2\n1\n3\n");
}
