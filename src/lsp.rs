//! Minimal Language Server Protocol prototype.
//!
//! Implements the JSON-RPC framing over stdin/stdout and a small but real
//! subset: `initialize`, `textDocument/didOpen`, `didChange`,
//! `publishDiagnostics`, `hover`, `definition`, `shutdown`, and `exit`.
//! It reuses the existing lexer/parser/checker through `check_source`; there is
//! no separate language implementation.
//!
//! Not implemented: completion, semantic tokens, formatting, incremental
//! sync, rename, references, workspace folders, or any claim of full LSP
//! conformance.

use std::collections::HashMap;
use std::io::{BufRead, Write};

use crate::diagnostics::Diagnostic;
use crate::polyglot::json::{self, Json};

/// Maximum accepted LSP message body (16 MiB).
const MAX_MESSAGE_BYTES: usize = 16 * 1024 * 1024;

/// Run the server until `exit` or end of input.
pub fn run(input: impl BufRead, output: &mut impl Write) -> Result<(), String> {
    let mut documents: HashMap<String, String> = HashMap::new();
    let mut input = input;
    while let Some(message) = read_message(&mut input)? {
        match message.get("method").and_then(as_str) {
            Some("initialize") => {
                respond(
                    output,
                    message.get("id"),
                    Json::Object(vec![(
                        "capabilities".to_owned(),
                        Json::Object(vec![
                            ("textDocumentSync".to_owned(), Json::Int(1)),
                            ("hoverProvider".to_owned(), Json::Bool(true)),
                            ("definitionProvider".to_owned(), Json::Bool(true)),
                            ("documentSymbolProvider".to_owned(), Json::Bool(true)),
                            (
                                "completionProvider".to_owned(),
                                Json::Object(vec![
                                    ("resolveProvider".to_owned(), Json::Bool(false)),
                                    (
                                        "triggerCharacters".to_owned(),
                                        Json::Array(vec![Json::String(".".to_owned())]),
                                    ),
                                ]),
                            ),
                        ]),
                    )]),
                )?;
            }
            Some("initialized") | Some("$/cancelRequest") => {}
            Some("textDocument/didOpen") => {
                if let Some((uri, text)) = document_text(&message) {
                    documents.insert(uri.clone(), text);
                    publish_diagnostics(output, &uri, &documents[&uri])?;
                }
            }
            Some("textDocument/didChange") => {
                if let Some((uri, text)) = document_text(&message) {
                    documents.insert(uri.clone(), text);
                    publish_diagnostics(output, &uri, &documents[&uri])?;
                }
            }
            Some("textDocument/hover") => {
                let result = hover(&message, &documents);
                respond(output, message.get("id"), result)?;
            }
            Some("textDocument/definition") => {
                let result = definition(&message, &documents);
                respond(output, message.get("id"), result)?;
            }
            Some("textDocument/documentSymbol") => {
                let result = document_symbols(&message, &documents);
                respond(output, message.get("id"), result)?;
            }
            Some("textDocument/completion") => {
                let result = completion(&message, &documents);
                respond(output, message.get("id"), result)?;
            }
            Some("shutdown") => respond(output, message.get("id"), Json::Null)?,
            Some("exit") => return Ok(()),
            Some(other) => {
                if message.get("id").is_some() {
                    error_response(output, message.get("id"), -32601, other)?;
                }
            }
            None => {}
        }
    }
    Ok(())
}

fn as_str(value: &Json) -> Option<&str> {
    match value {
        Json::String(text) => Some(text),
        _ => None,
    }
}

fn document_text(message: &Json) -> Option<(String, String)> {
    let params = message.get("params")?;
    let document = params.get("textDocument")?;
    let uri = as_str(document.get("uri")?)?.to_owned();
    // `didOpen` carries `text`; `didChange` sends `contentChanges` (the
    // standard form editors use). We advertise full sync, so the last
    // full-text entry wins.
    let text = match document.get("text").and_then(as_str) {
        Some(text) => text.to_owned(),
        None => {
            let changes = match params.get("contentChanges") {
                Some(Json::Array(changes)) => changes,
                _ => return None,
            };
            let mut text = None;
            for change in changes {
                if change.get("range").is_some() {
                    // Incremental sync is not advertised; refuse rather than
                    // apply a partial change as if it were the whole text.
                    return None;
                }
                if let Some(value) = change.get("text").and_then(as_str) {
                    text = Some(value.to_owned());
                }
            }
            text?
        }
    };
    Some((uri, text))
}

fn position(message: &Json) -> Option<(usize, usize)> {
    let position = message.get("params")?.get("position")?;
    let line = match position.get("line")? {
        Json::Int(line) => *line as usize,
        _ => return None,
    };
    let character = match position.get("character")? {
        Json::Int(character) => *character as usize,
        _ => return None,
    };
    Some((line, character))
}

fn document_uri(message: &Json) -> Option<&str> {
    as_str(message.get("params")?.get("textDocument")?.get("uri")?)
}

/// Byte offset of a UTF-16 LSP position in the text.
fn offset_of(text: &str, line: usize, character: usize) -> Option<usize> {
    let mut current_line = 0usize;
    let mut offset = 0usize;
    for source_line in text.split_inclusive('\n') {
        if current_line == line {
            let mut utf16 = 0usize;
            for (index, ch) in source_line.char_indices() {
                if utf16 >= character {
                    return Some(offset + index);
                }
                utf16 += ch.len_utf16();
            }
            return Some(offset + source_line.len());
        }
        offset += source_line.len();
        current_line += 1;
    }
    None
}

/// LSP (0-based line, UTF-16 character) of a byte offset.
fn position_of(text: &str, offset: usize) -> (usize, usize) {
    let offset = offset.min(text.len());
    let mut line = 0usize;
    let mut line_start = 0usize;
    for (index, ch) in text.char_indices() {
        if index >= offset {
            break;
        }
        if ch == '\n' {
            line += 1;
            line_start = index + 1;
        }
    }
    let character: usize = text[line_start..offset].chars().map(char::len_utf16).sum();
    (line, character)
}

fn publish_diagnostics(output: &mut impl Write, uri: &str, text: &str) -> Result<(), String> {
    let diagnostics = match crate::check_source(text) {
        Ok(()) => Vec::new(),
        Err(diagnostics) => diagnostics,
    };
    let entries = diagnostics
        .iter()
        .map(|diagnostic: &Diagnostic| {
            let (line, character, end_line, end_character) = match diagnostic.span {
                Some(span) => {
                    let (line, character) = position_of(text, span.start);
                    let (end_line, end_character) = position_of(text, span.end);
                    (line, character, end_line, end_character)
                }
                None => (0, 0, 0, 0),
            };
            Json::Object(vec![
                (
                    "range".to_owned(),
                    Json::Object(vec![
                        (
                            "start".to_owned(),
                            Json::Object(vec![
                                ("line".to_owned(), Json::Int(line as i64)),
                                ("character".to_owned(), Json::Int(character as i64)),
                            ]),
                        ),
                        (
                            "end".to_owned(),
                            Json::Object(vec![
                                ("line".to_owned(), Json::Int(end_line as i64)),
                                ("character".to_owned(), Json::Int(end_character as i64)),
                            ]),
                        ),
                    ]),
                ),
                (
                    "severity".to_owned(),
                    Json::Int(1), // error
                ),
                ("source".to_owned(), Json::String("turch".to_owned())),
                ("code".to_owned(), Json::String(diagnostic.code.to_owned())),
                (
                    "message".to_owned(),
                    Json::String(match &diagnostic.help {
                        Some(help) => format!("{} ({help})", diagnostic.message),
                        None => diagnostic.message.clone(),
                    }),
                ),
            ])
        })
        .collect();
    let notification = Json::Object(vec![
        ("jsonrpc".to_owned(), Json::String("2.0".to_owned())),
        (
            "method".to_owned(),
            Json::String("textDocument/publishDiagnostics".to_owned()),
        ),
        (
            "params".to_owned(),
            Json::Object(vec![
                ("uri".to_owned(), Json::String(uri.to_owned())),
                ("diagnostics".to_owned(), Json::Array(entries)),
            ]),
        ),
    ]);
    write_message(output, &notification)
}

/// The identifier (with its byte range) at an LSP position.
fn word_at(text: &str, line: usize, character: usize) -> Option<(String, usize, usize)> {
    let offset = offset_of(text, line, character)?;
    let is_word = |ch: char| ch.is_alphanumeric() || ch == '_';
    let mut start = offset.min(text.len());
    while start > 0 {
        let previous = text[..start].chars().next_back()?;
        if !is_word(previous) {
            break;
        }
        start -= previous.len_utf8();
    }
    let mut end = offset.min(text.len());
    while end < text.len() {
        let next = text[end..].chars().next()?;
        if !is_word(next) {
            break;
        }
        end += next.len_utf8();
    }
    if start == end {
        return None;
    }
    Some((text[start..end].to_owned(), start, end))
}

fn hover(message: &Json, documents: &HashMap<String, String>) -> Json {
    let Some((line, character)) = position(message) else {
        return Json::Null;
    };
    let Some(uri) = document_uri(message) else {
        return Json::Null;
    };
    let Some(text) = documents.get(uri) else {
        return Json::Null;
    };
    let Some((word, _, _)) = word_at(text, line, character) else {
        return Json::Null;
    };
    let declared = declaration_kind(text, &word)
        .map(|kind| format!("TURCH `{kind} {word}`"))
        .unwrap_or_else(|| format!("TURCH identifier `{word}`"));
    Json::Object(vec![
        (
            "contents".to_owned(),
            Json::Object(vec![
                ("kind".to_owned(), Json::String("plaintext".to_owned())),
                ("value".to_owned(), Json::String(declared)),
            ]),
        ),
        ("range".to_owned(), range_of(text, line, character, &word)),
    ])
}

fn definition(message: &Json, documents: &HashMap<String, String>) -> Json {
    let Some((line, character)) = position(message) else {
        return Json::Null;
    };
    let Some(uri) = document_uri(message) else {
        return Json::Null;
    };
    let Some(text) = documents.get(uri) else {
        return Json::Null;
    };
    let Some((word, _, _)) = word_at(text, line, character) else {
        return Json::Null;
    };
    let cursor = offset_of(text, line, character).unwrap_or(text.len());
    let declaration = format!(" {word} ");
    let mut offset = 0usize;
    let mut found: Option<usize> = None;
    for source_line in text.split_inclusive('\n') {
        if let Some(index) = source_line.find(&declaration) {
            let start = offset + index + 1;
            if start < cursor {
                // Keep the nearest preceding declaration: an inner `let`
                // shadows an outer one (Lab finding LAB-LIVE-016).
                found = Some(start);
            } else {
                break;
            }
        }
        offset += source_line.len();
    }
    // No variable declaration before the cursor: fall back to a named
    // declaration anywhere in the file (function calls, types).
    let found = found.or_else(|| {
        let pattern = format!("fn {word}(");
        text.find(&pattern).map(|index| index + 3)
    });
    let Some(start) = found else {
        return Json::Null;
    };
    let (start_line, start_character) = position_of(text, start);
    let (end_line, end_character) = position_of(text, start + word.len());
    Json::Object(vec![
        ("uri".to_owned(), Json::String(uri.to_owned())),
        (
            "range".to_owned(),
            Json::Object(vec![
                (
                    "start".to_owned(),
                    Json::Object(vec![
                        ("line".to_owned(), Json::Int(start_line as i64)),
                        ("character".to_owned(), Json::Int(start_character as i64)),
                    ]),
                ),
                (
                    "end".to_owned(),
                    Json::Object(vec![
                        ("line".to_owned(), Json::Int(end_line as i64)),
                        ("character".to_owned(), Json::Int(end_character as i64)),
                    ]),
                ),
            ]),
        ),
    ])
}

/// True when `offset` is ordinary code, not inside a string or a comment.
fn position_is_code(text: &str, offset: usize) -> bool {
    for comment in crate::pretty::scan_comments(text) {
        if comment.span.start <= offset && offset <= comment.span.end {
            return false;
        }
    }
    if let Ok(tokens) = crate::lexer::lex(text) {
        for token in tokens {
            if matches!(token.kind, crate::token::TokenKind::String(_))
                && token.span.start < offset
                && offset < token.span.end
            {
                return false;
            }
        }
    }
    true
}

/// LSP symbol kind numbers used by this prototype.
const KIND_VARIABLE: i64 = 13;
const KIND_FUNCTION: i64 = 12;
const KIND_ENUM: i64 = 10;
const KIND_TRAIT: i64 = 11;
const KIND_STRUCT: i64 = 23;

/// `textDocument/documentSymbol`: top-level declarations of the document.
fn document_symbols(message: &Json, documents: &HashMap<String, String>) -> Json {
    let Some(uri) = document_uri(message) else {
        return Json::Array(Vec::new());
    };
    let Some(text) = documents.get(uri) else {
        return Json::Array(Vec::new());
    };
    let Ok(tokens) = crate::lexer::lex(text) else {
        return Json::Array(Vec::new());
    };
    let Ok(program) = crate::parser::parse(&tokens) else {
        return Json::Array(Vec::new());
    };
    let mut symbols = Vec::new();
    for item in &program.items {
        let (name, span, kind) = match item {
            crate::ast::Item::Function(function) => {
                (&function.name, function.name_span, KIND_FUNCTION)
            }
            crate::ast::Item::Struct(declaration) => {
                (&declaration.name, declaration.name_span, KIND_STRUCT)
            }
            crate::ast::Item::Enum(declaration) => {
                (&declaration.name, declaration.name_span, KIND_ENUM)
            }
            crate::ast::Item::Trait(declaration) => {
                (&declaration.name, declaration.name_span, KIND_TRAIT)
            }
            crate::ast::Item::Statement(crate::ast::Stmt::Let {
                name, name_span, ..
            }) => (name, *name_span, KIND_VARIABLE),
            _ => continue,
        };
        let (line, character) = position_of(text, span.start);
        let (end_line, end_character) = position_of(text, span.end);
        symbols.push(Json::Object(vec![
            ("name".to_owned(), Json::String(name.clone())),
            ("kind".to_owned(), Json::Int(kind)),
            (
                "range".to_owned(),
                Json::Object(vec![
                    (
                        "start".to_owned(),
                        Json::Object(vec![
                            ("line".to_owned(), Json::Int(line as i64)),
                            ("character".to_owned(), Json::Int(character as i64)),
                        ]),
                    ),
                    (
                        "end".to_owned(),
                        Json::Object(vec![
                            ("line".to_owned(), Json::Int(end_line as i64)),
                            ("character".to_owned(), Json::Int(end_character as i64)),
                        ]),
                    ),
                ]),
            ),
        ]));
    }
    Json::Array(symbols)
}

const KEYWORDS: &[&str] = &[
    "let", "fn", "if", "else", "for", "in", "while", "break", "continue", "return", "struct",
    "enum", "match", "import", "as", "trait", "impl", "self", "true", "false",
];

/// `textDocument/completion`: keywords plus identifiers already in the
/// document. No semantic resolution yet.
fn completion(message: &Json, documents: &HashMap<String, String>) -> Json {
    let Some(uri) = document_uri(message) else {
        return Json::Array(Vec::new());
    };
    let Some(text) = documents.get(uri) else {
        return Json::Array(Vec::new());
    };
    // No code completions inside strings or comments (Lab finding
    // LAB-LIVE-031).
    if let Some((line, character)) = position(message) {
        if let Some(offset) = offset_of(text, line, character) {
            if !position_is_code(text, offset) {
                return Json::Array(Vec::new());
            }
        }
    }
    let mut labels: Vec<&str> = KEYWORDS.to_vec();
    for word in text.split(|ch: char| !(ch.is_alphanumeric() || ch == '_')) {
        if !word.is_empty() && !labels.contains(&word) {
            labels.push(word);
        }
    }
    labels.sort_unstable();
    Json::Array(
        labels
            .into_iter()
            .map(|label| {
                let kind = if KEYWORDS.contains(&label) { 14 } else { 6 };
                Json::Object(vec![
                    ("label".to_owned(), Json::String(label.to_owned())),
                    ("kind".to_owned(), Json::Int(kind)),
                ])
            })
            .collect(),
    )
}

fn declaration_kind(text: &str, word: &str) -> Option<&'static str> {
    for (keyword, kind) in [
        ("fn", "function"),
        ("let", "variable"),
        ("struct", "structure"),
        ("enum", "enum"),
        ("trait", "trait"),
    ] {
        if text.contains(&format!("{keyword} {word}")) {
            return Some(kind);
        }
    }
    None
}

fn range_of(text: &str, line: usize, character: usize, word: &str) -> Json {
    let start = offset_of(text, line, character)
        .and_then(|offset| {
            let mut start = offset.min(text.len());
            while start > 0 {
                let previous = text[..start].chars().next_back()?;
                if !(previous.is_alphanumeric() || previous == '_') {
                    break;
                }
                start -= previous.len_utf8();
            }
            Some(start)
        })
        .unwrap_or(0);
    let (start_line, start_character) = position_of(text, start);
    let (end_line, end_character) = position_of(text, start + word.len());
    Json::Object(vec![
        (
            "start".to_owned(),
            Json::Object(vec![
                ("line".to_owned(), Json::Int(start_line as i64)),
                ("character".to_owned(), Json::Int(start_character as i64)),
            ]),
        ),
        (
            "end".to_owned(),
            Json::Object(vec![
                ("line".to_owned(), Json::Int(end_line as i64)),
                ("character".to_owned(), Json::Int(end_character as i64)),
            ]),
        ),
    ])
}

fn respond(output: &mut impl Write, id: Option<&Json>, result: Json) -> Result<(), String> {
    let response = Json::Object(vec![
        ("jsonrpc".to_owned(), Json::String("2.0".to_owned())),
        ("id".to_owned(), id.cloned().unwrap_or(Json::Null)),
        ("result".to_owned(), result),
    ]);
    write_message(output, &response)
}

fn error_response(
    output: &mut impl Write,
    id: Option<&Json>,
    code: i64,
    method: &str,
) -> Result<(), String> {
    let response = Json::Object(vec![
        ("jsonrpc".to_owned(), Json::String("2.0".to_owned())),
        ("id".to_owned(), id.cloned().unwrap_or(Json::Null)),
        (
            "error".to_owned(),
            Json::Object(vec![
                ("code".to_owned(), Json::Int(code)),
                (
                    "message".to_owned(),
                    Json::String(format!("Method `{method}` is not supported")),
                ),
            ]),
        ),
    ]);
    write_message(output, &response)
}

fn write_message(output: &mut impl Write, message: &Json) -> Result<(), String> {
    let body = message.render();
    write!(output, "Content-Length: {}\r\n\r\n{body}", body.len())
        .map_err(|error| format!("Cannot write LSP message: {error}"))?;
    output
        .flush()
        .map_err(|error| format!("Cannot flush LSP message: {error}"))
}

fn read_message(input: &mut impl BufRead) -> Result<Option<Json>, String> {
    let mut length: Option<usize> = None;
    loop {
        let mut line = String::new();
        let read = input
            .read_line(&mut line)
            .map_err(|error| format!("Cannot read LSP header: {error}"))?;
        if read == 0 {
            return Ok(None);
        }
        let line = line.trim_end_matches(['\r', '\n']);
        if line.is_empty() {
            break;
        }
        // Header names are case-insensitive and may have spaces around the
        // colon (some clients send `content-length : N`).
        if let Some((name, value)) = line.split_once(':') {
            if name.trim().eq_ignore_ascii_case("content-length") {
                length = Some(
                    value
                        .trim()
                        .parse()
                        .map_err(|_| "Invalid Content-Length".to_owned())?,
                );
            }
        }
    }
    let length = length.ok_or_else(|| "Missing Content-Length header".to_owned())?;
    // A hostile or buggy client must not be able to make the server allocate
    // an arbitrary amount from a header (Lab finding LAB50-012).
    if length > MAX_MESSAGE_BYTES {
        return Err(format!(
            "LSP message of {length} bytes exceeds the {MAX_MESSAGE_BYTES}-byte limit"
        ));
    }
    let mut body = vec![0u8; length];
    input
        .read_exact(&mut body)
        .map_err(|error| format!("Truncated LSP body: {error}"))?;
    let text = String::from_utf8(body).map_err(|_| "LSP body is not UTF-8".to_owned())?;
    let message = json::parse(&text).map_err(|reason| format!("Invalid LSP JSON: {reason}"))?;
    Ok(Some(message))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn positions_are_utf16_and_zero_based() {
        let text = "let x = 1\nlet y = \"✓\"\n";
        assert_eq!(position_of(text, 0), (0, 0));
        assert_eq!(position_of(text, 4), (0, 4));
        assert_eq!(position_of(text, 10), (1, 0));
        // The check mark is one UTF-16 code unit (two UTF-8 bytes).
        let check = text.find('✓').unwrap();
        assert_eq!(position_of(text, check), (1, 9));
        assert_eq!(offset_of(text, 1, 9), Some(check));
    }
}
