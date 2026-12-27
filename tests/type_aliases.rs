//! Type alias tests: `type Name = Type` resolved everywhere a type is used.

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

#[test]
fn alias_is_usable_in_bindings_and_parameters() {
    let source = "type Score = Int\n\nfn bonus(base: Score) -> Score {\n    return base + 1\n}\n\nlet value: Score = 41\nprint(bonus(value))\n";
    assert!(check_source(source).is_ok());
    assert_eq!(run(source), "42\n");
}

#[test]
fn alias_of_compound_types() {
    let source = "type Numbers = [Int]\ntype Registry = Map[String, Numbers]\nlet numbers: Numbers = [1, 2]\nlet registry: Registry = Map[\"a\": numbers]\nprint(registry[\"a\"][1])\n";
    assert_eq!(run(source), "2\n");
}

#[test]
fn alias_of_a_structure() {
    let source = "struct Point {\n    x: Int,\n}\ntype Location = Point\nlet p: Location = Point { x: 7 }\nprint(p.x)\n";
    assert_eq!(run(source), "7\n");
}

#[test]
fn chained_aliases_resolve() {
    let source = "type A = Int\ntype B = A\nlet x: B = 5\nprint(x)\n";
    assert_eq!(run(source), "5\n");
}

#[test]
fn alias_mismatch_is_a_type_error() {
    let source = "type Score = Int\nlet value: Score = \"s\"\n";
    assert_eq!(first_code(source), "E0202");
}

#[test]
fn cyclic_alias_is_rejected() {
    let source = "type A = B\ntype B = A\nlet x: A = 1\n";
    assert_eq!(first_code(source), "E0261");
}

#[test]
fn duplicate_alias_is_rejected() {
    let source = "type A = Int\ntype A = String\n";
    assert_eq!(first_code(source), "E0262");
}

#[test]
fn alias_inside_generic_type_arguments() {
    let source = "type Score = Int\nstruct Box[T] {\n    value: T,\n}\nlet boxed: Box[Score] = Box { value: 5 }\nprint(boxed.value)\n";
    assert_eq!(run(source), "5\n");
}
