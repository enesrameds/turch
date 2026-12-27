//! JSON interoperability: serialization of TURCH values and typed parsing.
//!
//! TURCH has no dynamic JSON value type, so `json.parse_*` returns typed
//! `Result`s and `json.get`/`json.at` return the canonical JSON text of a
//! member, which can be parsed again.

use turch::run_source;

fn execute(source: &str) -> String {
    let mut output = Vec::new();
    run_source(source, &mut output).unwrap();
    String::from_utf8(output).unwrap().replace("\r\n", "\n")
}

#[test]
fn stringify_serializes_turch_values() {
    let output = execute(
        r#"
        import json
        print(json.stringify(42))
        print(json.stringify("a\"b"))
        print(json.stringify(true))
        print(json.stringify([1, 2, 3]))
        let scores = Map["a": 1, "b": 2]
        print(json.stringify(scores))
        "#,
    );
    assert_eq!(output, "42\n\"a\\\"b\"\ntrue\n[1,2,3]\n{\"a\":1,\"b\":2}\n");
}

#[test]
fn stringify_of_a_structure_is_an_object() {
    let output = execute(
        "import json\nstruct P {\n    x: Int,\n    y: Int,\n}\nlet p = P { x: 1, y: 2 }\nprint(json.stringify(p))\n",
    );
    assert_eq!(output.trim(), "{\"x\":1,\"y\":2}");
}

#[test]
fn typed_round_trips_through_stringify() {
    let output = execute(
        r#"
        import json
        print(json.parse_int(json.stringify(42)))
        print(json.parse_float(json.stringify(2.5)))
        print(json.parse_bool(json.stringify(true)))
        print(json.parse_string(json.stringify("merhaba ✓")))
        "#,
    );
    assert_eq!(output, "Ok(42)\nOk(2.5)\nOk(true)\nOk(\"merhaba ✓\")\n");
}

#[test]
fn parse_reports_type_mismatches_and_invalid_input() {
    let output = execute(
        r#"
        import json
        print(json.parse_int("\"text\""))
        print(json.parse_int("not json"))
        print(json.parse_bool("1"))
        print(json.is_valid("{\"a\": [1, 2]}"))
        print(json.is_valid("{broken"))
        "#,
    );
    let lines: Vec<&str> = output.lines().collect();
    assert!(lines[0].starts_with("Err("));
    assert!(lines[1].starts_with("Err("));
    assert!(lines[2].starts_with("Err("));
    assert_eq!(lines[3], "true");
    assert_eq!(lines[4], "false");
}

#[test]
fn object_and_array_members_can_be_read_and_reparsed() {
    let output = execute(
        r#"
        import json
        let document = "{\"user\": {\"age\": 17}, \"tags\": [\"a\", \"b\"]}"
        match json.get(document, "user") {
            Ok(user) => print(json.get(user, "age")),
            Err(message) => print(message),
        }
        match json.get(document, "tags") {
            Ok(tags) => print(json.at(tags, 1)),
            Err(message) => print(message),
        }
        print(json.get(document, "missing"))
        match json.at("[10, 20]", 0) {
            Ok(numbers) => print(json.parse_int(numbers)),
            Err(message) => print(message),
        }
        "#,
    );
    assert_eq!(
        output,
        "Ok(\"17\")\nOk(\"\"b\"\")\nErr(\"No key `missing`\")\nOk(10)\n"
    );
}

#[test]
fn unicode_and_empty_documents_round_trip() {
    let output = execute(
        r#"
        import json
        print(json.stringify("✓ dünya"))
        print(json.parse_string(json.stringify("✓ dünya")))
        let empty: [Int] = []
        print(json.stringify(empty))
        print(json.is_valid("[]"))
        print(json.is_valid("{}"))
        "#,
    );
    assert_eq!(output, "\"✓ dünya\"\nOk(\"✓ dünya\")\n[]\ntrue\ntrue\n");
}

#[test]
fn pretty_serialization_is_indented_and_valid() {
    let output = execute(
        r#"
        import json
        let scores = Map["b": 2, "a": 1]
        let pretty = json.stringify_pretty(scores)
        print(pretty)
        print(json.is_valid(pretty))
        print(json.stringify_pretty([1, 2]))
        print(json.stringify_pretty(42))
        "#,
    );
    let normalized = output.replace("\r\n", "\n");
    let mut lines = normalized.lines();
    assert_eq!(lines.next(), Some("{"));
    assert_eq!(lines.next(), Some("  \"a\": 1,"));
    assert_eq!(lines.next(), Some("  \"b\": 2"));
    assert_eq!(lines.next(), Some("}"));
    assert_eq!(lines.next(), Some("true"));
    assert_eq!(lines.next(), Some("["));
    assert_eq!(lines.next(), Some("  1,"));
    assert_eq!(lines.next(), Some("  2"));
    assert_eq!(lines.next(), Some("]"));
    assert_eq!(lines.next(), Some("42"));
}

#[test]
fn object_keys_and_array_lengths() {
    let output = execute(
        r#"
        import json
        match json.keys("{\"b\": 1, \"a\": [true]}") {
            Ok(keys) => print(keys),
            Err(message) => print(message),
        }
        print(json.keys("[1]"))
        match json.array_length("[10, 20, 30]") {
            Ok(length) => print(length),
            Err(message) => print(message),
        }
        print(json.array_length("{}"))
        "#,
    );
    let lines: Vec<&str> = output.lines().collect();
    assert_eq!(lines[0], "[b, a]");
    assert_eq!(lines[1], "Err(\"Not a JSON object\")");
    assert_eq!(lines[2], "3");
    assert_eq!(lines[3], "Err(\"Not a JSON array\")");
}

#[test]
fn precision_is_preserved_for_bridge_integers() {
    // i64 values survive rendering and parsing exactly.
    let output = execute(
        "import json\nlet big = 9223372036854775807\nprint(json.parse_int(json.stringify(big)))\n",
    );
    assert_eq!(output.trim(), "Ok(9223372036854775807)");
}

#[test]
fn non_finite_floats_are_rejected_not_nulled() {
    // Lab finding LAB-LIVE-012: a float too large for f64 becomes infinity.
    let huge = format!("let huge = {}0.0\n", "9".repeat(400));
    let source = format!("import json\n{huge}print(json.stringify(huge))\n");
    let mut output = Vec::new();
    let errors = turch::run_source(&source, &mut output).unwrap_err();
    assert_eq!(errors[0].code, "E0336");
    assert!(
        errors[0].message.contains("cannot be represented in JSON"),
        "{}",
        errors[0].message
    );
}
