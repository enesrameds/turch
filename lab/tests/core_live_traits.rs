//! Independent validation of Core's newest trait features:
//! default method bodies, inherent/associated functions, and `dyn Trait`
//! dispatch. Written from the language behavior, not copied from Core tests.

use turch::{check_source, run_source};

fn run(source: &str) -> String {
    let mut output = Vec::new();
    run_source(source, &mut output).expect("program should run");
    String::from_utf8(output).unwrap()
}

#[test]
fn default_method_calls_the_overridden_method() {
    let source = "trait Greet {\n    fn name(self) -> String\n    fn hello(self) -> String {\n        return \"Hello \" + self.name()\n    }\n}\nstruct Person {\n    name: String,\n}\nimpl Greet for Person {\n    fn name(self) -> String { return self.name }\n}\nprint(Person { name: \"Ada\" }.hello())\n";
    assert_eq!(run(source), "Hello Ada\n");
}

#[test]
fn inherent_associated_functions_and_methods() {
    let source = "struct Counter {\n    value: Int,\n}\nimpl Counter {\n    fn new(start: Int) -> Counter {\n        return Counter { value: start }\n    }\n    fn zero() -> Counter {\n        return Counter { value: 0 }\n    }\n    fn bump(self) -> Int {\n        self.value = self.value + 1\n        return self.value\n    }\n}\nlet counter = Counter.new(5)\nprint(counter.bump())\nprint(counter.bump())\nprint(Counter.zero().value)\n";
    assert_eq!(run(source), "6\n7\n0\n");
}

#[test]
fn trait_associated_function_is_callable_through_the_type() {
    let source = "struct Marker {\n    value: Int,\n}\ntrait DefaultValue {\n    fn default_value() -> Int\n}\nimpl DefaultValue for Marker {\n    fn default_value() -> Int {\n        return 7\n    }\n}\nprint(Marker.default_value())\n";
    assert_eq!(run(source), "7\n");
}

#[test]
fn trait_signature_can_name_a_same_file_struct() {
    let returns = "struct S {\n    n: Int,\n}\ntrait T {\n    fn make() -> S\n}\nimpl T for S {\n    fn make() -> S { return S { n: 1 } }\n}\nprint(S.make().n)\n";
    assert_eq!(run(returns), "1\n");
    let parameter = "struct S {\n    n: Int,\n}\ntrait T {\n    fn take(self, other: S) -> Int\n}\nimpl T for S {\n    fn take(self, other: S) -> Int { return self.n + other.n }\n}\nprint(S { n: 1 }.take(S { n: 2 }))\n";
    assert_eq!(run(parameter), "3\n");
}

#[test]
fn dyn_trait_dispatches_on_the_runtime_type() {
    let source = "trait Show {\n    fn show(self) -> String\n}\nstruct User {\n    name: String,\n}\nstruct Point {\n    x: Int,\n    y: Int,\n}\nimpl Show for User {\n    fn show(self) -> String { return \"user \" + self.name }\n}\nimpl Show for Point {\n    fn show(self) -> String { return \"(\" + self.x as String + \", \" + self.y as String + \")\" }\n}\nfn render(item: dyn Show) -> String {\n    return item.show()\n}\nlet user = User { name: \"Enes\" }\nlet point = Point { x: 1, y: 2 }\nlet items: [dyn Show] = [user, point]\nfor item in items {\n    print(item.show())\n}\nprint(render(user))\nprint(render(point))\n";
    assert_eq!(run(source), "user Enes\n(1, 2)\nuser Enes\n(1, 2)\n");
}

#[test]
fn a_non_implementing_type_is_rejected_for_dyn() {
    let source = "trait Show {\n    fn show(self) -> String\n}\nstruct Ghost {\n    n: Int,\n}\nlet ghost: dyn Show = Ghost { n: 1 }\n";
    let errors = check_source(source).unwrap_err();
    assert!(
        errors.iter().any(|error| error.code == "E0202"),
        "{errors:?}"
    );
}

#[test]
fn dyn_as_a_struct_field_dispatches() {
    // Core implemented this after the first wave; the field now accepts any
    // implementing structure and dispatches on the runtime type.
    let source = "trait Show {\n    fn show(self) -> String\n}\nstruct User {\n    name: String,\n}\nimpl Show for User {\n    fn show(self) -> String { return \"user \" + self.name }\n}\nstruct Holder {\n    item: dyn Show,\n}\nlet holder = Holder { item: User { name: \"Enes\" } }\nprint(holder.item.show())\nholder.item = User { name: \"Ada\" }\nprint(holder.item.show())\n";
    assert_eq!(run(source), "user Enes\nuser Ada\n");
}

#[test]
fn associated_function_called_through_an_instance_is_currently_allowed() {
    // Current behavior (recorded, not endorsed): the receiver is ignored and
    // the associated function runs. Rust would reject `s.make()`.
    let source = "struct S {\n    n: Int,\n}\nimpl S {\n    fn make() -> S {\n        return S { n: 1 }\n    }\n}\nlet s = S { n: 0 }\nprint(s.make().n)\n";
    assert_eq!(run(source), "1\n");
}
