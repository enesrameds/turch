//! Line-oriented host lexical state tracking.
//!
//! This is deliberately **not** a parser for any host language. It tracks the
//! handful of constructs that make marker detection ambiguous on a line that
//! starts with a comment token: block comments and multi-line strings. Anything
//! it does not understand is treated as ordinary code, which is safe for the
//! common case because a marker is only recognized when the first non-whitespace
//! text of a line is a comment opener.
//!
//! Known blind spots (documented in `POLYGLOT_COMPATIBILITY.md`): shell and
//! Ruby heredocs, Rust raw strings, C++ raw strings, and language-specific
//! string forms that this scanner does not model.

/// Approximate lexical family of a host language.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dialect {
    /// `//` line comments, `/* ... */` block comments, single-line `"`/`'` strings.
    CLike,
    /// `CLike` plus JavaScript-style backtick template strings spanning lines.
    JsLike,
    /// `#` line comments, triple-quoted multi-line strings, single-line quotes.
    Python,
    /// `#` line comments and single-line quoted strings (Ruby, shell, YAML, ...).
    HashLike,
    /// `<!-- ... -->` comments and single-line quoted attribute values.
    Html,
    /// No comment or string tracking; markers must be bare directives.
    Plain,
}

/// Lexical state carried from one host line to the next.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ScanState {
    in_block_comment: bool,
    multiline_string: Option<&'static str>,
}

impl ScanState {
    /// True when a comment opener at the start of the next line is real host
    /// syntax rather than text inside a string or block comment.
    pub fn is_normal(&self) -> bool {
        !self.in_block_comment && self.multiline_string.is_none()
    }

    /// Advance the state across one host line.
    pub fn scan_line(&mut self, line: &str, dialect: Dialect) {
        let _ = self.scan_line_with_depth(line, dialect);
    }

    /// Advance the state and return the net bracket depth change for the line.
    ///
    /// Brackets inside strings and comments are not counted. A negative result
    /// means the line closed more brackets than it opened relative to zero;
    /// callers decide whether that is an error for their context.
    pub fn scan_line_with_depth(&mut self, line: &str, dialect: Dialect) -> i32 {
        let bytes: Vec<char> = line.chars().collect();
        let mut index = 0usize;
        let mut depth = 0i32;
        while index < bytes.len() {
            if let Some(delimiter) = self.multiline_string {
                let delimiter: Vec<char> = delimiter.chars().collect();
                if starts_with_chars(&bytes, index, &delimiter) {
                    index += delimiter.len();
                    self.multiline_string = None;
                    continue;
                }
                if bytes[index] == '\\' && dialect == Dialect::JsLike {
                    index += 2;
                    continue;
                }
                index += 1;
                continue;
            }
            if self.in_block_comment {
                let close: &[char] = if dialect == Dialect::Html {
                    &['-', '-', '>']
                } else {
                    &['*', '/']
                };
                if starts_with_chars(&bytes, index, close) {
                    self.in_block_comment = false;
                    index += close.len();
                    continue;
                }
                index += 1;
                continue;
            }

            let ch = bytes[index];
            match ch {
                '(' | '[' | '{' => depth += 1,
                ')' | ']' | '}' => depth -= 1,
                _ => {}
            }
            let next = bytes.get(index + 1).copied();
            match dialect {
                Dialect::CLike | Dialect::JsLike => {
                    if ch == '/' && next == Some('/') {
                        break;
                    }
                    if ch == '/' && next == Some('*') {
                        self.in_block_comment = true;
                        index += 2;
                        continue;
                    }
                    if ch == '"' || ch == '\'' {
                        index = skip_quoted(&bytes, index, ch);
                        continue;
                    }
                    if ch == '`' && dialect == Dialect::JsLike {
                        self.multiline_string = Some("`");
                        index += 1;
                        continue;
                    }
                }
                Dialect::Python => {
                    if ch == '#' {
                        break;
                    }
                    if let Some(quote) = triple_quote(&bytes, index) {
                        self.multiline_string = Some(quote);
                        index += 3;
                        continue;
                    }
                    if ch == '"' || ch == '\'' {
                        index = skip_quoted(&bytes, index, ch);
                        continue;
                    }
                }
                Dialect::HashLike => {
                    if ch == '#' {
                        break;
                    }
                    if ch == '"' || ch == '\'' {
                        index = skip_quoted(&bytes, index, ch);
                        continue;
                    }
                }
                Dialect::Html => {
                    if starts_with_text(&bytes, index, "<!--") {
                        self.in_block_comment = true;
                        index += 4;
                        continue;
                    }
                    if ch == '"' || ch == '\'' {
                        index = skip_quoted(&bytes, index, ch);
                        continue;
                    }
                }
                Dialect::Plain => {}
            }
            index += 1;
        }
        depth
    }
}

fn starts_with_chars(haystack: &[char], at: usize, needle: &[char]) -> bool {
    haystack.len() >= at + needle.len() && haystack[at..at + needle.len()] == *needle
}

fn starts_with_text(haystack: &[char], at: usize, needle: &str) -> bool {
    starts_with_chars(haystack, at, &needle.chars().collect::<Vec<_>>())
}

fn triple_quote(chars: &[char], at: usize) -> Option<&'static str> {
    if starts_with_chars(chars, at, &['"', '"', '"']) {
        Some("\"\"\"")
    } else if starts_with_chars(chars, at, &['\''; 3]) {
        Some("'''")
    } else {
        None
    }
}

/// Skip a single-line quoted string, honoring backslash escapes. Returns the
/// index just past the closing quote, or the end of the line if unterminated.
fn skip_quoted(chars: &[char], at: usize, quote: char) -> usize {
    let mut index = at + 1;
    while index < chars.len() {
        match chars[index] {
            '\\' => index += 2,
            ch if ch == quote => return index + 1,
            _ => index += 1,
        }
    }
    chars.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn block_comment_spans_lines() {
        let mut state = ScanState::default();
        state.scan_line("let x = 1; /* start", Dialect::CLike);
        assert!(!state.is_normal());
        state.scan_line("still a comment", Dialect::CLike);
        assert!(!state.is_normal());
        state.scan_line("end */ let y = 2", Dialect::CLike);
        assert!(state.is_normal());
    }

    #[test]
    fn line_comment_does_not_leak_state() {
        let mut state = ScanState::default();
        state.scan_line("// a comment with an unbalanced \" quote", Dialect::CLike);
        assert!(state.is_normal());
    }

    #[test]
    fn unterminated_single_line_string_ends_at_newline() {
        let mut state = ScanState::default();
        state.scan_line("let s = \"unterminated", Dialect::CLike);
        assert!(state.is_normal());
    }

    #[test]
    fn python_triple_quote_spans_lines() {
        let mut state = ScanState::default();
        state.scan_line("s = \"\"\"start", Dialect::Python);
        assert!(!state.is_normal());
        state.scan_line("// @turch {", Dialect::Python);
        assert!(!state.is_normal());
        state.scan_line("end \"\"\"", Dialect::Python);
        assert!(state.is_normal());
    }

    #[test]
    fn javascript_template_string_spans_lines() {
        let mut state = ScanState::default();
        state.scan_line("const s = `start", Dialect::JsLike);
        assert!(!state.is_normal());
        state.scan_line("// @turch {", Dialect::JsLike);
        assert!(!state.is_normal());
        state.scan_line("end`;", Dialect::JsLike);
        assert!(state.is_normal());
    }

    #[test]
    fn html_comment_spans_lines() {
        let mut state = ScanState::default();
        state.scan_line("<!-- a comment", Dialect::Html);
        assert!(!state.is_normal());
        state.scan_line("-->", Dialect::Html);
        assert!(state.is_normal());
    }
}
