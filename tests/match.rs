//! Pattern matching tests: payload-carrying enum variants, destructuring,
//! guards, and exhaustiveness diagnostics.

use turch::{check_source, run_source};

fn first_code(source: &str) -> &'static str {
    check_source(source)
        .err()
        .and_then(|diagnostics| diagnostics.first().map(|d| d.code))
        .unwrap_or("OK")
}

fn run(source: &str) -> String {
    let mut output = Vec::new();
    run_source(source, &mut output).expect("program should run");
    String::from_utf8(output).unwrap()
}

const SHAPE: &str = "enum Shape {\n    Circle(Int),\n    Rect(Int, Int),\n    Empty,\n}\n\n";

#[test]
fn payload_variants_are_constructed_and_destructured() {
    let source = format!(
        "{SHAPE}fn area(shape: Shape) -> Int {{\n    return match shape {{\n        Circle(r) => r * r * 3,\n        Rect(w, h) => w * h,\n        Empty => 0,\n    }}\n}}\nprint(area(Shape.Circle(2)))\nprint(area(Shape.Rect(3, 4)))\nprint(area(Shape.Empty))\n"
    );
    assert!(check_source(&source).is_ok());
    assert_eq!(run(&source), "12\n12\n0\n");
}

#[test]
fn guards_select_between_arms() {
    let source = format!(
        "{SHAPE}fn describe(shape: Shape) -> String {{\n    return match shape {{\n        Rect(w, h) if w > h => \"wide\",\n        Rect(w, h) => \"narrow\",\n        _ => \"other\",\n    }}\n}}\nprint(describe(Shape.Rect(5, 1)))\nprint(describe(Shape.Rect(1, 5)))\nprint(describe(Shape.Empty))\n"
    );
    assert_eq!(run(&source), "wide\nnarrow\nother\n");
}

#[test]
fn underscore_bindings_skip_payload_values() {
    let source = format!("{SHAPE}let shape = Shape.Rect(1, 2)\nmatch shape {{\n    Rect(_, h) => print(h),\n    _ => print(0),\n}}\n");
    assert_eq!(run(&source), "2\n");
}

#[test]
fn guarded_arm_does_not_count_as_exhaustive() {
    let source = format!("{SHAPE}let shape = Shape.Empty\nmatch shape {{\n    Circle(r) if r > 0 => print(r),\n    Circle(r) => print(r),\n    Rect(w, h) => print(w + h),\n}}\n");
    assert_eq!(first_code(&source), "E0231");
}

#[test]
fn missing_variants_are_named() {
    let source =
        format!("{SHAPE}let shape = Shape.Empty\nmatch shape {{\n    Circle(r) => print(r),\n}}\n");
    let errors = check_source(&source).unwrap_err();
    assert_eq!(errors[0].code, "E0231");
    assert!(errors[0].message.contains("Rect"), "{}", errors[0].message);
    assert!(errors[0].message.contains("Empty"), "{}", errors[0].message);
    // Regression: the covered variant must not be reported as missing
    // (`seen` keys carry a `"{variant}:"` prefix, not the bare name).
    assert!(
        !errors[0].message.contains("Circle"),
        "covered variant listed as missing: {}",
        errors[0].message
    );
}

#[test]
fn missing_bare_variant_is_named_alone() {
    // Bare payload-free variant patterns (`A => ...`) register in `seen`
    // under the same `"{variant}:"` key shape as payload patterns.
    let source = "enum E {\n    A,\n    B,\n}\nlet e = E.A\nmatch e {\n    A => print(1),\n}\n";
    let errors = check_source(&source).unwrap_err();
    assert_eq!(errors[0].code, "E0231");
    assert!(errors[0].message.contains("`B`"), "{}", errors[0].message);
    assert!(
        !errors[0].message.contains("`A`"),
        "covered bare variant listed as missing: {}",
        errors[0].message
    );
}

#[test]
fn payload_arity_is_checked_at_construction() {
    let source = format!("{SHAPE}let shape = Shape.Circle(1, 2)\n");
    assert_eq!(first_code(&source), "E0204");
}

#[test]
fn payload_types_are_checked_at_construction() {
    let source = format!("{SHAPE}let shape = Shape.Circle(\"x\")\n");
    assert_eq!(first_code(&source), "E0202");
}

#[test]
fn pattern_binding_count_is_checked() {
    let source = format!("{SHAPE}let shape = Shape.Rect(1, 2)\nmatch shape {{\n    Rect(x) => print(x),\n    _ => print(0),\n}}\n");
    assert_eq!(first_code(&source), "E0204");
}

#[test]
fn guard_must_be_bool() {
    let source = format!("{SHAPE}let shape = Shape.Empty\nmatch shape {{\n    Empty if 1 => print(1),\n    _ => print(0),\n}}\n");
    assert_eq!(first_code(&source), "E0215");
}

#[test]
fn duplicate_variant_arm_is_unreachable() {
    let source = format!("{SHAPE}let shape = Shape.Empty\nmatch shape {{\n    Empty => print(1),\n    Empty => print(2),\n    _ => print(0),\n}}\n");
    assert_eq!(first_code(&source), "E0232");
}

#[test]
fn result_values_can_be_matched() {
    let source = "fn f(r: Result[Int, String]) -> Int {\n    return match r {\n        Ok(v) => v,\n        Err(e) => 0,\n    }\n}\nfn one() -> Result[Int, String] { return Ok(1) }\nfn bad() -> Result[Int, String] { return Err(\"x\") }\nprint(f(one()))\nprint(f(bad()))\n";
    assert_eq!(run(source), "1\n0\n");
}

#[test]
fn result_match_requires_both_arms() {
    let source = "fn f(r: Result[Int, String]) -> Int {\n    return match r {\n        Ok(v) => v,\n    }\n}\n";
    assert_eq!(first_code(source), "E0231");
}

#[test]
fn result_match_payload_type_is_checked() {
    let source = "fn f(r: Result[Int, String]) -> Int {\n    return match r {\n        Ok(v) => v,\n        Err(e) => e,\n    }\n}\n";
    assert_eq!(first_code(source), "E0202");
}

#[test]
fn nested_enum_patterns_destructure() {
    let source = "enum Inner {\n    Value(Int),\n    None,\n}\nenum Outer {\n    Wrap(Inner),\n}\nfn read(outer: Outer) -> Int {\n    return match outer {\n        Wrap(Value(n)) => n,\n        Wrap(None) => 0,\n    }\n}\nprint(read(Outer.Wrap(Inner.Value(5))))\nprint(read(Outer.Wrap(Inner.None)))\n";
    assert_eq!(run(&source), "5\n0\n");
}

#[test]
fn nested_result_inside_enum_payload() {
    let source = "enum E {\n    R(Result[Int, String]),\n}\nfn read(e: E) -> Int {\n    return match e {\n        R(Ok(v)) => v,\n        R(Err(message)) => 0,\n    }\n}\nfn good() -> E { return E.R(Ok(7)) }\nfn bad() -> E { return E.R(Err(\"x\")) }\nprint(read(good()))\nprint(read(bad()))\n";
    assert_eq!(run(&source), "7\n0\n");
}

#[test]
fn bare_variant_name_is_a_variant_not_a_binding() {
    // Regression: after patterns became recursive, a bare `Green` was
    // initially treated as a binding and matched every value.
    let source = "enum C {\n    Red,\n    Green,\n}\nlet c = C.Green\nmatch c {\n    Red => print(1),\n    Green => print(2),\n}\n";
    assert_eq!(run(&source), "2\n");
}

#[test]
fn a_non_variant_name_still_binds() {
    let source = "enum C {\n    A,\n}\nlet c = C.A\nmatch c {\n    other => print(1),\n}\n";
    assert_eq!(run(&source), "1\n");
}

#[test]
fn duplicate_binding_in_pattern_is_rejected() {
    let source = "enum E {\n    Pair(Int, Int),\n}\nlet e = E.Pair(1, 2)\nmatch e {\n    Pair(x, x) => print(x),\n}\n";
    assert_eq!(first_code(&source), "E0209");
}

#[test]
fn nested_pattern_on_non_matchable_payload_is_rejected() {
    let source = "enum E {\n    A(Int),\n}\nlet e = E.A(1)\nmatch e {\n    A(Inner(x)) => print(x),\n    _ => print(0),\n}\n";
    assert_eq!(first_code(&source), "E0236");
}

#[test]
fn struct_destructuring() {
    let source = "struct Point {\n    x: Int,\n    y: Int,\n}\nfn describe(point: Point) -> String {\n    return match point {\n        Point { x, y } => x as String + \",\" + y as String,\n    }\n}\nprint(describe(Point { x: 1, y: 2 }))\n";
    assert_eq!(run(&source), "1,2\n");
}

#[test]
fn nested_struct_destructuring() {
    let source = "struct Inner {\n    value: Int,\n}\nstruct Outer {\n    inner: Inner,\n}\nmatch Outer { inner: Inner { value: 7 } } {\n    Outer { inner: Inner { value } } => print(value),\n}\n";
    assert_eq!(run(&source), "7\n");
}

#[test]
fn tuple_destructuring() {
    let source =
        "let pair = (1, \"a\")\nmatch pair {\n    (n, text) => print(text + n as String),\n}\n";
    assert_eq!(run(&source), "a1\n");
}

#[test]
fn struct_pattern_errors_are_reported() {
    assert_eq!(
        first_code("struct P { x: Int }\nlet p = P { x: 1 }\nmatch p {\n    P { missing } => print(1),\n}\n"),
        "E0224"
    );
    let errors = check_source("struct P { x: Int }\nstruct Q { x: Int }\nlet p = P { x: 1 }\nmatch p {\n    Q { x } => print(1),\n}\n").unwrap_err();
    assert!(
        errors.iter().any(|error| error.code == "E0226"),
        "{:?}",
        errors
    );
}

#[test]
fn tuple_pattern_arity_is_checked() {
    let source = "let pair = (1, 2)\nmatch pair {\n    (a, b, c) => print(a),\n}\n";
    assert_eq!(first_code(source), "E0204");
}

#[test]
fn refutable_struct_field_makes_the_match_non_exhaustive() {
    let source = "enum E {\n    A,\n    B,\n}\nstruct Holder {\n    e: E,\n}\nlet h = Holder { e: E.A }\nmatch h {\n    Holder { e: A } => print(1),\n}\n";
    assert_eq!(first_code(source), "E0231");
}

#[test]
fn payload_values_export_to_the_host_bridge() {
    // The bridge exports enums as {enum, variant, payload}.
    let source = "enum Boxed {\n    Value(Int),\n}\nlet boxed = Boxed.Value(5)\nprint(boxed)\n";
    assert_eq!(run(source), "Boxed.Value\n");
}

#[test]
fn option_inside_result_can_be_destructured() {
    // Lab finding LAB-LIVE-015.
    let source = "fn some(value: Int) -> Option[Int] {\n    return Some(value)\n}\nfn none() -> Option[Int] {\n    return None\n}\nfn f(r: Result[Option[Int], String]) -> Int {\n    return match r {\n        Ok(Some(v)) => v,\n        Ok(None) => 0,\n        Err(e) => -1,\n    }\n}\nfn good() -> Result[Option[Int], String] { return Ok(some(5)) }\nfn empty() -> Result[Option[Int], String] { return Ok(none()) }\nfn bad() -> Result[Option[Int], String] { return Err(\"e\") }\nprint(f(good()))\nprint(f(empty()))\nprint(f(bad()))\n";
    assert!(
        check_source(source).is_ok(),
        "{:?}",
        check_source(source).err()
    );
    assert_eq!(run(source), "5\n0\n-1\n");
}

#[test]
fn enum_payloads_can_name_a_same_file_structure() {
    // Lab finding LAB-LIVE-014.
    let source = "struct P {\n    x: Int,\n}\n\nenum E {\n    A(P),\n    Empty,\n}\n\nlet e = E.A(P { x: 4 })\nmatch e {\n    A(inner) => print(inner.x),\n    Empty => print(0),\n}\n";
    assert!(
        check_source(source).is_ok(),
        "{:?}",
        check_source(source).err()
    );
    assert_eq!(run(source), "4\n");
}

#[test]
fn arms_with_different_types_are_rejected() {
    // Lab finding LAB-LIVE-009.
    let annotated = "enum E {\n    A,\n    B,\n}\nlet e = E.B\nlet x: Int = match e {\n    A => 1,\n    B => \"s\",\n}\nprint(x)\n";
    assert_eq!(first_code(annotated), "E0202");

    let returned = "enum E {\n    A,\n    B,\n}\nfn pick(e: E) -> Int {\n    return match e {\n        A => 1,\n        B => \"s\",\n    }\n}\n";
    assert_eq!(first_code(returned), "E0202");

    let payload = "enum E {\n    A(Int),\n    B,\n}\nlet e = E.A(1)\nlet x: Int = match e {\n    A(v) => v,\n    B => \"s\",\n}\n";
    assert_eq!(first_code(payload), "E0202");

    // Same-typed arms still work.
    let valid = "enum E {\n    A,\n    B,\n}\nlet e = E.A\nlet x: Int = match e {\n    A => 1,\n    B => 2,\n}\nprint(x)\n";
    assert!(check_source(valid).is_ok());
}
