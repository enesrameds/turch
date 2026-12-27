use crate::token::Span;

/// A compiler or runtime diagnostic tied, when possible, to a real source range.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diagnostic {
    pub code: &'static str,
    pub message: String,
    pub span: Option<Span>,
    pub help: Option<String>,
    pub notes: Vec<String>,
    /// Additional locations that explain the diagnostic (for example the
    /// original declaration of a duplicate name).
    pub related: Vec<Related>,
    /// A structured fix: the span to replace and the replacement text.
    pub suggestion: Option<(Span, String)>,
}

/// A secondary location attached to a diagnostic.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Related {
    pub span: Span,
    pub message: String,
}

/// Severity of a diagnostic, derived from its code family.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Severity {
    Error,
    Warning,
}

impl Diagnostic {
    pub fn new(code: &'static str, message: impl Into<String>, span: Option<Span>) -> Self {
        Self {
            code,
            message: message.into(),
            span,
            help: None,
            notes: Vec::new(),
            related: Vec::new(),
            suggestion: None,
        }
    }

    pub fn with_help(mut self, help: impl Into<String>) -> Self {
        self.help = Some(help.into());
        self
    }

    pub fn with_note(mut self, note: impl Into<String>) -> Self {
        self.notes.push(note.into());
        self
    }

    pub fn with_related(mut self, span: Span, message: impl Into<String>) -> Self {
        self.related.push(Related {
            span,
            message: message.into(),
        });
        self
    }

    pub fn with_suggestion(mut self, span: Span, replacement: impl Into<String>) -> Self {
        self.suggestion = Some((span, replacement.into()));
        self
    }

    /// `W`-prefixed codes are warnings; everything else is an error.
    pub fn severity(&self) -> Severity {
        if self.code.starts_with('W') {
            Severity::Warning
        } else {
            Severity::Error
        }
    }

    /// Render the diagnostic in TURCH's stable terminal format.
    ///
    /// Line and column numbers are derived from the supplied source. A
    /// diagnostic without a span never prints a fabricated source location.
    pub fn render(&self, file_name: &str, source: &str) -> String {
        let severity = match self.severity() {
            Severity::Warning => "warning",
            Severity::Error => "error",
        };
        let mut output = format!("{severity}[{}]: {}\n", self.code, self.message);

        if let Some(span) = self.span {
            let location = source_location(source, span.start);
            output.push_str(&format!(
                "  --> {}:{}:{}\n",
                file_name, location.line, location.column
            ));

            if let Some(snippet) = render_snippet(source, span, location) {
                output.push_str(&snippet);
            }
        }

        if let Some(help) = &self.help {
            output.push_str(&format!("   = help: {help}\n"));
        }
        if let Some((span, replacement)) = &self.suggestion {
            let location = source_location(source, span.start);
            output.push_str(&format!(
                "   = suggestion: replace line {} column {} with `{}`\n",
                location.line, location.column, replacement
            ));
        }
        for related in &self.related {
            let location = source_location(source, related.span.start);
            output.push_str(&format!(
                "   = related: {} at {}:{}:{}\n",
                related.message, file_name, location.line, location.column
            ));
        }
        for note in &self.notes {
            output.push_str(&format!("   = note: {note}\n"));
        }

        output
    }
}

#[derive(Clone, Copy, Debug)]
struct SourceLocation {
    line: usize,
    column: usize,
    line_start: usize,
    line_end: usize,
}

fn source_location(source: &str, offset: usize) -> SourceLocation {
    let offset = offset.min(source.len());
    let mut line = 1;
    let mut line_start = 0;

    for (index, ch) in source.char_indices() {
        if index >= offset {
            break;
        }
        if ch == '\n' {
            line += 1;
            line_start = index + 1;
        }
    }

    let line_end = source[line_start..]
        .find('\n')
        .map(|relative| line_start + relative)
        .unwrap_or(source.len());
    let column = source[line_start..offset].chars().count() + 1;

    SourceLocation {
        line,
        column,
        line_start,
        line_end,
    }
}

fn render_snippet(source: &str, span: Span, location: SourceLocation) -> Option<String> {
    if source.is_empty() && location.line == 1 && location.line_start == source.len() {
        return None;
    }

    let line_source = &source[location.line_start..location.line_end];
    let line_source = line_source.strip_suffix('\r').unwrap_or(line_source);
    let line_number = location.line.to_string();
    let gutter_width = line_number.len();

    // Clamp a multi-line span to the first source line for display purposes.
    let span_start = span.start.max(location.line_start).min(location.line_end);
    let span_end = span.end.min(location.line_end).max(span_start);
    let prefix = &source[location.line_start..span_start];
    let highlighted = &source[span_start..span_end];

    let caret_padding = display_column(prefix);
    let caret_width = if highlighted.is_empty() {
        1
    } else {
        highlighted
            .chars()
            .map(|ch| if ch == '\t' { 4 } else { 1 })
            .sum::<usize>()
    };

    let display_line = line_source.replace('\t', "    ");
    let mut output = String::new();
    output.push_str(&format!("{:>gutter_width$} |\n", ""));
    output.push_str(&format!("{} | {}\n", line_number, display_line));
    output.push_str(&format!(
        "{:>gutter_width$} | {}{}\n",
        "",
        " ".repeat(caret_padding),
        "^".repeat(caret_width)
    ));
    Some(output)
}

fn display_column(prefix: &str) -> usize {
    let mut column = 0;
    for ch in prefix.chars() {
        if ch == '\t' {
            column += 4;
        } else {
            column += 1;
        }
    }
    column
}

/// Render every diagnostic followed by a blank line.
pub fn render_all(diagnostics: &[Diagnostic], file_name: &str, source: &str) -> String {
    let mut output = String::new();
    for diagnostic in diagnostics {
        output.push_str(&diagnostic.render(file_name, source));
        output.push('\n');
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_location_and_carets() {
        let source = "let x = 1\nprint(y)\n";
        let diagnostic =
            Diagnostic::new("E0201", "Undefined variable `y`", Some(Span::new(16, 17)))
                .with_help("Declare `y` before using it.");

        let rendered = diagnostic.render("hello.turch", source);
        assert!(rendered.contains("hello.turch:2:7"));
        assert!(rendered.contains("2 | print(y)"));
        assert!(rendered.contains("  |       ^"));
        assert!(rendered.contains("help: Declare `y`"));
    }

    #[test]
    fn computes_unicode_columns_by_character() {
        let source = "let café = 1\nprint(nope)\n";
        let start = source.find("nope").unwrap();
        let diagnostic = Diagnostic::new(
            "E0201",
            "Undefined variable",
            Some(Span::new(start, start + 4)),
        );
        let rendered = diagnostic.render("unicode.turch", source);
        assert!(rendered.contains("unicode.turch:2:7"));
    }

    #[test]
    fn severity_follows_the_code_family() {
        assert_eq!(
            Diagnostic::new("E0201", "error", None).severity(),
            Severity::Error
        );
        assert_eq!(
            Diagnostic::new("W0001", "warning", None).severity(),
            Severity::Warning
        );
        let rendered = Diagnostic::new("W0001", "Unreachable statement", None)
            .render("a.turch", "let x = 1\n");
        assert!(rendered.starts_with("warning[W0001]"));
    }

    #[test]
    fn renders_related_locations_and_suggestions() {
        let source = "let x = 1\nlet x = 2\n";
        let second = source.find("let x = 2").unwrap();
        let diagnostic = Diagnostic::new(
            "E0208",
            "Duplicate variable `x`",
            Some(Span::new(second + 4, second + 5)),
        )
        .with_related(Span::new(4, 5), "first declared here")
        .with_suggestion(Span::new(second + 4, second + 5), "y");
        let rendered = diagnostic.render("dup.turch", source);
        assert!(rendered.contains("related: first declared here at dup.turch:1:5"));
        assert!(rendered.contains("suggestion: replace line 2 column 5 with `y`"));
    }

    #[test]
    fn renders_empty_source_without_a_snippet() {
        let diagnostic = Diagnostic::new("E0102", "Unexpected end of file", Some(Span::new(0, 0)));
        let rendered = diagnostic.render("empty.turch", "");
        assert!(rendered.contains("empty.turch:1:1"));
        assert!(!rendered.contains("|"));
    }
}
