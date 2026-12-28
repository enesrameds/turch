//! Lexer regression tests: tokens, Unicode, escapes, numbers, strings,
//! comments, and source positions.

use turch::lexer::lex;
use turch::token::TokenKind;

fn kinds(source: &str) -> Vec<TokenKind> {
    lex(source)
        .expect("source should lex")
        .into_iter()
        .map(|token| token.kind)
        .filter(|kind| !matches!(kind, TokenKind::Eof))
        .collect()
}

fn first_code(source: &str) -> &'static str {
    lex(source)
        .err()
        .and_then(|diagnostics| diagnostics.first().map(|d| d.code))
        .unwrap_or("OK")
}

#[test]
fn keywords_and_prefix_identifiers() {
    let tokens = kinds("let iff = 1\nlet fnord = 2\n");
    assert!(tokens.contains(&TokenKind::Let));
    assert!(tokens.contains(&TokenKind::Identifier("iff".to_owned())));
    assert!(tokens.contains(&TokenKind::Identifier("fnord".to_owned())));
}

#[test]
fn numeric_literals() {
    assert_eq!(
        kinds("007 42 2.5 0..3"),
        vec![
            TokenKind::Int(7),
            TokenKind::Int(42),
            TokenKind::Float(2.5),
            TokenKind::Int(0),
            TokenKind::DotDot,
            TokenKind::Int(3),
        ]
    );
}

#[test]
fn invalid_numeric_literals() {
    assert_eq!(first_code("1."), "E0004");
    assert_eq!(first_code("9223372036854775808"), "E0004");
    assert_eq!(first_code("1.foo"), "E0004");
}

#[test]
fn float_exponent_literals() {
    // Phase 34: exponent notation (`1e30`, `1.5e-3`) was a parse error;
    // accepting it is backward compatible.
    assert_eq!(
        kinds("1e30 1.5e-3 2E+2 0.5e0"),
        vec![
            TokenKind::Float(1e30),
            TokenKind::Float(0.0015),
            TokenKind::Float(200.0),
            TokenKind::Float(0.5),
        ]
    );
    // Malformed exponents and non-finite results are lexical errors.
    assert_eq!(first_code("1e"), "E0004");
    assert_eq!(first_code("1e+"), "E0004");
    assert_eq!(first_code("1.5e"), "E0004");
    // Out-of-range magnitudes follow the existing float-literal semantics
    // (parse to infinity; consumers such as json.stringify reject them).
    assert_eq!(kinds("1e999"), vec![TokenKind::Float(f64::INFINITY)]);
    // Tuple indexing after a dot is unaffected by the exponent rule.
    assert_eq!(
        kinds("t.0"),
        vec![
            TokenKind::Identifier("t".to_owned()),
            TokenKind::Dot,
            TokenKind::Int(0),
        ]
    );
    // Ranges still lex as Int DotDot Int.
    assert_eq!(
        kinds("1..3"),
        vec![TokenKind::Int(1), TokenKind::DotDot, TokenKind::Int(3)]
    );
}

#[test]
fn string_escapes() {
    assert_eq!(
        kinds(r#""a\nb\tc\\d\"e""#),
        vec![TokenKind::String("a\nb\tc\\d\"e".to_owned())]
    );
    assert_eq!(kinds("\"\""), vec![TokenKind::String(String::new())]);
    assert_eq!(first_code(r#""\q""#), "E0003");
    assert_eq!(first_code("\"unterminated"), "E0002");
}

#[test]
fn unicode_strings_and_identifiers() {
    assert_eq!(
        kinds("\"merhaba dünya ✓\""),
        vec![TokenKind::String("merhaba dünya ✓".to_owned())]
    );
    let tokens = lex("let café = 1\n").unwrap();
    assert_eq!(tokens[1].kind, TokenKind::Identifier("café".to_owned()));
    // The identifier span covers all bytes of the multibyte name.
    assert_eq!(tokens[1].span.end - tokens[1].span.start, "café".len());
}

#[test]
fn decomposed_identifiers_are_rejected_today() {
    // `e` + U+0301 (combining acute) - a documented Unicode limitation:
    // combining marks are not identifier characters.
    assert_eq!(first_code("let cafe\u{0301} = 1\n"), "E0001");
}

#[test]
fn emoji_is_not_an_identifier() {
    assert_eq!(first_code("let 😀 = 1\n"), "E0001");
}

#[test]
fn comments_nest_and_must_terminate() {
    assert_eq!(kinds("/* a /* b */ c */ 1"), vec![TokenKind::Int(1)]);
    assert_eq!(first_code("/* a"), "E0005");
    assert_eq!(kinds("// line comment\n1"), vec![TokenKind::Int(1)]);
}

#[test]
fn invalid_characters_report_e0001() {
    assert_eq!(first_code("@"), "E0001");
    assert_eq!(first_code("#"), "E0001");
}

#[test]
fn crlf_and_lf_are_equivalent() {
    assert_eq!(kinds("1\r\n2\r\n"), kinds("1\n2\n"));
    assert_eq!(kinds("1\r2"), vec![TokenKind::Int(1), TokenKind::Int(2)]);
}

#[test]
fn source_positions_are_byte_offsets() {
    let tokens = lex("let x = 1\nlet y = 2\n").unwrap();
    let second = tokens
        .iter()
        .find(|token| matches!(&token.kind, TokenKind::Identifier(name) if name == "y"))
        .unwrap();
    assert_eq!(second.span.start, 14);
    assert_eq!(second.span.end, 15);
}

#[test]
fn leading_bom_is_ignored() {
    let tokens = lex("\u{feff}let x = 1\n").unwrap();
    assert_eq!(tokens[0].kind, TokenKind::Let);
}
