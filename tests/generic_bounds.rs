//! Trait-bound tests for generic functions: `fn render[T: Show](value: T)`.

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

const SHOW: &str = "trait Show {\n    fn show(self) -> String\n}\n\nstruct S {\n    n: Int,\n}\n\nimpl Show for S {\n    fn show(self) -> String { return self.n as String }\n}\n\n";

#[test]
fn bounded_type_parameter_can_call_trait_methods() {
    let source = format!("{SHOW}fn render[T: Show](value: T) -> String {{\n    return value.show()\n}}\nlet s = S {{ n: 7 }}\nprint(render(s))\n");
    assert!(check_source(&source).is_ok());
    assert_eq!(run(&source), "7\n");
}

#[test]
fn bound_is_enforced_at_the_call_site() {
    let source = format!("{SHOW}fn render[T: Show](value: T) -> String {{\n    return value.show()\n}}\nprint(render(1))\n");
    assert_eq!(first_code(&source), "E0256");
}

#[test]
fn unbounded_parameter_cannot_call_methods() {
    let source =
        format!("{SHOW}fn render[T](value: T) -> String {{\n    return value.show()\n}}\n");
    assert_eq!(first_code(&source), "E0249");
}

#[test]
fn multiple_bounds_are_independent() {
    let source = format!("{SHOW}fn both[A: Show, B: Show](a: A, b: B) -> String {{\n    return a.show() + b.show()\n}}\nlet s = S {{ n: 1 }}\nprint(both(s, s))\n");
    assert_eq!(run(&source), "11\n");
}

#[test]
fn bound_method_arguments_are_checked() {
    let source = "trait Scale {\n    fn scaled(self, factor: Int) -> Int\n}\nstruct S {\n    n: Int,\n}\nimpl Scale for S {\n    fn scaled(self, factor: Int) -> Int { return self.n * factor }\n}\nfn apply[T: Scale](value: T) -> Int {\n    return value.scaled(3)\n}\nlet s = S { n: 2 }\nprint(apply(s))\n";
    assert_eq!(run(source), "6\n");

    let bad = "trait Scale {\n    fn scaled(self, factor: Int) -> Int\n}\nstruct S {\n    n: Int,\n}\nimpl Scale for S {\n    fn scaled(self, factor: Int) -> Int { return self.n * factor }\n}\nfn apply[T: Scale](value: T) -> Int {\n    return value.scaled(\"x\")\n}\n";
    assert_eq!(first_code(bad), "E0202");
}

#[test]
fn bound_method_return_type_flows() {
    let source = format!("{SHOW}fn render[T: Show](value: T) -> String {{\n    return value.show()\n}}\nlet s = S {{ n: 1 }}\nlet n: Int = render(s)\n");
    assert_eq!(first_code(&source), "E0202");
}

#[test]
fn method_not_declared_by_the_trait_is_reported() {
    let source = format!(
        "{SHOW}fn render[T: Show](value: T) -> String {{\n    return value.missing()\n}}\n"
    );
    assert_eq!(first_code(&source), "E0250");
}

#[test]
fn multiple_bounds_allow_each_traits_methods() {
    let source = "trait Show {\n    fn show(self) -> String\n}\ntrait Scale {\n    fn scale(self, factor: Int) -> Int\n}\nstruct S {\n    n: Int,\n}\nimpl Show for S {\n    fn show(self) -> String { return self.n as String }\n}\nimpl Scale for S {\n    fn scale(self, factor: Int) -> Int { return self.n * factor }\n}\nfn describe[T: Show + Scale](value: T) -> String {\n    return value.show() + \":\" + value.scale(2) as String\n}\nlet s = S { n: 5 }\nprint(describe(s))\n";
    assert!(check_source(source).is_ok());
    assert_eq!(run(source), "5:10\n");
}

#[test]
fn every_bound_is_enforced_at_the_call_site() {
    let source = "trait Show {\n    fn show(self) -> String\n}\ntrait Scale {\n    fn scale(self, factor: Int) -> Int\n}\nstruct OnlyShow {\n    n: Int,\n}\nimpl Show for OnlyShow {\n    fn show(self) -> String { return \"s\" }\n}\nfn describe[T: Show + Scale](value: T) -> String {\n    return value.show()\n}\nprint(describe(OnlyShow { n: 1 }))\n";
    assert_eq!(first_code(source), "E0256");
}

#[test]
fn ambiguous_method_across_bounds_is_reported() {
    let source = "trait A {\n    fn m(self) -> Int\n}\ntrait B {\n    fn m(self) -> Int\n}\nstruct S {\n    n: Int,\n}\nimpl A for S {\n    fn m(self) -> Int { return 1 }\n}\nfn call[T: A + B](value: T) -> Int {\n    return value.m()\n}\n";
    let errors = check_source(source).unwrap_err();
    assert!(
        errors.iter().any(|error| error.code == "E0258"),
        "{:?}",
        errors.iter().map(|error| error.code).collect::<Vec<_>>()
    );
}

#[test]
fn bound_on_a_non_trait_name_is_reported_when_used() {
    let source = "fn render[T: Missing](value: T) -> T {\n    return value.nope()\n}\n";
    assert_eq!(first_code(source), "E0246");
}
