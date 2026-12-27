//! Block extraction, directive parsing, and assembly of TURCH source.

use std::ops::Range;

use crate::diagnostics::Diagnostic;
use crate::token::Span;

use super::bridge::{HostExport, HostInterface};
use super::markers::{CommentSyntax, Language, MarkerConfig};
use super::scanner::ScanState;
use super::source_map::SourceMap;

/// A TURCH block found in a host file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExtractedBlock {
    /// One-based block number in file order.
    pub index: usize,
    /// One-based host line of the opening marker.
    pub open_line: usize,
    /// One-based host line of the closing marker.
    pub close_line: usize,
    /// Span of the opening directive text (after the comment wrapper).
    pub open_span: Span,
    /// Full host line byte ranges (including newlines) that form the content.
    pub lines: Vec<Range<usize>>,
}

/// A bridge declaration found in a block.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Directive {
    Import {
        name: String,
        turch_type: String,
        span: Span,
    },
    Export {
        name: String,
        host_name: String,
        span: Span,
    },
}

/// An explicit `@host` or `@turch-code` annotation attached to a block line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BlockAnnotation {
    /// One-based block number the annotation belongs to.
    pub block_index: usize,
    /// Full host line byte range of the annotation line.
    pub line: Range<usize>,
    /// Ownership forced on the next mixed segment.
    pub ownership: super::mixed::Ownership,
}

/// Result of scanning and extracting one host file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PolyglotSource {
    pub blocks: Vec<ExtractedBlock>,
    pub interface: HostInterface,
    pub directives: Vec<Directive>,
    pub annotations: Vec<BlockAnnotation>,
}

/// Assembled TURCH source plus the map back to the host file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CheckUnit {
    pub source: String,
    pub source_map: SourceMap,
    /// Length of the plain extracted source (before prelude/probes).
    pub extracted_end: usize,
}

impl PolyglotSource {
    /// Plain extraction: every content line of every block, in host order.
    /// Directives are omitted. Blocks share one top-level scope.
    pub fn extract(&self, host_source: &str) -> (String, SourceMap) {
        let mut source = String::new();
        let mut map = SourceMap::default();
        for block in &self.blocks {
            copy_lines(host_source, &block.lines, &mut source, &mut map);
        }
        (source, map)
    }

    /// Source used by `turch polyglot check`: a synthetic host prelude for
    /// imports, the extracted content, and one validation probe per export.
    pub fn check_unit(&self, host_source: &str) -> Result<CheckUnit, Vec<Diagnostic>> {
        self.assemble(host_source, &LineFilter::All)
    }

    /// Like [`Self::check_unit`], but only TURCH-classified lines are assembled.
    /// Host segments are excluded; they belong to a host adapter. A trailing
    /// `;` on a TURCH line is dropped because TURCH statements do not use one.
    pub fn mixed_check_unit(
        &self,
        host_source: &str,
        mixed: &[super::mixed::MixedBlock],
    ) -> Result<CheckUnit, Vec<Diagnostic>> {
        self.assemble(host_source, &LineFilter::Mixed(mixed))
    }

    fn assemble(
        &self,
        host_source: &str,
        filter: &LineFilter<'_>,
    ) -> Result<CheckUnit, Vec<Diagnostic>> {
        let mut source = String::new();
        let mut map = SourceMap::default();
        let mut diagnostics = Vec::new();

        if !self.interface.imports.is_empty() {
            let mut prelude = String::new();
            prelude.push_str("struct PolyglotHost {\n");
            let mut field_lines = Vec::new();
            let mut initializers = Vec::new();
            for import in &self.interface.imports {
                let field_start = prelude.len();
                prelude.push_str(&format!("    {}: {},\n", import.name, import.turch_type));
                field_lines.push((field_start, import.span));
                let default = match import.turch_type.as_str() {
                    "Int" => "0",
                    "Float" => "0.0",
                    "String" => "\"\"",
                    "Bool" => "false",
                    other => {
                        diagnostics.push(
                            Diagnostic::new(
                                "E0507",
                                format!(
                                    "Unsupported host import type `{other}` for `{}`",
                                    import.name
                                ),
                                Some(import.span),
                            )
                            .with_help(
                                "Phase 2 supports Int, Float, String, and Bool host imports.",
                            ),
                        );
                        "0"
                    }
                };
                initializers.push(format!("{}: {}", import.name, default));
            }
            prelude.push_str("}\n");
            prelude.push_str(&format!(
                "let host = PolyglotHost {{ {} }}\n",
                initializers.join(", ")
            ));

            // Map each prelude line to the import directive it came from.
            let first_import = self.interface.imports[0].span;
            let mut offset = 0usize;
            for line in prelude.split_inclusive('\n') {
                let host_span = field_lines
                    .iter()
                    .find(|(field_start, _)| {
                        *field_start >= offset && *field_start < offset + line.len()
                    })
                    .map(|(_, span)| *span)
                    .unwrap_or(first_import);
                let host_len = host_span.end.saturating_sub(host_span.start);
                map.push(
                    source.len()..source.len() + line.len(),
                    host_span.start..host_span.start + host_len.min(line.len()).max(1),
                );
                source.push_str(line);
                offset += line.len();
            }
        }

        for block in &self.blocks {
            for line in &block.lines {
                match filter {
                    LineFilter::All => copy_lines(
                        host_source,
                        std::slice::from_ref(line),
                        &mut source,
                        &mut map,
                    ),
                    LineFilter::Mixed(mixed) => {
                        let is_turch = mixed
                            .iter()
                            .any(|block| block.turch_lines().any(|turch_line| turch_line == line));
                        if is_turch {
                            copy_turch_line(host_source, line, &mut source, &mut map);
                        }
                    }
                }
            }
        }
        let extracted_end = source.len();

        for export in &self.interface.exports {
            let line = format!("{}\n", export.name);
            let host_len = export.span.end.saturating_sub(export.span.start);
            map.push(
                source.len()..source.len() + line.len(),
                export.span.start..export.span.start + host_len.min(line.len()).max(1),
            );
            source.push_str(&line);
        }

        if !diagnostics.is_empty() {
            return Err(diagnostics);
        }
        Ok(CheckUnit {
            source,
            source_map: map,
            extracted_end,
        })
    }
}

/// Which block lines are assembled into the TURCH check unit.
enum LineFilter<'a> {
    /// Every content line, in host order.
    All,
    /// Only lines classified as TURCH; host segments are left to an adapter.
    Mixed(&'a [super::mixed::MixedBlock]),
}

fn copy_lines(host_source: &str, lines: &[Range<usize>], source: &mut String, map: &mut SourceMap) {
    for line in lines {
        let generated_start = source.len();
        source.push_str(&host_source[line.clone()]);
        map.push(generated_start..source.len(), line.clone());
    }
}

/// Copy one TURCH-classified host line, dropping a trailing `;` (which TURCH
/// does not use) while keeping the source map byte-accurate.
fn copy_turch_line(
    host_source: &str,
    line: &Range<usize>,
    source: &mut String,
    map: &mut SourceMap,
) {
    let text = &host_source[line.clone()];
    let trimmed = text.trim_end();
    if !trimmed.ends_with(';') {
        copy_lines(host_source, std::slice::from_ref(line), source, map);
        return;
    }
    let semicolon = line.start + trimmed.len() - 1;
    let head = line.start..semicolon;
    map.push(source.len()..source.len() + head.len(), head.clone());
    source.push_str(&host_source[head]);
    let tail = semicolon + 1..line.end;
    map.push(source.len()..source.len() + tail.len(), tail.clone());
    source.push_str(&host_source[tail]);
}

/// One host source line.
struct Line {
    start: usize,
    end: usize,
    body: String,
    /// Byte offset of `body` within the original source.
    body_start: usize,
}

fn split_lines(source: &str) -> Vec<Line> {
    let mut lines = Vec::new();
    let mut start = 0usize;
    for chunk in source.split_inclusive('\n') {
        let end = start + chunk.len();
        let mut body = chunk;
        if let Some(stripped) = body.strip_suffix('\n') {
            body = stripped;
        }
        if let Some(stripped) = body.strip_suffix('\r') {
            body = stripped;
        }
        lines.push(Line {
            start,
            end,
            body: body.to_owned(),
            body_start: start,
        });
        start = end;
    }
    lines
}

/// Text of the directive after stripping the host comment wrapper.
fn directive_body<'a>(line: &'a str, comment: &CommentSyntax) -> Option<&'a str> {
    match comment {
        CommentSyntax::Line { prefix } => {
            let rest = line.trim_start().strip_prefix(prefix.as_str())?;
            Some(rest.trim())
        }
        CommentSyntax::Block { open, close } => {
            let rest = line.trim_start().strip_prefix(open.as_str())?;
            let rest = rest.trim_end();
            let rest = rest.strip_suffix(close.as_str()).unwrap_or(rest);
            Some(rest.trim())
        }
        CommentSyntax::Bare => Some(line.trim()),
    }
}

enum Kind {
    Open,
    Close,
    Import {
        name: String,
        turch_type: String,
        name_offset: usize,
    },
    Export {
        name: String,
        host_name: String,
        name_offset: usize,
    },
    HostAnnotation,
    TurchAnnotation,
    Unknown,
    Malformed(String),
}

fn classify(body: &str, config: &MarkerConfig) -> Option<Kind> {
    if let Some(rest) = body.strip_prefix(config.open.as_str()) {
        let rest = rest.trim();
        if rest.is_empty() || rest == "{" {
            return Some(Kind::Open);
        }
        return Some(Kind::Malformed(format!(
            "The opening marker must be `{}` on a line by itself",
            config.open
        )));
    }
    if body == config.close {
        return Some(Kind::Close);
    }
    if let Some(rest) = body.strip_prefix(config.close.as_str()) {
        if rest.trim().is_empty() {
            return Some(Kind::Close);
        }
    }
    if let Some(rest) = body.strip_prefix(config.export.as_str()) {
        let rest = rest.trim_start();
        let offset = body.len() - rest.len();
        let mut words = rest.split_whitespace();
        let Some(name) = words.next() else {
            return Some(Kind::Malformed(
                "`@export` requires a binding name".to_owned(),
            ));
        };
        if !is_bridge_identifier(name) {
            return Some(Kind::Malformed(format!(
                "`{name}` is not a valid export name (expected ASCII letters, digits, or `_`)"
            )));
        }
        let host_name = match words.next() {
            None => name.to_owned(),
            Some("as") => match words.next() {
                Some(alias) if is_bridge_identifier(alias) => alias.to_owned(),
                Some(alias) => {
                    return Some(Kind::Malformed(format!(
                        "`{alias}` is not a valid host export name"
                    )))
                }
                None => {
                    return Some(Kind::Malformed(
                        "`@export name as` requires a host name".to_owned(),
                    ))
                }
            },
            Some(other) => {
                return Some(Kind::Malformed(format!(
                    "Unexpected `{other}` after `@export`; use `@export name` or `@export name as hostName`"
                )))
            }
        };
        if words.next().is_some() {
            return Some(Kind::Malformed(
                "Unexpected text after the export declaration".to_owned(),
            ));
        }
        return Some(Kind::Export {
            name: name.to_owned(),
            host_name,
            name_offset: offset,
        });
    }
    if let Some(rest) = body.strip_prefix(config.import.as_str()) {
        let rest = rest.trim_start();
        let offset = body.len() - rest.len();
        let Some((name, turch_type)) = rest.split_once(':') else {
            return Some(Kind::Malformed(
                "`@import` requires `name: Type`".to_owned(),
            ));
        };
        let name = name.trim();
        let turch_type = turch_type.trim();
        if !is_bridge_identifier(name) {
            return Some(Kind::Malformed(format!(
                "`{name}` is not a valid import name (expected ASCII letters, digits, or `_`)"
            )));
        }
        if turch_type.is_empty() {
            return Some(Kind::Malformed(
                "`@import` requires a TURCH type after `:`".to_owned(),
            ));
        }
        return Some(Kind::Import {
            name: name.to_owned(),
            turch_type: turch_type.to_owned(),
            name_offset: offset,
        });
    }
    if body == config.host {
        return Some(Kind::HostAnnotation);
    }
    if body == config.turch_code {
        return Some(Kind::TurchAnnotation);
    }
    if body.starts_with('@') {
        return Some(Kind::Unknown);
    }
    None
}

fn is_bridge_identifier(name: &str) -> bool {
    let mut chars = name.chars();
    matches!(chars.next(), Some(ch) if ch == '_' || ch.is_ascii_alphabetic())
        && chars.all(|ch| ch == '_' || ch.is_ascii_alphanumeric())
}

/// Scan a host file and extract TURCH blocks and bridge directives.
pub fn process(host_source: &str, language: &Language) -> Result<PolyglotSource, Vec<Diagnostic>> {
    let config = &language.config;
    let lines = split_lines(host_source);
    let mut state = ScanState::default();
    let mut blocks: Vec<ExtractedBlock> = Vec::new();
    let mut current: Option<ExtractedBlock> = None;
    let mut interface = HostInterface::default();
    let mut directives: Vec<Directive> = Vec::new();
    let mut annotations: Vec<BlockAnnotation> = Vec::new();
    let mut diagnostics: Vec<Diagnostic> = Vec::new();

    for (line_index, line) in lines.iter().enumerate() {
        let line_number = line_index + 1;
        let body = if line_index == 0 {
            line.body.strip_prefix('\u{feff}').unwrap_or(&line.body)
        } else {
            line.body.as_str()
        };
        let body_start = line.body_start + (line.body.len() - body.len());
        let marker = directive_body(body, &config.comment);
        // Offsets inside a directive are relative to the marker text, which may
        // start after the host comment wrapper (`// `, `# `, `<!-- `).
        let marker_offset = marker.map(|text| body.find(text).unwrap_or(0)).unwrap_or(0);
        let kind = marker.and_then(|marker| classify(marker, config).map(|kind| (marker, kind)));

        if current.is_some() {
            if matches!(&kind, Some((_, Kind::Close))) {
                let mut block = current.take().expect("block is open");
                block.close_line = line_number;
                blocks.push(block);
                continue;
            }
            let block = current.as_mut().expect("block is open");
            match kind {
                Some((_, Kind::Close)) => {
                    // Already handled before the borrow; kept for exhaustiveness.
                }
                Some((_, Kind::Open)) => {
                    diagnostics.push(
                        Diagnostic::new(
                            "E0503",
                            "Nested TURCH block",
                            Some(Span::new(body_start, line.end)),
                        )
                        .with_help("Blocks do not nest; close the current block with the closing marker first.")
                        .with_note(format!(
                            "The enclosing block was opened on line {}.",
                            block.open_line
                        )),
                    );
                }
                Some((
                    _,
                    Kind::Import {
                        name,
                        turch_type,
                        name_offset,
                    },
                )) => {
                    if interface.imports.iter().any(|import| import.name == name) {
                        diagnostics.push(Diagnostic::new(
                            "E0506",
                            format!("Duplicate host import `{name}`"),
                            Some(Span::new(
                                body_start + marker_offset + name_offset,
                                body_start + marker_offset + name_offset + name.len(),
                            )),
                        ));
                    } else {
                        interface.imports.push(super::bridge::HostImport {
                            name: name.clone(),
                            turch_type: turch_type.clone(),
                            span: Span::new(
                                body_start + marker_offset + name_offset,
                                body_start + marker_offset + name_offset + name.len(),
                            ),
                        });
                        directives.push(Directive::Import {
                            name,
                            turch_type,
                            span: Span::new(
                                body_start + marker_offset + name_offset,
                                body_start + marker_offset + name_offset + 1,
                            ),
                        });
                    }
                }
                Some((
                    _,
                    Kind::Export {
                        name,
                        host_name,
                        name_offset,
                    },
                )) => {
                    if interface
                        .exports
                        .iter()
                        .any(|export| export.host_name == host_name)
                    {
                        diagnostics.push(Diagnostic::new(
                            "E0506",
                            format!("Duplicate host export `{host_name}`"),
                            Some(Span::new(
                                body_start + marker_offset + name_offset,
                                body_start + marker_offset + name_offset + name.len(),
                            )),
                        ));
                    } else {
                        interface.exports.push(HostExport {
                            name: name.clone(),
                            host_name: host_name.clone(),
                            span: Span::new(
                                body_start + marker_offset + name_offset,
                                body_start + marker_offset + name_offset + name.len(),
                            ),
                        });
                        directives.push(Directive::Export {
                            name,
                            host_name,
                            span: Span::new(
                                body_start + marker_offset + name_offset,
                                body_start + marker_offset + name_offset + 1,
                            ),
                        });
                    }
                }
                Some((_, Kind::HostAnnotation)) => {
                    annotations.push(BlockAnnotation {
                        block_index: block.index,
                        line: line.start..line.end,
                        ownership: super::mixed::Ownership::Host,
                    });
                }
                Some((_, Kind::TurchAnnotation)) => {
                    annotations.push(BlockAnnotation {
                        block_index: block.index,
                        line: line.start..line.end,
                        ownership: super::mixed::Ownership::Turch,
                    });
                }
                Some((_, Kind::Unknown)) => {
                    diagnostics.push(
                        Diagnostic::new(
                            "E0504",
                            "Unknown polyglot directive",
                            Some(Span::new(body_start, line.end)),
                        )
                        .with_help(format!(
                            "Known directives are `{}`, `{}`, `{}`, `{}`, `{}`, and `{}`.",
                            config.open,
                            config.close,
                            config.export,
                            config.import,
                            config.host,
                            config.turch_code
                        )),
                    );
                }
                Some((_, Kind::Malformed(message))) => {
                    diagnostics.push(Diagnostic::new(
                        "E0504",
                        message,
                        Some(Span::new(body_start, line.end)),
                    ));
                }
                None => block.lines.push(line.start..line.end),
            }
            // Host lexical state is suspended inside a block: the content is
            // TURCH, not host-language text.
            continue;
        }

        // Outside a block. A marker is only recognized when the host lexical
        // state at the line start is normal.
        if state.is_normal() {
            match kind {
                Some((_, Kind::Open)) => {
                    current = Some(ExtractedBlock {
                        index: blocks.len() + 1,
                        open_line: line_number,
                        close_line: line_number,
                        open_span: Span::new(body_start, body_start + body.len()),
                        lines: Vec::new(),
                    });
                    continue;
                }
                Some((_, Kind::Close)) => {
                    diagnostics.push(Diagnostic::new(
                        "E0502",
                        format!("`{}` without an open TURCH block", config.close),
                        Some(Span::new(body_start, body_start + body.len())),
                    ));
                }
                Some((
                    _,
                    Kind::Import { .. }
                    | Kind::Export { .. }
                    | Kind::HostAnnotation
                    | Kind::TurchAnnotation,
                )) => {
                    diagnostics.push(
                        Diagnostic::new(
                            "E0505",
                            "Bridge directive outside a TURCH block",
                            Some(Span::new(body_start, body_start + body.len())),
                        )
                        .with_help(format!(
                            "Put `{}`, `{}`, `{}`, or `{}` between `{}` and `{}`.",
                            config.import,
                            config.export,
                            config.host,
                            config.turch_code,
                            config.open,
                            config.close
                        )),
                    );
                }
                Some((_, Kind::Unknown)) => {
                    diagnostics.push(Diagnostic::new(
                        "E0504",
                        "Unknown polyglot directive",
                        Some(Span::new(body_start, line.end)),
                    ));
                }
                Some((_, Kind::Malformed(message))) => {
                    diagnostics.push(Diagnostic::new(
                        "E0504",
                        message,
                        Some(Span::new(body_start, line.end)),
                    ));
                }
                None => {}
            }
        }

        state.scan_line(&line.body, language.dialect);
    }

    if let Some(block) = current {
        diagnostics.push(
            Diagnostic::new("E0501", "Unterminated TURCH block", Some(block.open_span)).with_help(
                format!("Close the block with a `{}` marker line.", config.close),
            ),
        );
    }

    if !diagnostics.is_empty() {
        return Err(diagnostics);
    }

    Ok(PolyglotSource {
        blocks,
        interface,
        directives,
        annotations,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bridge_identifiers_are_ascii() {
        assert!(is_bridge_identifier("score"));
        assert!(is_bridge_identifier("_x1"));
        assert!(!is_bridge_identifier("1x"));
        assert!(!is_bridge_identifier("café"));
        assert!(!is_bridge_identifier(""));
    }
}
