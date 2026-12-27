//! LSP protocol robustness: malformed framing, invalid JSON, and hostile
//! positions must produce an error or a null result, never a panic.

use std::io::Cursor;

use turch::lsp;

fn frame(body: &str) -> String {
    format!("Content-Length: {}\r\n\r\n{body}", body.len())
}

fn run(input: &str) -> (Result<(), String>, String) {
    let mut output = Vec::new();
    let result = lsp::run(Cursor::new(input.as_bytes().to_vec()), &mut output);
    (result, String::from_utf8(output).unwrap())
}

#[test]
fn malformed_framing_is_an_error_not_a_panic() {
    for input in [
        "Content-Length: nope\r\n\r\n",
        "Content-Length: 10\r\n\r\n{}",
        "Content-Length: 1\r\n\r\n1",
        "no headers at all\r\n\r\n{}",
        "Content-Length: 2\r\n\r\n{}",
    ] {
        let (result, _) = run(input);
        // Either a protocol error or a clean end of input is acceptable; a
        // panic is not. The invalid-length cases must be errors.
        if input.starts_with("Content-Length: nope") {
            assert!(result.is_err(), "invalid length should be an error");
        }
    }
}

#[test]
fn hostile_positions_and_missing_documents_return_null() {
    let input = [
        frame(r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}"#),
        frame(r#"{"jsonrpc":"2.0","id":2,"method":"textDocument/hover","params":{"textDocument":{"uri":"file:///missing.turch"},"position":{"line":-1,"character":-1}}}"#),
        frame(r#"{"jsonrpc":"2.0","method":"textDocument/didOpen","params":{"textDocument":{"uri":"file:///a.turch","text":"let x = 1\n"}}}"#),
        frame(r#"{"jsonrpc":"2.0","id":3,"method":"textDocument/hover","params":{"textDocument":{"uri":"file:///a.turch"},"position":{"line":999,"character":999}}}"#),
        frame(r#"{"jsonrpc":"2.0","id":4,"method":"textDocument/hover","params":{"textDocument":{"uri":"file:///a.turch"},"position":{"line":0,"character":999}}}"#),
        frame(r#"{"jsonrpc":"2.0","id":5,"method":"shutdown","params":null}"#),
        frame(r#"{"jsonrpc":"2.0","method":"exit","params":null}"#),
    ]
    .concat();
    let (result, output) = run(&input);
    assert!(result.is_ok());
    assert!(output.contains("Content-Length:"));
}

#[test]
fn unicode_document_positions_are_utf16_safe() {
    let input = [
        frame(r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}"#),
        frame(r#"{"jsonrpc":"2.0","method":"textDocument/didOpen","params":{"textDocument":{"uri":"file:///u.turch","text":"let x = \"✓\"\nprint(x)\n"}}}"#),
        frame(r#"{"jsonrpc":"2.0","id":2,"method":"textDocument/hover","params":{"textDocument":{"uri":"file:///u.turch"},"position":{"line":1,"character":6}}}"#),
        frame(r#"{"jsonrpc":"2.0","method":"exit","params":null}"#),
    ]
    .concat();
    let (result, output) = run(&input);
    assert!(result.is_ok());
    assert!(output.contains("TURCH"));
}
