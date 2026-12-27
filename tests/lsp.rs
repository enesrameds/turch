//! LSP protocol tests: framed JSON-RPC over buffers, real diagnostics from the
//! existing checker, hover, definition, and shutdown.

use turch::lsp;
use turch::polyglot::json::{self, Json};

fn frame(message: &Json) -> String {
    let body = message.render();
    format!("Content-Length: {}\r\n\r\n{body}", body.len())
}

fn request(id: i64, method: &str, params: Json) -> Json {
    Json::Object(vec![
        ("jsonrpc".to_owned(), Json::String("2.0".to_owned())),
        ("id".to_owned(), Json::Int(id)),
        ("method".to_owned(), Json::String(method.to_owned())),
        ("params".to_owned(), params),
    ])
}

fn notification(method: &str, params: Json) -> Json {
    Json::Object(vec![
        ("jsonrpc".to_owned(), Json::String("2.0".to_owned())),
        ("method".to_owned(), Json::String(method.to_owned())),
        ("params".to_owned(), params),
    ])
}

fn did_open(uri: &str, text: &str) -> Json {
    notification(
        "textDocument/didOpen",
        Json::Object(vec![(
            "textDocument".to_owned(),
            Json::Object(vec![
                ("uri".to_owned(), Json::String(uri.to_owned())),
                ("languageId".to_owned(), Json::String("turch".to_owned())),
                ("version".to_owned(), Json::Int(1)),
                ("text".to_owned(), Json::String(text.to_owned())),
            ]),
        )]),
    )
}

fn position_request(id: i64, method: &str, uri: &str, line: i64, character: i64) -> Json {
    request(
        id,
        method,
        Json::Object(vec![
            (
                "textDocument".to_owned(),
                Json::Object(vec![("uri".to_owned(), Json::String(uri.to_owned()))]),
            ),
            (
                "position".to_owned(),
                Json::Object(vec![
                    ("line".to_owned(), Json::Int(line)),
                    ("character".to_owned(), Json::Int(character)),
                ]),
            ),
        ]),
    )
}

/// Parse `Content-Length` framed messages from the server output.
fn responses(output: &str) -> Vec<Json> {
    let mut messages = Vec::new();
    let mut rest = output;
    while let Some(index) = rest.find("Content-Length:") {
        let header_end = match rest[index..].find("\r\n\r\n") {
            Some(offset) => index + offset + 4,
            None => break,
        };
        let header = &rest[index..header_end];
        let length: usize = header
            .trim_start_matches("Content-Length:")
            .trim()
            .parse()
            .unwrap();
        let body = &rest[header_end..header_end + length];
        messages.push(json::parse(body).unwrap());
        rest = &rest[header_end + length..];
    }
    messages
}

#[test]
fn server_answers_initialize_and_publishes_diagnostics() {
    let uri = "file:///demo.turch";
    let input = [
        frame(&request(1, "initialize", Json::Object(vec![]))),
        frame(&did_open(uri, "let x: Int = \"s\"\n")),
        frame(&request(2, "shutdown", Json::Null)),
        frame(&notification("exit", Json::Null)),
    ]
    .concat();

    let mut output: Vec<u8> = Vec::new();
    lsp::run(input.as_bytes(), &mut output).unwrap();
    let messages = responses(&String::from_utf8(output).unwrap());
    assert_eq!(messages.len(), 3);

    // initialize
    assert_eq!(messages[0].get("id"), Some(&Json::Int(1)));
    let capabilities = messages[0]
        .get("result")
        .unwrap()
        .get("capabilities")
        .unwrap();
    assert_eq!(capabilities.get("hoverProvider"), Some(&Json::Bool(true)));
    assert_eq!(
        capabilities.get("definitionProvider"),
        Some(&Json::Bool(true))
    );

    // publishDiagnostics
    assert_eq!(
        messages[1].get("method"),
        Some(&Json::String("textDocument/publishDiagnostics".to_owned()))
    );
    let Json::Array(diagnostics) = messages[1]
        .get("params")
        .unwrap()
        .get("diagnostics")
        .unwrap()
    else {
        panic!("diagnostics should be an array");
    };
    assert_eq!(diagnostics.len(), 1);
    assert_eq!(
        diagnostics[0].get("code"),
        Some(&Json::String("E0202".to_owned()))
    );
    assert_eq!(diagnostics[0].get("severity"), Some(&Json::Int(1)));

    // shutdown
    assert_eq!(messages[2].get("id"), Some(&Json::Int(2)));
    assert_eq!(messages[2].get("result"), Some(&Json::Null));
}

#[test]
fn hover_and_definition_use_the_real_source() {
    let uri = "file:///demo.turch";
    let text = "let total = 1\nprint(total)\n";
    let input = [
        frame(&request(1, "initialize", Json::Object(vec![]))),
        frame(&did_open(uri, text)),
        // Hover over `total` in the print line (line 1, character 7).
        frame(&position_request(2, "textDocument/hover", uri, 1, 7)),
        frame(&position_request(3, "textDocument/definition", uri, 1, 7)),
        frame(&request(4, "shutdown", Json::Null)),
        frame(&notification("exit", Json::Null)),
    ]
    .concat();

    let mut output: Vec<u8> = Vec::new();
    lsp::run(input.as_bytes(), &mut output).unwrap();
    let messages = responses(&String::from_utf8(output).unwrap());

    // messages: initialize, diagnostics, hover, definition, shutdown
    let hover = messages[2].get("result").unwrap();
    let contents = hover.get("contents").unwrap().get("value").unwrap();
    assert_eq!(contents, &Json::String("TURCH `variable total`".to_owned()));

    let definition = messages[3].get("result").unwrap();
    let start = definition.get("range").unwrap().get("start").unwrap();
    assert_eq!(definition.get("uri"), Some(&Json::String(uri.to_owned())));
    assert_eq!(start.get("line"), Some(&Json::Int(0)));
    assert_eq!(start.get("character"), Some(&Json::Int(4)));
}

fn document_params(uri: &str) -> Json {
    Json::Object(vec![(
        "textDocument".to_owned(),
        Json::Object(vec![("uri".to_owned(), Json::String(uri.to_owned()))]),
    )])
}

#[test]
fn document_symbols_and_completion() {
    let uri = "file:///demo.turch";
    let text = "struct Point {\n    x: Int,\n}\nfn area(p: Point) -> Int {\n    return p.x\n}\nlet origin = Point { x: 0 }\n";
    let input = [
        frame(&request(1, "initialize", Json::Object(vec![]))),
        frame(&did_open(uri, text)),
        frame(&request(
            2,
            "textDocument/documentSymbol",
            document_params(uri),
        )),
        frame(&request(3, "textDocument/completion", document_params(uri))),
        frame(&request(4, "shutdown", Json::Null)),
        frame(&notification("exit", Json::Null)),
    ]
    .concat();
    let mut output: Vec<u8> = Vec::new();
    lsp::run(input.as_bytes(), &mut output).unwrap();
    let messages = responses(&String::from_utf8(output).unwrap());

    // messages: initialize, diagnostics, documentSymbol, completion, shutdown
    let Json::Array(symbols) = messages[2].get("result").unwrap() else {
        panic!("symbols should be an array");
    };
    let by_name = |name: &str| {
        symbols
            .iter()
            .find(|symbol| symbol.get("name") == Some(&Json::String(name.to_owned())))
            .unwrap()
    };
    assert_eq!(by_name("Point").get("kind"), Some(&Json::Int(23)));
    assert_eq!(by_name("area").get("kind"), Some(&Json::Int(12)));
    assert_eq!(by_name("origin").get("kind"), Some(&Json::Int(13)));

    let Json::Array(items) = messages[3].get("result").unwrap() else {
        panic!("completion should be an array");
    };
    let labels: Vec<String> = items
        .iter()
        .filter_map(|item| match item.get("label") {
            Some(Json::String(label)) => Some(label.clone()),
            _ => None,
        })
        .collect();
    assert!(labels.contains(&"fn".to_owned()));
    assert!(labels.contains(&"Point".to_owned()));
    assert!(labels.contains(&"origin".to_owned()));
}

#[test]
fn capabilities_advertise_every_handled_method() {
    // The server handles didOpen/didChange, hover, definition, documentSymbol
    // and completion - each must be advertised.
    let input = [
        frame(&request(1, "initialize", Json::Object(vec![]))),
        frame(&notification("exit", Json::Null)),
    ]
    .concat();
    let mut output: Vec<u8> = Vec::new();
    lsp::run(input.as_bytes(), &mut output).unwrap();
    let messages = responses(&String::from_utf8(output).unwrap());
    let capabilities = messages[0]
        .get("result")
        .unwrap()
        .get("capabilities")
        .unwrap();
    assert_eq!(capabilities.get("textDocumentSync"), Some(&Json::Int(1)));
    for name in [
        "hoverProvider",
        "definitionProvider",
        "documentSymbolProvider",
    ] {
        assert_eq!(capabilities.get(name), Some(&Json::Bool(true)), "{name}");
    }
    assert!(
        capabilities.get("completionProvider").is_some(),
        "completionProvider missing"
    );
}

#[test]
fn unsupported_methods_get_a_json_rpc_error() {
    let input = [
        frame(&request(1, "initialize", Json::Object(vec![]))),
        frame(&request(2, "textDocument/rename", Json::Object(vec![]))),
        frame(&notification("exit", Json::Null)),
    ]
    .concat();
    let mut output: Vec<u8> = Vec::new();
    lsp::run(input.as_bytes(), &mut output).unwrap();
    let messages = responses(&String::from_utf8(output).unwrap());
    let error = messages[1].get("error").unwrap();
    assert_eq!(error.get("code"), Some(&Json::Int(-32601)));
}

#[test]
fn header_framing_variants_are_accepted() {
    // CRLF, LF-only, mixed, extra headers, lowercase name, spaces before `:`.
    let message = request(1, "initialize", Json::Object(vec![])).render();
    let length = message.len();
    let variants = [
        format!("Content-Length: {length}\r\n\r\n{message}"),
        format!("Content-Length: {length}\n\n{message}"),
        format!("Content-Length: {length}\r\nContent-Type: application/json\r\n\r\n{message}"),
        format!("content-length: {length}\r\n\r\n{message}"),
        format!("Content-Length : {length}\r\n\r\n{message}"),
    ];
    for variant in variants {
        let input = format!("{variant}{}", frame(&notification("exit", Json::Null)));
        let mut output: Vec<u8> = Vec::new();
        lsp::run(input.as_bytes(), &mut output)
            .unwrap_or_else(|error| panic!("framing variant failed: {error}"));
        let messages = responses(&String::from_utf8(output).unwrap());
        assert!(!messages.is_empty(), "no initialize response");
    }
}

#[test]
fn oversized_content_length_is_rejected_before_allocation() {
    // Lab finding LAB50-012: the header must not drive an unbounded allocation.
    for header in [
        "Content-Length: 999999999\r\n\r\n",
        "Content-Length: 16777217\r\n\r\n",
    ] {
        let mut output: Vec<u8> = Vec::new();
        let error = lsp::run(header.as_bytes(), &mut output).unwrap_err();
        assert!(error.contains("exceeds"), "{error}");
    }
}

#[test]
fn the_message_limit_itself_is_accepted() {
    // 16 MiB is allowed by the check; the body is then truncated, which is a
    // different (read) error, proving the cap is `>` and not `>=`.
    let mut output: Vec<u8> = Vec::new();
    let error = lsp::run("Content-Length: 16777216\r\n\r\n".as_bytes(), &mut output).unwrap_err();
    assert!(error.contains("Truncated"), "{error}");
}

#[test]
fn did_change_with_content_changes_updates_the_document() {
    // Lab finding LAB-LIVE-026: real editors send contentChanges.
    let uri = "file:///change.turch";
    let changed = Json::Object(vec![
        ("jsonrpc".to_owned(), Json::String("2.0".to_owned())),
        (
            "method".to_owned(),
            Json::String("textDocument/didChange".to_owned()),
        ),
        (
            "params".to_owned(),
            Json::Object(vec![
                (
                    "textDocument".to_owned(),
                    Json::Object(vec![
                        ("uri".to_owned(), Json::String(uri.to_owned())),
                        ("version".to_owned(), Json::Int(2)),
                    ]),
                ),
                (
                    "contentChanges".to_owned(),
                    Json::Array(vec![Json::Object(vec![(
                        "text".to_owned(),
                        Json::String("let x: Int = \"s\"\n".to_owned()),
                    )])]),
                ),
            ]),
        ),
    ]);
    let input = [
        frame(&request(1, "initialize", Json::Object(vec![]))),
        frame(&did_open(uri, "let x = 1\n")),
        frame(&changed),
        frame(&request(2, "shutdown", Json::Null)),
        frame(&notification("exit", Json::Null)),
    ]
    .concat();
    let mut output: Vec<u8> = Vec::new();
    lsp::run(input.as_bytes(), &mut output).unwrap();
    let messages = responses(&String::from_utf8(output).unwrap());
    // The second publishDiagnostics (after the change) reports E0202.
    let published: Vec<&Json> = messages
        .iter()
        .filter(|message| {
            message.get("method")
                == Some(&Json::String("textDocument/publishDiagnostics".to_owned()))
        })
        .collect();
    assert_eq!(published.len(), 2, "expected two diagnostics notifications");
    let Json::Array(diagnostics) = published[1]
        .get("params")
        .unwrap()
        .get("diagnostics")
        .unwrap()
    else {
        panic!("diagnostics should be an array");
    };
    assert_eq!(
        diagnostics[0].get("code"),
        Some(&Json::String("E0202".to_owned()))
    );
}

#[test]
fn definition_prefers_the_nearest_preceding_declaration() {
    // Lab finding LAB-LIVE-016: shadowing was ignored.
    let uri = "file:///shadow.turch";
    let text = "let x = 1\nprint(x)\nlet x = 2\nprint(x)\n";
    let input = [
        frame(&request(1, "initialize", Json::Object(vec![]))),
        frame(&did_open(uri, text)),
        // Line 1 uses the outer x, line 3 the inner one.
        frame(&position_request(2, "textDocument/definition", uri, 1, 7)),
        frame(&position_request(3, "textDocument/definition", uri, 3, 7)),
        frame(&request(4, "shutdown", Json::Null)),
        frame(&notification("exit", Json::Null)),
    ]
    .concat();
    let mut output: Vec<u8> = Vec::new();
    lsp::run(input.as_bytes(), &mut output).unwrap();
    let messages = responses(&String::from_utf8(output).unwrap());
    let line_of = |message: &Json| {
        let range = message.get("result").unwrap().get("range").unwrap();
        range.get("start").unwrap().get("line").unwrap().clone()
    };
    assert_eq!(line_of(&messages[2]), Json::Int(0), "outer declaration");
    assert_eq!(line_of(&messages[3]), Json::Int(2), "inner declaration");
}

#[test]
fn completion_is_silent_inside_strings_and_comments() {
    // Lab finding LAB-LIVE-031.
    let uri = "file:///context.turch";
    let text = "let s = \"hello world\"\n// a comment here\nlet code = 1\n";
    let input = [
        frame(&request(1, "initialize", Json::Object(vec![]))),
        frame(&did_open(uri, text)),
        // Inside the string (line 0, character 12).
        frame(&position_request(2, "textDocument/completion", uri, 0, 12)),
        // Inside the comment (line 1, character 6).
        frame(&position_request(3, "textDocument/completion", uri, 1, 6)),
        // Ordinary code (line 2, character 10).
        frame(&position_request(4, "textDocument/completion", uri, 2, 10)),
        frame(&request(5, "shutdown", Json::Null)),
        frame(&notification("exit", Json::Null)),
    ]
    .concat();
    let mut output: Vec<u8> = Vec::new();
    lsp::run(input.as_bytes(), &mut output).unwrap();
    let messages = responses(&String::from_utf8(output).unwrap());
    let length = |message: &Json| match message.get("result") {
        Some(Json::Array(items)) => items.len(),
        _ => 0,
    };
    assert_eq!(length(&messages[2]), 0, "inside a string");
    assert_eq!(length(&messages[3]), 0, "inside a comment");
    assert!(length(&messages[4]) > 0, "in code");
}

#[test]
fn definition_resolves_function_calls() {
    // Lab finding LAB-LIVE-027: calls had no definition because the search
    // was textual (` word ` only).
    let uri = "file:///calls.turch";
    let text = "fn add(a: Int, b: Int) -> Int {\n    return a + b\n}\nprint(add(1, 2))\n";
    let input = [
        frame(&request(1, "initialize", Json::Object(vec![]))),
        frame(&did_open(uri, text)),
        // `add` in the call on line 3, character 7.
        frame(&position_request(2, "textDocument/definition", uri, 3, 7)),
        frame(&request(3, "shutdown", Json::Null)),
        frame(&notification("exit", Json::Null)),
    ]
    .concat();
    let mut output: Vec<u8> = Vec::new();
    lsp::run(input.as_bytes(), &mut output).unwrap();
    let messages = responses(&String::from_utf8(output).unwrap());
    let range = messages[2].get("result").unwrap().get("range").unwrap();
    assert_eq!(range.get("start").unwrap().get("line"), Some(&Json::Int(0)));
    assert_eq!(
        range.get("start").unwrap().get("character"),
        Some(&Json::Int(3))
    );
}
