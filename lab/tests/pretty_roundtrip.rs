//! Independent validation of the new Core AST printer (`turch::pretty`).
//!
//! For every corpus program: compile -> print -> compile the printed source ->
//! print again. The second print must equal the first (idempotence), and the
//! printed source must be accepted by the real frontend.

use turch::pretty;

fn round_trip(source: &str) {
    let program = turch::compile(source).unwrap_or_else(|errors| {
        panic!(
            "source should compile: {:?}\n{source}",
            errors.iter().map(|e| e.code).collect::<Vec<_>>()
        )
    });
    let once = pretty::print(&program);
    let reparsed = turch::compile(&once).unwrap_or_else(|errors| {
        panic!(
            "printed source should compile: {:?}\n{once}",
            errors.iter().map(|e| e.code).collect::<Vec<_>>()
        )
    });
    let twice = pretty::print(&reparsed);
    assert_eq!(once, twice, "printer is not idempotent for:\n{source}");
}

#[test]
fn printer_round_trips_shipped_flat_examples() {
    // Read-only: the examples are Ecosystem-owned and are never written.
    let examples = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("examples");
    let mut checked = 0;
    for entry in std::fs::read_dir(&examples).expect("examples directory") {
        let path = entry.unwrap().path();
        if path.extension().and_then(|extension| extension.to_str()) != Some("turch") {
            continue;
        }
        let source = std::fs::read_to_string(&path).unwrap();
        round_trip(&source);
        checked += 1;
    }
    assert!(
        checked >= 10,
        "expected the shipped examples, checked {checked}"
    );
}

#[test]
fn printer_round_trips_language_constructs() {
    for source in [
        "let x = 1\nx = x + 2\nprint(x)\n",
        "fn add(a: Int, b: Int) -> Int {\n    return a + b\n}\nprint(add(2, 3))\n",
        "fn id[T](value: T) -> T {\n    return value\n}\nprint(id(4))\n",
        "struct Box[T] {\n    value: T,\n}\nlet b = Box { value: 3 }\nprint(b.value)\n",
        "trait Show {\n    fn show(self) -> String\n}\nstruct S {\n    n: Int,\n}\nimpl Show for S {\n    fn show(self) -> String { return self.n as String }\n}\nprint(S { n: 7 }.show())\n",
        "enum Shape {\n    Rect(Int, Int),\n    Empty,\n}\nfn area(s: Shape) -> Int {\n    return match s {\n        Rect(w, h) if w > h => w * h,\n        Rect(w, h) => w + h,\n        Empty => 0,\n    }\n}\nprint(area(Shape.Rect(4, 2)))\n",
        "let f = fn(x: Int) -> Int { return x * 2 }\nprint(f(5))\n",
        "let values = [1, 2, 3]\nlet total = 0\nfor v in values {\n    total = total + v\n}\nprint(total)\n",
        "let m = Map[\"a\": 1, \"b\": 2]\nprint(m[\"b\"])\n",
        "fn parse(x: Int) -> Result[Int, String] {\n    if x < 0 { return Err(\"negative\") }\n    return Ok(x)\n}\nprint(parse(1))\nprint(parse(-1))\n",
        "type Pair = (Int, String)\nlet p: Pair = (1, \"a\")\nprint(p.0)\n",
        "trait Container {\n    type Item\n    fn get(self) -> Int\n}\nstruct S {\n    n: Int,\n}\nimpl Container for S {\n    type Item = Int\n    fn get(self) -> Int { return self.n }\n}\nprint(S { n: 1 }.get())\n",
        "let t = (1, \"a\")\nprint(t.1)\n",
        "if true {\n    print(1)\n} else {\n    print(2)\n}\n",
        "let i = 0\nwhile i < 3 {\n    i = i + 1\n}\nprint(i)\n",
    ] {
        round_trip(source);
    }
}
