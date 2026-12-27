//! Explicit TURCH <-> host value mappings, verified through the real bridge.
//!
//! Each case drives `turch bridge` and checks the JSON representation that the
//! JavaScript/Python adapters receive (TURCH -> host) or that TURCH sees after
//! a host value is injected (host -> TURCH).

use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};

use turch::polyglot::json::{self, Json};

struct Bridge {
    child: std::process::Child,
    stdin: std::process::ChildStdin,
    stdout: BufReader<std::process::ChildStdout>,
    next_id: i64,
}

impl Bridge {
    fn start() -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_turch"))
            .arg("bridge")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let stdin = child.stdin.take().unwrap();
        let stdout = BufReader::new(child.stdout.take().unwrap());
        Self {
            child,
            stdin,
            stdout,
            next_id: 0,
        }
    }

    fn request(&mut self, code: &str, host: Json) -> Json {
        self.next_id += 1;
        let request = Json::Object(vec![
            ("id".to_owned(), Json::Int(self.next_id)),
            ("code".to_owned(), Json::String(code.to_owned())),
            ("host".to_owned(), host),
        ]);
        writeln!(self.stdin, "{}", request.render()).unwrap();
        self.stdin.flush().unwrap();
        let mut line = String::new();
        self.stdout.read_line(&mut line).unwrap();
        json::parse(line.trim()).unwrap()
    }
}

impl Drop for Bridge {
    fn drop(&mut self) {
        let _ = writeln!(self.stdin, "{{\"id\":999,\"shutdown\":true}}");
        let _ = self.stdin.flush();
        let _ = self.child.wait();
    }
}

fn bindings(response: &Json) -> &Json {
    assert_eq!(response.get("ok"), Some(&Json::Bool(true)), "{response:?}");
    response.get("bindings").unwrap()
}

#[test]
fn turch_values_map_to_json() {
    let cases: Vec<(&str, &str, Json)> = vec![
        ("int", "let x = 42", Json::Int(42)),
        ("negative", "let x = -1", Json::Int(-1)),
        ("float", "let x = 2.5", Json::Float(2.5)),
        ("integral float", "let x = 2.0", Json::Float(2.0)),
        ("bool", "let x = true", Json::Bool(true)),
        (
            "string",
            "let x = \"merhaba ✓\"",
            Json::String("merhaba ✓".to_owned()),
        ),
        (
            "i64 max",
            "let x = 9223372036854775807",
            Json::Int(i64::MAX),
        ),
        (
            "array",
            "let x = [1, 2]",
            Json::Array(vec![Json::Int(1), Json::Int(2)]),
        ),
        (
            "map",
            "let x = Map[\"a\": 1]",
            Json::Object(vec![("a".to_owned(), Json::Int(1))]),
        ),
        (
            "struct",
            "struct P {\n    x: Int,\n}\nlet x = P { x: 1 }",
            Json::Object(vec![("x".to_owned(), Json::Int(1))]),
        ),
        (
            "some",
            "fn f() -> Option[Int] { return Some(1) }\nlet x = f()",
            Json::Object(vec![
                ("option".to_owned(), Json::Bool(true)),
                ("value".to_owned(), Json::Int(1)),
            ]),
        ),
        (
            "none",
            "fn f() -> Option[Int] { return None }\nlet x = f()",
            Json::Object(vec![("option".to_owned(), Json::Bool(false))]),
        ),
        (
            "ok",
            "fn f() -> Result[Int, String] { return Ok(1) }\nlet x = f()",
            Json::Object(vec![
                ("ok".to_owned(), Json::Bool(true)),
                ("value".to_owned(), Json::Int(1)),
            ]),
        ),
        (
            "err",
            "fn f() -> Result[Int, String] { return Err(\"e\") }\nlet x = f()",
            Json::Object(vec![
                ("ok".to_owned(), Json::Bool(false)),
                ("error".to_owned(), Json::String("e".to_owned())),
            ]),
        ),
        (
            "enum",
            "enum C {\n    A,\n}\nlet x = C.A",
            Json::Object(vec![
                ("enum".to_owned(), Json::String("C".to_owned())),
                ("variant".to_owned(), Json::String("A".to_owned())),
                ("payload".to_owned(), Json::Array(Vec::new())),
            ]),
        ),
        ("void", "fn f() -> Void { }\nlet x = f()", Json::Null),
    ];
    let mut bridge = Bridge::start();
    for (name, code, expected) in cases {
        let response = bridge.request(code, Json::Object(Vec::new()));
        let bindings = bindings(&response);
        assert_eq!(bindings.get("x"), Some(&expected), "case `{name}`");
    }
}

#[test]
fn host_values_map_into_turch() {
    let mut bridge = Bridge::start();
    let host = Json::Object(vec![
        ("number".to_owned(), Json::Int(7)),
        ("text".to_owned(), Json::String("hi".to_owned())),
        ("flag".to_owned(), Json::Bool(true)),
        ("ratio".to_owned(), Json::Float(1.5)),
        (
            "items".to_owned(),
            Json::Array(vec![Json::Int(1), Json::Int(2)]),
        ),
        (
            "user".to_owned(),
            Json::Object(vec![
                ("name".to_owned(), Json::String("Enes".to_owned())),
                ("age".to_owned(), Json::Int(17)),
            ]),
        ),
    ]);
    let response = bridge.request(
        "print(number)\nprint(text)\nprint(flag)\nprint(ratio)\nprint(items[1])\nprint(user.name)\nprint(user.age)",
        host,
    );
    assert_eq!(
        response.get("output"),
        Some(&Json::String("7\nhi\ntrue\n1.5\n2\nEnes\n17\n".to_owned())),
        "{response:?}"
    );
}

#[test]
fn unmappable_host_values_are_rejected() {
    let mut bridge = Bridge::start();
    let response = bridge.request(
        "let x = nothing",
        Json::Object(vec![("nothing".to_owned(), Json::Null)]),
    );
    assert_eq!(response.get("ok"), Some(&Json::Bool(false)));
    let Json::Array(errors) = response.get("errors").unwrap() else {
        panic!("errors should be an array");
    };
    assert_eq!(
        errors[0].get("code"),
        Some(&Json::String("E0400".to_owned()))
    );
}
