use crate::diagnostics::Diagnostic;
use crate::token::{Span, Token, TokenKind};

/// Convert TURCH source text into tokens.
///
/// Lexing is fail-fast: if a lexical error is found, no partial token stream is
/// returned to the parser.
pub fn lex(source: &str) -> Result<Vec<Token>, Vec<Diagnostic>> {
    let mut lexer = Lexer::new(source);
    // A UTF-8 byte-order mark is common in files saved by Windows editors.
    // Treat it as invisible leading whitespace instead of an invalid character.
    if source.starts_with('\u{feff}') {
        lexer.index = '\u{feff}'.len_utf8();
    }
    lexer.lex()
}

struct Lexer<'a> {
    source: &'a str,
    index: usize,
    tokens: Vec<Token>,
}

impl<'a> Lexer<'a> {
    fn new(source: &'a str) -> Self {
        Self {
            source,
            index: 0,
            tokens: Vec::new(),
        }
    }

    fn lex(mut self) -> Result<Vec<Token>, Vec<Diagnostic>> {
        while let Some(ch) = self.peek() {
            match ch {
                ' ' | '\t' | '\r' | '\n' => {
                    self.advance();
                }
                '/' if self.peek_next() == Some('/') => self.skip_line_comment(),
                '/' if self.peek_next() == Some('*') => {
                    if let Err(diagnostic) = self.skip_block_comment() {
                        return Err(vec![diagnostic]);
                    }
                }
                '"' => match self.lex_string() {
                    Ok(token) => self.tokens.push(token),
                    Err(diagnostic) => return Err(vec![diagnostic]),
                },
                ch if ch.is_ascii_digit() => match self.lex_number() {
                    Ok(token) => self.tokens.push(token),
                    Err(diagnostic) => return Err(vec![diagnostic]),
                },
                ch if is_identifier_start(ch) => self.lex_identifier(),
                _ => match self.lex_symbol() {
                    Ok(token) => self.tokens.push(token),
                    Err(diagnostic) => return Err(vec![diagnostic]),
                },
            }
        }

        self.tokens.push(Token::new(
            TokenKind::Eof,
            Span::new(self.index, self.index),
        ));
        Ok(self.tokens)
    }

    fn peek(&self) -> Option<char> {
        self.source[self.index..].chars().next()
    }

    fn peek_next(&self) -> Option<char> {
        self.peek_at(1)
    }

    fn peek_at(&self, offset: usize) -> Option<char> {
        self.source[self.index..].chars().nth(offset)
    }

    fn advance(&mut self) -> Option<char> {
        let ch = self.peek()?;
        self.index += ch.len_utf8();
        Some(ch)
    }

    fn starts_with(&self, text: &str) -> bool {
        self.source[self.index..].starts_with(text)
    }

    fn skip_line_comment(&mut self) {
        while let Some(ch) = self.peek() {
            if ch == '\n' {
                break;
            }
            self.advance();
        }
    }

    fn skip_block_comment(&mut self) -> Result<(), Diagnostic> {
        let start = self.index;
        self.index += 2;
        let mut depth = 1usize;

        while let Some(ch) = self.peek() {
            if self.starts_with("/*") {
                self.index += 2;
                depth += 1;
            } else if self.starts_with("*/") {
                self.index += 2;
                depth -= 1;
                if depth == 0 {
                    return Ok(());
                }
            } else {
                let _ = ch;
                self.advance();
            }
        }

        Err(Diagnostic::new(
            "E0005",
            "Unterminated block comment",
            Some(Span::new(start, self.index)),
        )
        .with_help("Add a closing `*/`."))
    }

    fn lex_string(&mut self) -> Result<Token, Diagnostic> {
        let start = self.index;
        self.advance(); // opening quote
        let mut value = String::new();

        loop {
            let Some(ch) = self.peek() else {
                return Err(Diagnostic::new(
                    "E0002",
                    "Unterminated string literal",
                    Some(Span::new(start, self.index)),
                )
                .with_help("Add a closing `\"` before the end of the file."));
            };

            match ch {
                '"' => {
                    self.advance();
                    return Ok(Token::new(
                        TokenKind::String(value),
                        Span::new(start, self.index),
                    ));
                }
                '\n' | '\r' => {
                    return Err(Diagnostic::new(
                        "E0002",
                        "Unterminated string literal",
                        Some(Span::new(start, self.index)),
                    )
                    .with_help(
                        "Add a closing `\"` before the end of the line, or write `\\n` for a newline.",
                    ));
                }
                '\\' => {
                    let escape_start = self.index;
                    self.advance();
                    let Some(escaped) = self.advance() else {
                        return Err(Diagnostic::new(
                            "E0002",
                            "Unterminated string literal",
                            Some(Span::new(start, self.index)),
                        )
                        .with_help("Add a closing `\"` before the end of the file."));
                    };
                    match escaped {
                        'n' => value.push('\n'),
                        'r' => value.push('\r'),
                        't' => value.push('\t'),
                        '\\' => value.push('\\'),
                        '"' => value.push('"'),
                        other => {
                            return Err(Diagnostic::new(
                                "E0003",
                                format!("Invalid escape sequence `\\{other}`"),
                                Some(Span::new(escape_start, self.index)),
                            )
                            .with_help(
                                "Supported escapes are `\\n`, `\\r`, `\\t`, `\\\\`, and `\\\"`.",
                            ));
                        }
                    }
                }
                _ => {
                    value.push(ch);
                    self.advance();
                }
            }
        }
    }

    fn lex_number(&mut self) -> Result<Token, Diagnostic> {
        let start = self.index;
        while matches!(self.peek(), Some(ch) if ch.is_ascii_digit()) {
            self.advance();
        }

        let mut is_float = false;
        // A dot after a dot-led number is tuple indexing (`t.0.1`), not a
        // fractional part (Lab finding LAB-LIVE-035).
        let after_dot = matches!(
            self.tokens.last().map(|token| &token.kind),
            Some(TokenKind::Dot)
        );
        if self.peek() == Some('.') && self.peek_next() != Some('.') && !after_dot {
            if !matches!(self.peek_next(), Some(ch) if ch.is_ascii_digit()) {
                return Err(Diagnostic::new(
                    "E0004",
                    "Invalid number literal",
                    Some(Span::new(start, self.index + 1)),
                )
                .with_help("Write at least one digit after the decimal point."));
            }
            is_float = true;
            self.advance(); // dot
            while matches!(self.peek(), Some(ch) if ch.is_ascii_digit()) {
                self.advance();
            }
        }

        // Exponent part (`1e30`, `1.5e-3`): previously a parse error, so
        // accepting it is backward compatible. Skipped after a tuple-index
        // dot (`t.0`) for the same reason as the fractional part above.
        if matches!(self.peek(), Some('e' | 'E')) && !after_dot {
            let mut lookahead = 1;
            if matches!(self.peek_at(lookahead), Some('+' | '-')) {
                lookahead += 1;
            }
            if !matches!(self.peek_at(lookahead), Some(ch) if ch.is_ascii_digit()) {
                return Err(Diagnostic::new(
                    "E0004",
                    "Invalid float literal",
                    Some(Span::new(start, self.index + 1)),
                )
                .with_help("Write at least one digit after the exponent marker."));
            }
            is_float = true;
            self.advance(); // e/E
            if matches!(self.peek(), Some('+' | '-')) {
                self.advance();
            }
            while matches!(self.peek(), Some(ch) if ch.is_ascii_digit()) {
                self.advance();
            }
        }

        let text = &self.source[start..self.index];
        let span = Span::new(start, self.index);
        if is_float {
            let value = text
                .parse::<f64>()
                .map_err(|_| Diagnostic::new("E0004", "Invalid float literal", Some(span)))?;
            Ok(Token::new(TokenKind::Float(value), span))
        } else {
            let value = text.parse::<i64>().map_err(|_| {
                Diagnostic::new(
                    "E0004",
                    "Integer literal is out of range for `Int`",
                    Some(span),
                )
                .with_help("`Int` is a signed 64-bit integer on TURCH 0.2.0-beta.")
            })?;
            Ok(Token::new(TokenKind::Int(value), span))
        }
    }

    fn lex_identifier(&mut self) {
        let start = self.index;
        self.advance();
        while matches!(self.peek(), Some(ch) if is_identifier_continue(ch)) {
            self.advance();
        }

        let text = &self.source[start..self.index];
        let kind = match text {
            "let" => TokenKind::Let,
            "import" => TokenKind::Import,
            "fn" => TokenKind::Fn,
            "return" => TokenKind::Return,
            "if" => TokenKind::If,
            "else" => TokenKind::Else,
            "for" => TokenKind::For,
            "in" => TokenKind::In,
            "while" => TokenKind::While,
            "as" => TokenKind::As,
            "match" => TokenKind::Match,
            "enum" => TokenKind::Enum,
            "break" => TokenKind::Break,
            "continue" => TokenKind::Continue,
            "true" => TokenKind::True,
            "false" => TokenKind::False,
            "struct" => TokenKind::Struct,
            "trait" => TokenKind::Trait,
            "impl" => TokenKind::Impl,
            "self" => TokenKind::SelfKw,
            _ => TokenKind::Identifier(text.to_owned()),
        };
        self.tokens
            .push(Token::new(kind, Span::new(start, self.index)));
    }

    fn lex_symbol(&mut self) -> Result<Token, Diagnostic> {
        let start = self.index;
        let ch = self.advance().expect("lex_symbol called at end of input");
        let kind = match ch {
            '(' => TokenKind::LeftParen,
            ')' => TokenKind::RightParen,
            '[' => TokenKind::LeftBracket,
            ']' => TokenKind::RightBracket,
            '{' => TokenKind::LeftBrace,
            '}' => TokenKind::RightBrace,
            ':' => TokenKind::Colon,
            ',' => TokenKind::Comma,
            ';' => TokenKind::Semicolon,
            '+' => TokenKind::Plus,
            '-' if self.peek() == Some('>') => {
                self.advance();
                TokenKind::Arrow
            }
            '-' => TokenKind::Minus,
            '*' => TokenKind::Star,
            '/' => TokenKind::Slash,
            '%' => TokenKind::Percent,
            '?' => TokenKind::Question,
            '=' if self.peek() == Some('>') => {
                self.advance();
                TokenKind::EqualGreater
            }
            '=' if self.peek() == Some('=') => {
                self.advance();
                TokenKind::EqualEqual
            }
            '=' => TokenKind::Equal,
            '!' if self.peek() == Some('=') => {
                self.advance();
                TokenKind::BangEqual
            }
            '!' => TokenKind::Bang,
            '<' if self.peek() == Some('=') => {
                self.advance();
                TokenKind::LessEqual
            }
            '<' => TokenKind::Less,
            '>' if self.peek() == Some('=') => {
                self.advance();
                TokenKind::GreaterEqual
            }
            '>' => TokenKind::Greater,
            '&' if self.peek() == Some('&') => {
                self.advance();
                TokenKind::AmpAmp
            }
            '|' if self.peek() == Some('|') => {
                self.advance();
                TokenKind::PipePipe
            }
            '.' if self.peek() == Some('.') => {
                self.advance();
                TokenKind::DotDot
            }
            '.' => TokenKind::Dot,
            _ => {
                return Err(Diagnostic::new(
                    "E0001",
                    format!("Invalid character `{ch}`"),
                    Some(Span::new(start, self.index)),
                )
                .with_help(
                    "Remove the character or replace it with valid TURCH syntax. Statements do not use semicolons.",
                ));
            }
        };
        Ok(Token::new(kind, Span::new(start, self.index)))
    }
}

fn is_identifier_start(ch: char) -> bool {
    ch == '_' || ch.is_alphabetic()
}

fn is_identifier_continue(ch: char) -> bool {
    ch == '_' || ch.is_alphanumeric()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(source: &str) -> Vec<TokenKind> {
        lex(source)
            .expect("source should lex")
            .into_iter()
            .map(|token| token.kind)
            .collect()
    }

    #[test]
    fn lexes_literals_and_operators() {
        assert_eq!(
            kinds(r#"let x: Int = 42 + 3 * 2 <= 50 && true"#),
            vec![
                TokenKind::Let,
                TokenKind::Identifier("x".into()),
                TokenKind::Colon,
                TokenKind::Identifier("Int".into()),
                TokenKind::Equal,
                TokenKind::Int(42),
                TokenKind::Plus,
                TokenKind::Int(3),
                TokenKind::Star,
                TokenKind::Int(2),
                TokenKind::LessEqual,
                TokenKind::Int(50),
                TokenKind::AmpAmp,
                TokenKind::True,
                TokenKind::Eof,
            ]
        );
    }

    #[test]
    fn distinguishes_ranges_from_floats() {
        let tokens = lex("1..10 1.5 3").unwrap();
        assert_eq!(tokens[0].kind, TokenKind::Int(1));
        assert_eq!(tokens[1].kind, TokenKind::DotDot);
        assert_eq!(tokens[2].kind, TokenKind::Int(10));
        assert_eq!(tokens[3].kind, TokenKind::Float(1.5));
        assert_eq!(tokens[4].kind, TokenKind::Int(3));
    }

    #[test]
    fn lexes_strings_and_escapes() {
        let tokens = lex(r#""hello\n\"TURCH\"""#).unwrap();
        assert_eq!(tokens[0].kind, TokenKind::String("hello\n\"TURCH\"".into()));
    }

    #[test]
    fn skips_line_and_nested_block_comments() {
        assert_eq!(
            kinds("// line\n/* outer /* inner */ done */ 7"),
            vec![TokenKind::Int(7), TokenKind::Eof]
        );
    }

    #[test]
    fn reports_unterminated_string_with_a_real_span() {
        let diagnostics = lex("print(\"oops)").unwrap_err();
        assert_eq!(diagnostics[0].code, "E0002");
        assert_eq!(diagnostics[0].span, Some(Span::new(6, 12)));
    }

    #[test]
    fn reports_invalid_character() {
        let diagnostics = lex("let x = 1@").unwrap_err();
        assert_eq!(diagnostics[0].code, "E0001");
        assert_eq!(diagnostics[0].span, Some(Span::new(9, 10)));
    }

    #[test]
    fn handles_unicode_identifiers_and_offsets() {
        let tokens = lex("let café = 1").unwrap();
        assert_eq!(tokens[1].kind, TokenKind::Identifier("café".into()));
        assert_eq!(tokens[3].span.start, "let café = ".len());
    }

    #[test]
    fn rejects_integer_overflow() {
        let diagnostics = lex("999999999999999999999999").unwrap_err();
        assert_eq!(diagnostics[0].code, "E0004");
    }
}
