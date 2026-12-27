//! REPL behavior at the session level: persistent bindings, multiline input,
//! expression echo, environment inspection, error recovery, and reset.

use std::io::Cursor;

use turch::repl;

fn session(input: &str) -> String {
    let mut output = Vec::new();
    let code = repl::run(Cursor::new(input.as_bytes().to_vec()), &mut output);
    assert_eq!(code, 0);
    String::from_utf8(output).unwrap()
}

#[test]
fn bindings_and_functions_persist_between_lines() {
    let output = session("let x = 1\nx = x + 1\nprint(x)\nfn add(a: Int) -> Int {\n    return a + 1\n}\nprint(add(2))\n");
    assert!(output.contains("2\n"), "{output}");
    assert!(output.contains("3\n"), "{output}");
}

#[test]
fn multiline_function_declaration_is_buffered() {
    let output = session("fn double(n: Int) -> Int {\n    return n * 2\n}\nprint(double(4))\n");
    assert!(output.contains("8\n"), "{output}");
}

#[test]
fn expressions_echo_and_errors_do_not_end_the_session() {
    let output = session("1 + 2\nlet = 1\nprint(9)\n");
    assert!(output.contains("3\n"), "{output}");
    assert!(
        output.contains("E0101") || output.contains("Expected"),
        "{output}"
    );
    assert!(output.contains("9\n"), "{output}");
}

#[test]
fn env_and_reset_are_visible() {
    let output = session("let x = 1\n:env\n:reset\nprint(x)\n");
    assert!(output.contains("x = 1"), "{output}");
    assert!(output.contains("Session reset."), "{output}");
    assert!(
        output.contains("E0201") || output.contains("Undefined"),
        "{output}"
    );
}
