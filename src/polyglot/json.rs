//! Minimal JSON reader and writer for the host bridge protocol.
//!
//! The project has no third-party dependencies, so this module implements the
//! small subset the bridge needs: null, booleans, integers (exact `i64` when
//! written without a fraction or exponent), floats, strings, arrays, and
//! objects. It is not a general-purpose JSON library: duplicate object keys are
//! preserved in order and nesting depth is limited to protect the stack.

use std::fmt::Write as _;

/// Maximum nesting depth accepted by the parser.
pub const MAX_DEPTH: usize = 64;

#[derive(Clone, Debug, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    /// An integer literal, kept exact.
    Int(i64),
    /// A number with a fraction or exponent.
    Float(f64),
    String(String),
    Array(Vec<Json>),
    Object(Vec<(String, Json)>),
}

impl Json {
    pub fn type_name(&self) -> &'static str {
        match self {
            Self::Null => "null",
            Self::Bool(_) => "boolean",
            Self::Int(_) => "integer",
            Self::Float(_) => "number",
            Self::String(_) => "string",
            Self::Array(_) => "array",
            Self::Object(_) => "object",
        }
    }

    pub fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Self::Object(entries) => entries
                .iter()
                .find(|(name, _)| name == key)
                .map(|(_, value)| value),
            _ => None,
        }
    }

    pub fn render(&self) -> String {
        let mut output = String::new();
        self.write(&mut output);
        output
    }

    /// Indented rendering (two spaces), for human-readable output.
    pub fn render_pretty(&self) -> String {
        let mut output = String::new();
        self.write_pretty(&mut output, 0);
        output
    }

    fn write_pretty(&self, output: &mut String, depth: usize) {
        let indent = "  ".repeat(depth);
        let inner = "  ".repeat(depth + 1);
        match self {
            Self::Array(items) if !items.is_empty() => {
                output.push_str("[\n");
                for (index, item) in items.iter().enumerate() {
                    output.push_str(&inner);
                    item.write_pretty(output, depth + 1);
                    if index + 1 < items.len() {
                        output.push(',');
                    }
                    output.push('\n');
                }
                output.push_str(&indent);
                output.push(']');
            }
            Self::Object(entries) if !entries.is_empty() => {
                output.push_str("{\n");
                for (index, (key, value)) in entries.iter().enumerate() {
                    output.push_str(&inner);
                    write_string(output, key);
                    output.push_str(": ");
                    value.write_pretty(output, depth + 1);
                    if index + 1 < entries.len() {
                        output.push(',');
                    }
                    output.push('\n');
                }
                output.push_str(&indent);
                output.push('}');
            }
            other => other.write(output),
        }
    }

    fn write(&self, output: &mut String) {
        match self {
            Self::Null => output.push_str("null"),
            Self::Bool(value) => output.push_str(if *value { "true" } else { "false" }),
            Self::Int(value) => {
                let _ = write!(output, "{value}");
            }
            Self::Float(value) => {
                if value.is_finite() {
                    let text = format!("{value}");
                    output.push_str(&text);
                    // Keep the value a JSON float: `29` would parse back as
                    // an integer and change the TURCH type across the bridge.
                    if !text.contains(['.', 'e', 'E']) {
                        output.push_str(".0");
                    }
                } else {
                    output.push_str("null");
                }
            }
            Self::String(value) => write_string(output, value),
            Self::Array(items) => {
                output.push('[');
                for (index, item) in items.iter().enumerate() {
                    if index > 0 {
                        output.push(',');
                    }
                    item.write(output);
                }
                output.push(']');
            }
            Self::Object(entries) => {
                output.push('{');
                for (index, (key, value)) in entries.iter().enumerate() {
                    if index > 0 {
                        output.push(',');
                    }
                    write_string(output, key);
                    output.push(':');
                    value.write(output);
                }
                output.push('}');
            }
        }
    }
}

fn write_string(output: &mut String, value: &str) {
    output.push('"');
    for ch in value.chars() {
        match ch {
            '"' => output.push_str("\\\""),
            '\\' => output.push_str("\\\\"),
            '\n' => output.push_str("\\n"),
            '\r' => output.push_str("\\r"),
            '\t' => output.push_str("\\t"),
            ch if (ch as u32) < 0x20 => {
                let _ = write!(output, "\\u{:04x}", ch as u32);
            }
            ch => output.push(ch),
        }
    }
    output.push('"');
}

/// Parse one complete JSON document. Trailing non-whitespace is an error.
pub fn parse(text: &str) -> Result<Json, String> {
    let mut parser = Parser {
        chars: text.chars().collect(),
        index: 0,
        depth: 0,
    };
    let value = parser.value()?;
    parser.skip_whitespace();
    if parser.index != parser.chars.len() {
        return Err(format!("Trailing text at offset {}", parser.index));
    }
    Ok(value)
}

struct Parser {
    chars: Vec<char>,
    index: usize,
    depth: usize,
}

impl Parser {
    fn peek(&self) -> Option<char> {
        self.chars.get(self.index).copied()
    }

    fn next(&mut self) -> Option<char> {
        let ch = self.peek()?;
        self.index += 1;
        Some(ch)
    }

    fn skip_whitespace(&mut self) {
        while matches!(self.peek(), Some(' ' | '\t' | '\r' | '\n')) {
            self.index += 1;
        }
    }

    fn expect(&mut self, expected: char) -> Result<(), String> {
        match self.next() {
            Some(ch) if ch == expected => Ok(()),
            Some(ch) => Err(format!("Expected `{expected}`, found `{ch}`")),
            None => Err(format!("Expected `{expected}`, found end of input")),
        }
    }

    fn value(&mut self) -> Result<Json, String> {
        if self.depth >= MAX_DEPTH {
            return Err(format!("JSON nesting exceeds {MAX_DEPTH} levels"));
        }
        self.skip_whitespace();
        match self.peek() {
            Some('{') => self.object(),
            Some('[') => self.array(),
            Some('"') => Ok(Json::String(self.string()?)),
            Some('t') => self.literal("true", Json::Bool(true)),
            Some('f') => self.literal("false", Json::Bool(false)),
            Some('n') => self.literal("null", Json::Null),
            Some(ch) if ch == '-' || ch.is_ascii_digit() => self.number(),
            Some(ch) => Err(format!(
                "Unexpected character `{ch}` at offset {}",
                self.index
            )),
            None => Err("Unexpected end of JSON input".to_owned()),
        }
    }

    fn literal(&mut self, text: &str, value: Json) -> Result<Json, String> {
        for expected in text.chars() {
            self.expect(expected)?;
        }
        Ok(value)
    }

    fn object(&mut self) -> Result<Json, String> {
        self.expect('{')?;
        self.depth += 1;
        let mut entries = Vec::new();
        self.skip_whitespace();
        if self.peek() == Some('}') {
            self.next();
            self.depth -= 1;
            return Ok(Json::Object(entries));
        }
        loop {
            self.skip_whitespace();
            let key = self.string()?;
            self.skip_whitespace();
            self.expect(':')?;
            let value = self.value()?;
            entries.push((key, value));
            self.skip_whitespace();
            match self.next() {
                Some(',') => continue,
                Some('}') => break,
                Some(ch) => return Err(format!("Expected `,` or `}}`, found `{ch}`")),
                None => return Err("Unterminated object".to_owned()),
            }
        }
        self.depth -= 1;
        Ok(Json::Object(entries))
    }

    fn array(&mut self) -> Result<Json, String> {
        self.expect('[')?;
        self.depth += 1;
        let mut items = Vec::new();
        self.skip_whitespace();
        if self.peek() == Some(']') {
            self.next();
            self.depth -= 1;
            return Ok(Json::Array(items));
        }
        loop {
            items.push(self.value()?);
            self.skip_whitespace();
            match self.next() {
                Some(',') => continue,
                Some(']') => break,
                Some(ch) => return Err(format!("Expected `,` or `]`, found `{ch}`")),
                None => return Err("Unterminated array".to_owned()),
            }
        }
        self.depth -= 1;
        Ok(Json::Array(items))
    }

    fn string(&mut self) -> Result<String, String> {
        self.expect('"')?;
        let mut value = String::new();
        loop {
            match self.next() {
                Some('"') => return Ok(value),
                Some('\\') => match self.next() {
                    Some('"') => value.push('"'),
                    Some('\\') => value.push('\\'),
                    Some('/') => value.push('/'),
                    Some('n') => value.push('\n'),
                    Some('r') => value.push('\r'),
                    Some('t') => value.push('\t'),
                    Some('b') => value.push('\u{0008}'),
                    Some('f') => value.push('\u{000c}'),
                    Some('u') => {
                        let mut code = 0u32;
                        for _ in 0..4 {
                            let ch = self
                                .next()
                                .ok_or_else(|| "Truncated \\u escape".to_owned())?;
                            let digit = ch
                                .to_digit(16)
                                .ok_or_else(|| format!("Invalid hex digit `{ch}`"))?;
                            code = code * 16 + digit;
                        }
                        // JSON encodes non-BMP characters as a surrogate pair
                        // (`\ud83d\ude00`); combine it instead of rejecting it.
                        let scalar = if (0xD800..=0xDBFF).contains(&code) {
                            if self.next() != Some('\\') || self.next() != Some('u') {
                                return Err(format!("Unpaired high surrogate \\u{code:04x}"));
                            }
                            let mut low = 0u32;
                            for _ in 0..4 {
                                let ch = self
                                    .next()
                                    .ok_or_else(|| "Truncated \\u escape".to_owned())?;
                                let digit = ch
                                    .to_digit(16)
                                    .ok_or_else(|| format!("Invalid hex digit `{ch}`"))?;
                                low = low * 16 + digit;
                            }
                            if !(0xDC00..=0xDFFF).contains(&low) {
                                return Err(format!("Invalid low surrogate \\u{low:04x}"));
                            }
                            0x10000 + ((code - 0xD800) << 10) + (low - 0xDC00)
                        } else if (0xDC00..=0xDFFF).contains(&code) {
                            return Err(format!("Unpaired low surrogate \\u{code:04x}"));
                        } else {
                            code
                        };
                        value
                            .push(char::from_u32(scalar).ok_or_else(|| {
                                format!("Invalid unicode escape \\u{scalar:04x}")
                            })?);
                    }
                    Some(ch) => return Err(format!("Invalid escape `\\{ch}`")),
                    None => return Err("Unterminated escape".to_owned()),
                },
                Some(ch) => value.push(ch),
                None => return Err("Unterminated string".to_owned()),
            }
        }
    }

    fn number(&mut self) -> Result<Json, String> {
        let start = self.index;
        if self.peek() == Some('-') {
            self.next();
        }
        while matches!(self.peek(), Some(ch) if ch.is_ascii_digit()) {
            self.next();
        }
        let mut is_float = false;
        if self.peek() == Some('.') {
            is_float = true;
            self.next();
            while matches!(self.peek(), Some(ch) if ch.is_ascii_digit()) {
                self.next();
            }
        }
        if matches!(self.peek(), Some('e' | 'E')) {
            is_float = true;
            self.next();
            if matches!(self.peek(), Some('+' | '-')) {
                self.next();
            }
            while matches!(self.peek(), Some(ch) if ch.is_ascii_digit()) {
                self.next();
            }
        }
        let text: String = self.chars[start..self.index].iter().collect();
        if !is_float {
            if let Ok(value) = text.parse::<i64>() {
                return Ok(Json::Int(value));
            }
        }
        text.parse::<f64>()
            .map(Json::Float)
            .map_err(|_| format!("Invalid number `{text}`"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_scalars_and_containers() {
        let text = r#"{"code":"let x = 1","host":{"a":1,"b":[true,null,"s"],"c":1.5}}"#;
        let value = parse(text).unwrap();
        assert_eq!(
            value.get("code"),
            Some(&Json::String("let x = 1".to_owned()))
        );
        assert_eq!(parse(&value.render()).unwrap(), value);
    }

    #[test]
    fn integers_stay_exact() {
        let value = parse("9223372036854775807").unwrap();
        assert_eq!(value, Json::Int(i64::MAX));
    }

    #[test]
    fn floats_are_distinguished_from_integers() {
        assert_eq!(parse("1.0").unwrap(), Json::Float(1.0));
        assert_eq!(parse("1e3").unwrap(), Json::Float(1000.0));
        // Integral floats render with a decimal point so they parse back as
        // floats, not integers.
        assert_eq!(Json::Float(29.0).render(), "29.0");
        assert_eq!(
            parse(&Json::Float(29.0).render()).unwrap(),
            Json::Float(29.0)
        );
    }

    #[test]
    fn rejects_malformed_input() {
        assert!(parse("{").is_err());
        assert!(parse("[1,]").is_err());
        assert!(parse("\"unterminated").is_err());
        assert!(parse("1 2").is_err());
    }

    #[test]
    fn surrogate_pairs_are_combined() {
        // Lab finding LAB-LIVE-005.
        assert_eq!(
            parse("\"\\ud83d\\ude00\"").unwrap(),
            Json::String("😀".to_owned())
        );
        assert!(parse("\"\\ud83d\"").is_err(), "unpaired high surrogate");
        assert!(parse("\"\\ude00\"").is_err(), "unpaired low surrogate");
        assert!(
            parse("\"\\ud83dX\"").is_err(),
            "high surrogate without escape"
        );
    }

    #[test]
    fn escapes_round_trip() {
        let value = Json::String("a\"b\\c\nd\te".to_owned());
        assert_eq!(parse(&value.render()).unwrap(), value);
    }

    #[test]
    fn depth_is_limited() {
        let deep = "[".repeat(MAX_DEPTH + 1);
        assert!(parse(&deep).is_err());
    }
}
