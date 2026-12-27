//! Collection iteration tests: `for name in value` over arrays, tuples, and
//! maps, with break/continue and scoping rules.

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

#[test]
fn iterates_over_an_array() {
    let source = "let numbers = [10, 20, 30]\nlet total = 0\nfor n in numbers {\n    total = total + n\n}\nprint(total)\n";
    assert_eq!(run(source), "60\n");
}

#[test]
fn continue_and_break_work() {
    let source = "let numbers = [1, 2, 3, 4]\nfor n in numbers {\n    if n == 2 {\n        continue\n    }\n    print(n)\n}\nfor n in numbers {\n    if n == 3 {\n        break\n    }\n    print(n * 10)\n}\n";
    assert_eq!(run(source), "1\n3\n4\n10\n20\n");
}

#[test]
fn map_iteration_is_deterministic() {
    let source = "let ages = Map[\"can\": 20, \"ali\": 30, \"ayşe\": 25]\nfor name in ages {\n    print(name)\n}\n";
    let first = run(source);
    let second = run(source);
    assert_eq!(first, second);
    assert_eq!(first, "ali\nayşe\ncan\n");
}

#[test]
fn map_iteration_uses_natural_key_order() {
    // Lab finding LAB50-010: Int keys were sorted lexicographically.
    let source = "let numbers = Map[10: \"a\", 2: \"b\", -1: \"c\"]\nfor key in numbers {\n    print(key)\n}\nlet flags = Map[true: 1, false: 0]\nfor flag in flags {\n    print(flag)\n}\n";
    assert_eq!(run(source), "-1\n2\n10\nfalse\ntrue\n");
}

#[test]
fn iterates_over_a_tuple() {
    let source = "let pair = (\"a\", \"b\")\nfor item in pair {\n    print(item)\n}\n";
    assert_eq!(run(source), "a\nb\n");
}

#[test]
fn empty_collection_runs_zero_times() {
    let source = "let empty: [Int] = []\nfor item in empty {\n    print(item)\n}\nprint(1)\n";
    assert_eq!(run(source), "1\n");
}

#[test]
fn nested_loops_shadow_the_variable() {
    let source = "let outer = [1, 2]\nlet inner = [10, 20]\nfor value in outer {\n    for value in inner {\n        print(value)\n    }\n}\n";
    assert_eq!(run(source), "10\n20\n10\n20\n");
}

#[test]
fn loop_variable_is_scoped_to_the_loop() {
    let source = "let numbers = [1]\nfor n in numbers {\n    print(n)\n}\nprint(n)\n";
    assert_eq!(first_code(source), "E0201");
}

#[test]
fn element_type_flows_into_the_loop_variable() {
    let source = "let numbers = [1, 2]\nfor n in numbers {\n    let text: String = n\n}\n";
    assert_eq!(first_code(source), "E0202");
}

#[test]
fn iterating_a_non_collection_is_rejected() {
    assert_eq!(first_code("for n in 5 {\n    print(n)\n}\n"), "E0216");
}

#[test]
fn a_concrete_cursor_protocol_works() {
    // The smallest iterator protocol the current trait system can express:
    // a concrete structure with `has_next`/`next` trait methods.
    let source = "import collections\n\ntrait Cursor {\n    fn has_next(self) -> Bool\n    fn next(self) -> Int\n}\n\nstruct IntCursor {\n    items: [Int],\n    index: Int,\n}\n\nimpl Cursor for IntCursor {\n    fn has_next(self) -> Bool {\n        return self.index < collections.len(self.items)\n    }\n    fn next(self) -> Int {\n        let value = self.items[self.index]\n        self.index = self.index + 1\n        return value\n    }\n}\n\nfn total(cursor: IntCursor) -> Int {\n    let sum = 0\n    while cursor.has_next() {\n        sum = sum + cursor.next()\n    }\n    return sum\n}\n\nlet cursor = IntCursor { items: [1, 2, 3], index: 0 }\nprint(cursor.has_next())\nprint(cursor.next())\nprint(cursor.next())\nprint(total(IntCursor { items: [4, 5], index: 0 }))\n";
    assert_eq!(run(source), "true\n1\n2\n9\n");
}

#[test]
fn a_lazy_filter_cursor_pulls_values_on_demand() {
    let source = "import collections\n\ntrait LazyCursor {\n    fn has_next(self) -> Bool\n    fn next(self) -> Int\n}\n\nstruct Evens {\n    items: [Int],\n    index: Int,\n    pending: Option[Int],\n}\n\nimpl LazyCursor for Evens {\n    fn has_next(self) -> Bool {\n        let cached = match self.pending {\n            Some(v) => true,\n            None => false,\n        }\n        if cached {\n            return true\n        }\n        while self.index < collections.len(self.items) {\n            let value = self.items[self.index]\n            self.index = self.index + 1\n            if value % 2 == 0 {\n                self.pending = Some(value)\n                break\n            }\n        }\n        return match self.pending {\n            Some(v) => true,\n            None => false,\n        }\n    }\n    fn next(self) -> Int {\n        let result = match self.pending {\n            Some(v) => v,\n            None => 0,\n        }\n        self.pending = None\n        return result\n    }\n}\n\nlet evens = Evens { items: [1, 2, 3, 4, 5, 6], index: 0, pending: None }\nwhile evens.has_next() {\n    print(evens.next())\n}\n";
    assert_eq!(run(source), "2\n4\n6\n");
}

#[test]
fn vm_rejects_collection_iteration_explicitly() {
    let source = "let numbers = [1, 2]\nfor n in numbers {\n    print(n)\n}\n";
    let mut output = Vec::new();
    let errors = run_vm_source(source, &mut output).unwrap_err();
    assert!(errors.iter().any(|error| error.code == "E0400"));
}
