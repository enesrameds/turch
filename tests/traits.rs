//! Trait and impl tests: static method dispatch on structures.

use turch::{check_source, run_source, run_vm_source};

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

const DISPLAY: &str = "trait Display {\n    fn display(self) -> String\n}\n\nstruct User {\n    name: String,\n    age: Int,\n}\n\nimpl Display for User {\n    fn display(self) -> String {\n        return self.name + \" (\" + self.age as String + \")\"\n    }\n}\n";

#[test]
fn method_dispatches_statically() {
    let source = format!(
        "{DISPLAY}\nlet user = User {{ name: \"Enes\", age: 17 }}\nprint(user.display())\n"
    );
    assert!(check_source(&source).is_ok());
    assert_eq!(run(&source), "Enes (17)\n");
}

#[test]
fn trait_associated_functions_are_allowed() {
    // Associated functions have no receiver; they are called as `Type.name()`.
    let source = "trait T {\n    fn create() -> Int\n}\nstruct S {\n    x: Int,\n}\nimpl T for S {\n    fn create() -> Int {\n        return 1\n    }\n}\nprint(S.create())\n";
    assert!(check_source(source).is_ok());
    assert_eq!(run(source), "1\n");
}

#[test]
fn inherent_associated_functions_and_methods() {
    let source = "struct Counter {\n    value: Int,\n}\n\nimpl Counter {\n    fn new(start: Int) -> Counter {\n        return Counter { value: start }\n    }\n    fn bump(self) -> Int {\n        self.value = self.value + 1\n        return self.value\n    }\n}\n\nlet counter = Counter.new(5)\nprint(counter.bump())\nprint(counter.bump())\n";
    assert!(check_source(source).is_ok());
    assert_eq!(run(source), "6\n7\n");
}

#[test]
fn method_resolution_works_on_arbitrary_receivers() {
    let source = "trait Show {\n    fn show(self) -> String\n}\nstruct Inner {\n    n: Int,\n}\nstruct Holder {\n    inner: Inner,\n}\nimpl Show for Inner {\n    fn show(self) -> String { return self.n as String }\n}\nfn make() -> Inner {\n    return Inner { n: 3 }\n}\nlet holder = Holder { inner: Inner { n: 1 } }\nprint(holder.inner.show())\nprint(make().show())\nlet items = [Inner { n: 2 }]\nprint(items[0].show())\n";
    assert!(check_source(source).is_ok());
    assert_eq!(run(source), "1\n3\n2\n");
}

#[test]
fn impl_with_a_missing_self_is_a_signature_mismatch() {
    let source = "trait T {\n    fn m(self) -> Int\n}\nstruct S { x: Int }\nimpl T for S {\n    fn m() -> Int { return 1 }\n}\n";
    assert_eq!(first_code(source), "E0251");
}

#[test]
fn associated_types_are_bound_per_impl() {
    let source = "trait Container {\n    type Item\n    fn get(self) -> Item\n}\n\nstruct IntBox {\n    value: Int,\n}\n\nstruct StrBox {\n    value: String,\n}\n\nimpl Container for IntBox {\n    type Item = Int\n    fn get(self) -> Int { return self.value }\n}\n\nimpl Container for StrBox {\n    type Item = String\n    fn get(self) -> String { return self.value }\n}\n\nlet int_box = IntBox { value: 5 }\nlet str_box = StrBox { value: \"hi\" }\nprint(int_box.get())\nprint(str_box.get())\n";
    assert!(check_source(source).is_ok());
    assert_eq!(run(source), "5\nhi\n");
}

#[test]
fn missing_associated_type_is_e0259() {
    let source = "trait C {\n    type Item\n    fn get(self) -> Item\n}\nstruct S { x: Int }\nimpl C for S {\n    fn get(self) -> Int { return self.x }\n}\n";
    let errors = check_source(source).unwrap_err();
    assert!(
        errors.iter().any(|error| error.code == "E0259"),
        "{:?}",
        errors
    );
}

#[test]
fn extra_associated_type_is_e0260() {
    let source = "trait C {\n    fn get(self) -> Int\n}\nstruct S { x: Int }\nimpl C for S {\n    type Other = Int\n    fn get(self) -> Int { return self.x }\n}\n";
    let errors = check_source(source).unwrap_err();
    assert!(
        errors.iter().any(|error| error.code == "E0260"),
        "{:?}",
        errors
    );
}

#[test]
fn associated_type_mismatch_is_e0251() {
    let source = "trait C {\n    type Item\n    fn get(self) -> Item\n}\nstruct S { x: Int }\nimpl C for S {\n    type Item = String\n    fn get(self) -> Int { return self.x }\n}\n";
    let errors = check_source(source).unwrap_err();
    assert!(
        errors.iter().any(|error| error.code == "E0251"),
        "{:?}",
        errors
    );
}

#[test]
fn duplicate_method_in_impl_is_reported() {
    let source = "trait T {\n    fn m(self) -> Int\n}\nstruct S { x: Int }\nimpl T for S {\n    fn m(self) -> Int { return 1 }\n    fn m(self) -> Int { return 2 }\n}\n";
    let errors = check_source(source).unwrap_err();
    assert!(
        errors.iter().any(|error| error.code == "E0252"),
        "{:?}",
        errors
    );
}

#[test]
fn method_with_extra_parameters() {
    let source = "trait Scale {\n    fn scaled(self, factor: Int) -> Int\n}\n\nstruct Size {\n    value: Int,\n}\n\nimpl Scale for Size {\n    fn scaled(self, factor: Int) -> Int {\n        return self.value * factor\n    }\n}\n\nlet size = Size { value: 7 }\nprint(size.scaled(3))\n";
    assert!(check_source(source).is_ok());
    assert_eq!(run(source), "21\n");
}

#[test]
fn two_structures_can_implement_the_same_trait() {
    let source = "trait Label {\n    fn label(self) -> String\n}\n\nstruct A { n: Int }\nstruct B { n: Int }\n\nimpl Label for A {\n    fn label(self) -> String { return \"A\" }\n}\n\nimpl Label for B {\n    fn label(self) -> String { return \"B\" }\n}\n\nlet a = A { n: 1 }\nlet b = B { n: 2 }\nprint(a.label())\nprint(b.label())\n";
    assert_eq!(run(source), "A\nB\n");
}

#[test]
fn missing_method_is_e0244() {
    let source = "trait T {\n    fn one(self) -> Int\n    fn two(self) -> Int\n}\nstruct S { x: Int }\nimpl T for S {\n    fn one(self) -> Int { return 1 }\n}\n";
    assert_eq!(first_code(source), "E0244");
}

#[test]
fn extra_method_is_e0245() {
    let source = "trait T {\n    fn one(self) -> Int\n}\nstruct S { x: Int }\nimpl T for S {\n    fn one(self) -> Int { return 1 }\n    fn two(self) -> Int { return 2 }\n}\n";
    assert_eq!(first_code(source), "E0245");
}

#[test]
fn signature_mismatch_is_e0251() {
    let source = "trait T {\n    fn one(self) -> Int\n}\nstruct S { x: Int }\nimpl T for S {\n    fn one(self) -> String { return \"x\" }\n}\n";
    assert_eq!(first_code(source), "E0251");
}

#[test]
fn unknown_trait_is_e0246() {
    let source =
        "struct S { x: Int }\nimpl Missing for S {\n    fn one(self) -> Int { return 1 }\n}\n";
    assert_eq!(first_code(source), "E0246");
}

#[test]
fn unknown_structure_is_e0247() {
    let source = "trait T {\n    fn one(self) -> Int\n}\nimpl T for Missing {\n    fn one(self) -> Int { return 1 }\n}\n";
    assert_eq!(first_code(source), "E0247");
}

#[test]
fn duplicate_impl_is_e0248() {
    let source = "trait T {\n    fn one(self) -> Int\n}\nstruct S { x: Int }\nimpl T for S {\n    fn one(self) -> Int { return 1 }\n}\nimpl T for S {\n    fn one(self) -> Int { return 2 }\n}\n";
    assert_eq!(first_code(source), "E0248");
}

#[test]
fn method_on_non_structure_is_e0249() {
    let source = "let x = 1\nprint(x.display())\n";
    assert_eq!(first_code(source), "E0249");
}

#[test]
fn unknown_method_is_e0250() {
    let source = "struct S { x: Int }\nlet s = S { x: 1 }\nprint(s.missing())\n";
    assert_eq!(first_code(source), "E0250");
}

#[test]
fn duplicate_trait_is_e0252() {
    let source = "trait T {\n    fn one(self) -> Int\n}\ntrait T {\n    fn two(self) -> Int\n}\n";
    assert_eq!(first_code(source), "E0252");
}

#[test]
fn wrong_method_argument_type_is_e0202() {
    let source = "trait T {\n    fn one(self, n: Int) -> Int\n}\nstruct S { x: Int }\nimpl T for S {\n    fn one(self, n: Int) -> Int { return n }\n}\nlet s = S { x: 1 }\nprint(s.one(\"bad\"))\n";
    assert_eq!(first_code(source), "E0202");
}

#[test]
fn vm_rejects_method_dispatch_cleanly() {
    let source = format!(
        "{DISPLAY}\nlet user = User {{ name: \"Enes\", age: 17 }}\nprint(user.display())\n"
    );
    let mut output = Vec::new();
    let result = run_vm_source(&source, &mut output);
    match result {
        Err(diagnostics) => assert!(diagnostics.iter().any(|d| d.code == "E0400")),
        Ok(()) => panic!("the VM must not silently diverge on method dispatch"),
    }
}

const GREETER: &str = "trait Greeter {\n    fn greeting(self) -> String {\n        return \"hello\"\n    }\n    fn excited(self) -> String {\n        return self.greeting() + \"!\"\n    }\n}\n\nstruct English {\n    name: String,\n}\n\nimpl Greeter for English {\n}\n\nstruct Turkish {\n    name: String,\n}\n\nimpl Greeter for Turkish {\n    fn greeting(self) -> String {\n        return \"merhaba \" + self.name\n    }\n}\n";

#[test]
fn default_trait_methods_are_used_when_omitted() {
    let source = format!("{GREETER}\nlet english = English {{ name: \"Ada\" }}\nprint(english.greeting())\nprint(english.excited())\n");
    assert!(check_source(&source).is_ok());
    assert_eq!(run(&source), "hello\nhello!\n");
}

#[test]
fn default_methods_see_overrides() {
    let source = format!("{GREETER}\nlet turkish = Turkish {{ name: \"Enes\" }}\nprint(turkish.greeting())\nprint(turkish.excited())\n");
    assert_eq!(run(&source), "merhaba Enes\nmerhaba Enes!\n");
}

#[test]
fn an_explicit_override_wins() {
    let source = "trait T {\n    fn m(self) -> Int {\n        return 1\n    }\n}\nstruct S {\n    x: Int,\n}\nimpl T for S {\n    fn m(self) -> Int {\n        return 2\n    }\n}\nlet s = S { x: 0 }\nprint(s.m())\n";
    assert_eq!(run(source), "2\n");
}

#[test]
fn a_default_body_with_a_type_error_is_reported() {
    let source = "trait T {\n    fn m(self) -> Int {\n        return \"s\"\n    }\n}\nstruct S {\n    x: Int,\n}\nimpl T for S {\n}\n";
    let errors = check_source(source).unwrap_err();
    assert!(
        errors.iter().any(|error| error.code == "E0202"),
        "{errors:?}"
    );
}

const DYNAMIC: &str = "trait Show {\n    fn show(self) -> String\n}\n\nstruct User {\n    name: String,\n}\n\nstruct Point {\n    x: Int,\n    y: Int,\n}\n\nimpl Show for User {\n    fn show(self) -> String {\n        return \"user \" + self.name\n    }\n}\n\nimpl Show for Point {\n    fn show(self) -> String {\n        return \"(\" + self.x as String + \", \" + self.y as String + \")\"\n    }\n}\n";

#[test]
fn trait_objects_dispatch_dynamically() {
    let source = format!("{DYNAMIC}\nfn render(item: dyn Show) -> String {{\n    return item.show()\n}}\nlet user = User {{ name: \"Enes\" }}\nlet point = Point {{ x: 1, y: 2 }}\nlet items: [dyn Show] = [user, point]\nfor item in items {{\n    print(item.show())\n}}\nprint(render(user))\nprint(render(point))\n");
    assert!(check_source(&source).is_ok());
    assert_eq!(run(&source), "user Enes\n(1, 2)\nuser Enes\n(1, 2)\n");
}

#[test]
fn a_non_implementing_structure_is_rejected() {
    let source = format!("{DYNAMIC}\nstruct Ghost {{\n    n: Int,\n}}\nlet ghost = Ghost {{ n: 1 }}\nlet item: dyn Show = ghost\n");
    assert_eq!(first_code(&source), "E0202");
}

#[test]
fn unknown_trait_in_dyn_is_rejected() {
    assert_eq!(first_code("let x: dyn Missing = 1\n"), "E0246");
}

#[test]
fn trait_objects_work_as_structure_fields() {
    let source = format!("{DYNAMIC}\nstruct Holder {{\n    item: dyn Show,\n}}\nlet holder = Holder {{ item: User {{ name: \"Enes\" }} }}\nprint(holder.item.show())\nholder.item = Point {{ x: 3, y: 4 }}\nprint(holder.item.show())\n");
    assert!(
        check_source(&source).is_ok(),
        "{:?}",
        check_source(&source).err()
    );
    assert_eq!(run(&source), "user Enes\n(3, 4)\n");
}

#[test]
fn a_non_implementing_structure_cannot_fill_a_trait_object_field() {
    let source = format!("{DYNAMIC}\nstruct Holder {{\n    item: dyn Show,\n}}\nstruct Ghost {{\n    n: Int,\n}}\nlet holder = Holder {{ item: Ghost {{ n: 1 }} }}\n");
    assert_eq!(first_code(&source), "E0202");
}

#[test]
fn trait_signatures_can_name_a_same_file_structure() {
    // Lab finding LAB-LIVE-001: traits are resolved before structures.
    let source = "struct S {\n    x: Int,\n}\n\ntrait Show {\n    fn show(self) -> S\n}\n\nimpl Show for S {\n    fn show(self) -> S {\n        return self\n    }\n}\n\nlet s = S { x: 3 }\nlet shown = s.show()\nprint(shown.x)\n";
    assert!(
        check_source(source).is_ok(),
        "{:?}",
        check_source(source).err()
    );
    assert_eq!(run(source), "3\n");
}

#[test]
fn trait_signatures_can_name_a_later_structure_in_payload_positions() {
    let source = "trait Show {\n    fn wrap(self) -> [S]\n}\n\nstruct S {\n    x: Int,\n}\n";
    assert!(
        check_source(source).is_ok(),
        "{:?}",
        check_source(source).err()
    );
}

#[test]
fn associated_types_resolve_in_impl_signatures() {
    // LAB-LIVE-029.
    let source = "trait Container {\n    type Item\n    fn first(self) -> Item\n}\nstruct Box {\n    v: Int,\n}\nimpl Container for Box {\n    type Item = Int\n    fn first(self) -> Item {\n        return self.v\n    }\n}\nlet b = Box { v: 5 }\nprint(b.first())\n";
    assert!(
        check_source(source).is_ok(),
        "{:?}",
        check_source(source).err()
    );
    assert_eq!(run(source), "5\n");
}
