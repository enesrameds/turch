//! Mixed-syntax analysis inside one TURCH block.
//!
//! A block may interleave TURCH statements with host-language statements. The
//! analyzer segments the block by delimiters and classifies each complete
//! segment deterministically:
//!
//! 1. A segment that parses as TURCH is TURCH.
//! 2. A segment that starts with a host-only keyword is host syntax.
//! 3. A segment that starts with a TURCH-only keyword and does not parse is
//!    treated as an incomplete TURCH statement and joined with the next lines.
//! 4. A segment containing a host-only token (`=>`, `?.`, `===`, ...) is host.
//! 5. A remaining segment ending with `;` is host.
//! 6. Anything else is ambiguous and reported as `E0508`.
//!
//! Host segments are preserved byte-for-byte and are never executed by TURCH.
//! They are validated only for balanced delimiters.

use std::ops::Range;

use crate::diagnostics::Diagnostic;
use crate::token::Span;

use super::extractor::{BlockAnnotation, ExtractedBlock, PolyglotSource};
use super::markers::Language;
use super::scanner::ScanState;

/// Which language owns a mixed segment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ownership {
    Turch,
    Host,
}

impl Ownership {
    pub fn label(self) -> &'static str {
        match self {
            Self::Turch => "TURCH",
            Self::Host => "HOST",
        }
    }
}

/// One contiguous classified region of a block (always whole host lines).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MixedNode {
    pub language: Ownership,
    pub lines: Vec<Range<usize>>,
}

impl MixedNode {
    pub fn host_range(&self) -> Range<usize> {
        let start = self.lines.first().map(|line| line.start).unwrap_or(0);
        let end = self.lines.last().map(|line| line.end).unwrap_or(start);
        start..end
    }
}

/// Classification of one block.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MixedBlock {
    pub block_index: usize,
    pub nodes: Vec<MixedNode>,
}

impl MixedBlock {
    pub fn turch_lines(&self) -> impl Iterator<Item = &Range<usize>> {
        self.nodes
            .iter()
            .filter(|node| node.language == Ownership::Turch)
            .flat_map(|node| node.lines.iter())
    }

    pub fn host_lines(&self) -> impl Iterator<Item = &Range<usize>> {
        self.nodes
            .iter()
            .filter(|node| node.language == Ownership::Host)
            .flat_map(|node| node.lines.iter())
    }
}

/// Longest run of lines that may stay pending before classification gives up.
const MAX_PENDING_LINES: usize = 200;

/// Classify every block of an already processed host file.
pub fn analyze(
    processed: &PolyglotSource,
    host_source: &str,
    language: &Language,
) -> Result<Vec<MixedBlock>, Vec<Diagnostic>> {
    let mut blocks = Vec::new();
    let mut diagnostics = Vec::new();
    for block in &processed.blocks {
        let annotations: Vec<&BlockAnnotation> = processed
            .annotations
            .iter()
            .filter(|annotation| annotation.block_index == block.index)
            .collect();
        match analyze_block(block, &annotations, host_source, language) {
            Ok(mixed) => blocks.push(mixed),
            Err(errors) => diagnostics.extend(errors),
        }
    }
    if diagnostics.is_empty() {
        Ok(blocks)
    } else {
        Err(diagnostics)
    }
}

fn analyze_block(
    block: &ExtractedBlock,
    annotations: &[&BlockAnnotation],
    host_source: &str,
    language: &Language,
) -> Result<MixedBlock, Vec<Diagnostic>> {
    let mut nodes: Vec<MixedNode> = Vec::new();
    let mut diagnostics: Vec<Diagnostic> = Vec::new();
    let mut pending: Vec<Range<usize>> = Vec::new();
    let mut forced: Option<Ownership> = None;
    let mut state = ScanState::default();
    let mut depth = 0i32;
    let mut annotation_index = 0usize;

    let flush =
        |ownership: Ownership, pending: &mut Vec<Range<usize>>, nodes: &mut Vec<MixedNode>| {
            if pending.is_empty() {
                return;
            }
            let lines = std::mem::take(pending);
            match nodes.last_mut() {
                Some(last) if last.language == ownership => last.lines.extend(lines),
                _ => nodes.push(MixedNode {
                    language: ownership,
                    lines,
                }),
            }
        };

    for line in &block.lines {
        // Annotations are not part of block.lines; they sit between them.
        while annotation_index < annotations.len()
            && annotations[annotation_index].line.start < line.start
        {
            forced = Some(annotations[annotation_index].ownership);
            annotation_index += 1;
        }

        let text = &host_source[line.clone()];
        pending.push(line.clone());
        depth += state.scan_line_with_depth(text, language.dialect);

        if depth < 0 {
            diagnostics.push(
                Diagnostic::new(
                    "E0508",
                    "Unbalanced closing delimiter in a mixed block",
                    Some(Span::new(line.start, line.end)),
                )
                .with_help("Check the parentheses, brackets, and braces before this line."),
            );
            pending.clear();
            depth = 0;
            state = ScanState::default();
            continue;
        }
        if depth > 0 {
            continue;
        }

        let joined = pending
            .iter()
            .map(|range| &host_source[range.clone()])
            .collect::<String>();
        if joined.trim().is_empty() {
            // Blank lines stay pending so they remain line-aligned with the
            // following statement.
            continue;
        }
        match classify(&joined, forced, language) {
            Verdict::Turch => flush(Ownership::Turch, &mut pending, &mut nodes),
            Verdict::Host => flush(Ownership::Host, &mut pending, &mut nodes),
            Verdict::Incomplete => {}
            Verdict::Ambiguous => {
                let start = pending
                    .first()
                    .map(|range| range.start)
                    .unwrap_or(line.start);
                diagnostics.push(
                    Diagnostic::new(
                        "E0508",
                        "Cannot classify this segment as TURCH or host syntax",
                        Some(Span::new(start, line.end)),
                    )
                    .with_help(
                        "Write it in unambiguous TURCH, or mark the next segment with `// @host`.",
                    ),
                );
                pending.clear();
            }
        }
        forced = None;

        if pending.len() > MAX_PENDING_LINES {
            diagnostics.push(
                Diagnostic::new(
                    "E0508",
                    "Mixed segment is too long to classify",
                    Some(Span::new(line.start, line.end)),
                )
                .with_help("Close the statement or mark it with `// @host`."),
            );
            pending.clear();
            depth = 0;
            state = ScanState::default();
        }
    }

    let pending_text: String = pending
        .iter()
        .map(|range| &host_source[range.clone()])
        .collect();
    if !pending_text.trim().is_empty() {
        let start = pending.first().map(|range| range.start).unwrap_or(0);
        let end = pending.last().map(|range| range.end).unwrap_or(start);
        diagnostics.push(
            Diagnostic::new(
                "E0508",
                "Unterminated mixed segment at the end of the block",
                Some(Span::new(start, end)),
            )
            .with_help("The statement is incomplete TURCH or unclosed host syntax."),
        );
    }

    if diagnostics.is_empty() {
        Ok(MixedBlock {
            block_index: block.index,
            nodes,
        })
    } else {
        Err(diagnostics)
    }
}

enum Verdict {
    Turch,
    Host,
    Incomplete,
    Ambiguous,
}

/// Keywords that never start a TURCH statement but commonly start host ones.
const HOST_KEYWORDS: &[&str] = &[
    "const",
    "var",
    "function",
    "class",
    "interface",
    "async",
    "await",
    "throw",
    "try",
    "catch",
    "finally",
    "switch",
    "case",
    "public",
    "private",
    "protected",
    "static",
    "package",
    "namespace",
    "def",
    "elif",
    "lambda",
    "global",
    "nonlocal",
    "assert",
    "del",
    "raise",
    "yield",
    "extern",
    "typedef",
    "template",
    "inline",
    "volatile",
];

/// Keywords that can start a TURCH statement. A segment starting with one of
/// these that does not parse is treated as incomplete, not as host code.
const TURCH_KEYWORDS: &[&str] = &[
    "let", "if", "else", "for", "while", "loop", "return", "break", "continue", "fn", "struct",
    "enum", "import", "print", "match", "true", "false",
];

/// Token sequences that do not exist in TURCH but are common in host languages.
const HOST_TOKENS: &[&str] = &["=>", "?.", "===", "!==", "::", "...", "->*"];

fn classify(text: &str, forced: Option<Ownership>, language: &Language) -> Verdict {
    if let Some(ownership) = forced {
        return match ownership {
            Ownership::Turch => Verdict::Turch,
            Ownership::Host => Verdict::Host,
        };
    }

    let stripped = strip_trailing_semicolon(text);
    if parses_as_turch(stripped) {
        return Verdict::Turch;
    }

    let first = first_word(text);
    if HOST_KEYWORDS.contains(&first) {
        return Verdict::Host;
    }
    if TURCH_KEYWORDS.contains(&first) {
        return Verdict::Incomplete;
    }
    if HOST_TOKENS
        .iter()
        .any(|token| contains_outside_strings(text, token, language))
    {
        return Verdict::Host;
    }
    if text.trim_end().ends_with(';') {
        return Verdict::Host;
    }
    Verdict::Ambiguous
}

fn parses_as_turch(text: &str) -> bool {
    let Ok(tokens) = crate::lexer::lex(text) else {
        return false;
    };
    let Ok(program) = crate::parser::parse(&tokens) else {
        return false;
    };
    // A bare sequence of identifiers parses as several expression statements.
    // Treat only a single statement or declaration as a confident TURCH match.
    program.items.len() == 1 && program.modules.is_empty() && program.stdlib.is_empty()
}

fn strip_trailing_semicolon(text: &str) -> &str {
    let trimmed = text.trim_end();
    match trimmed.strip_suffix(';') {
        Some(rest) => rest.trim_end(),
        None => trimmed,
    }
}

fn first_word(text: &str) -> &str {
    text.split(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '_'))
        .find(|word| !word.is_empty())
        .unwrap_or("")
}

/// Conservative check for a token outside quoted strings and line comments.
fn contains_outside_strings(text: &str, needle: &str, language: &Language) -> bool {
    let mut state = ScanState::default();
    let mut visible = String::new();
    for line in text.split_inclusive('\n') {
        if state.is_normal() {
            visible.push_str(visible_text(line, language));
        }
        state.scan_line(line, language.dialect);
    }
    visible.contains(needle)
}

/// Text of a line up to the first comment or string opener.
fn visible_text<'a>(line: &'a str, language: &Language) -> &'a str {
    use super::markers::CommentSyntax;
    let cut = match &language.config.comment {
        CommentSyntax::Line { prefix } => line.find(prefix.as_str()),
        CommentSyntax::Block { open, .. } => line.find(open.as_str()),
        CommentSyntax::Bare => None,
    };
    match cut {
        Some(index) => &line[..index],
        None => line,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::polyglot::process;

    fn analyze_source(source: &str, name: &str) -> Result<Vec<MixedBlock>, Vec<Diagnostic>> {
        let language = Language::preset(name).unwrap();
        let processed = process(source, &language).unwrap();
        analyze(&processed, source, &language)
    }

    #[test]
    fn turch_and_host_segments_are_separated() {
        let source = "// @turch\nlet x = 10;\nconst y = 20;\nlet z = x + y;\n// @endturch\n";
        let blocks = analyze_source(source, "javascript").unwrap();
        let ownership: Vec<Ownership> = blocks[0].nodes.iter().map(|node| node.language).collect();
        assert_eq!(
            ownership,
            vec![Ownership::Turch, Ownership::Host, Ownership::Turch]
        );
    }

    #[test]
    fn host_keyword_wins_over_shared_let() {
        let source = "// @turch\nconst values = [1, 2, 3].map(n => n * 2);\n// @endturch\n";
        let blocks = analyze_source(source, "javascript").unwrap();
        assert_eq!(blocks[0].nodes[0].language, Ownership::Host);
    }

    #[test]
    fn turch_wins_when_syntax_parses() {
        let source = "// @turch\nlet x = 1\nprint(x)\n// @endturch\n";
        let blocks = analyze_source(source, "javascript").unwrap();
        assert_eq!(blocks[0].nodes.len(), 1);
        assert_eq!(blocks[0].nodes[0].language, Ownership::Turch);
        assert_eq!(blocks[0].nodes[0].lines.len(), 2);
    }

    #[test]
    fn explicit_host_annotation_overrides_classification() {
        let source = "// @turch\n// @host\nprint(x)\n// @endturch\n";
        let blocks = analyze_source(source, "javascript").unwrap();
        assert_eq!(blocks[0].nodes[0].language, Ownership::Host);
    }

    #[test]
    fn ambiguous_segment_is_e0508() {
        let source = "// @turch\nfoo bar baz\n// @endturch\n";
        let errors = analyze_source(source, "javascript").unwrap_err();
        assert_eq!(errors[0].code, "E0508");
    }

    #[test]
    fn unbalanced_closing_delimiter_is_e0508() {
        let source = "// @turch\nlet x = 1)\n// @endturch\n";
        let errors = analyze_source(source, "javascript").unwrap_err();
        assert_eq!(errors[0].code, "E0508");
    }

    #[test]
    fn multiline_host_callback_stays_one_host_node() {
        let source = "// @turch\nconst adults = users.filter(user => {\n    return user.age >= 18;\n});\n// @endturch\n";
        let blocks = analyze_source(source, "javascript").unwrap();
        assert_eq!(blocks[0].nodes.len(), 1);
        assert_eq!(blocks[0].nodes[0].language, Ownership::Host);
        assert_eq!(blocks[0].nodes[0].lines.len(), 3);
    }

    #[test]
    fn blank_lines_stay_with_the_following_statement() {
        let source = "// @turch\nfn first() -> Int {\n    return 1\n}\n\nfn second() -> Int {\n    return 2\n}\n// @endturch\n";
        let blocks = analyze_source(source, "javascript").unwrap();
        let lines: Vec<usize> = blocks[0].nodes[0]
            .lines
            .iter()
            .map(|range| source[..range.start].matches('\n').count() + 1)
            .collect();
        assert_eq!(lines, vec![2, 3, 4, 5, 6, 7, 8]);
    }

    #[test]
    fn multiline_turch_expression_is_joined() {
        let source = "// @turch\nlet total = 1 +\n    2\nprint(total)\n// @endturch\n";
        let blocks = analyze_source(source, "javascript").unwrap();
        assert_eq!(blocks[0].nodes[0].language, Ownership::Turch);
    }
}
