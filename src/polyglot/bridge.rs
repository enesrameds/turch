//! Stable host interface intermediate representation.
//!
//! Phase 2 only *records* imports and exports from directives. Executing the
//! bridge (passing real host values in and out) is Phase 3; adapters are later
//! phases. Keeping the IR here, free of any host runtime, means every adapter
//! speaks the same format.

use crate::token::Span;

use super::source_map::line_column;

/// A value the host provides to TURCH: `@import name: Type`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HostImport {
    /// Name exposed to TURCH as `host.<name>`.
    pub name: String,
    /// TURCH type text, validated in Phase 2 as a scalar type.
    pub turch_type: String,
    /// Location of the directive in the host file.
    pub span: Span,
}

/// A TURCH value the host may read after the program runs: `@export name`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HostExport {
    /// TURCH binding name.
    pub name: String,
    /// Name the host adapter receives; defaults to `name`.
    pub host_name: String,
    pub span: Span,
}

/// Imports and exports declared by one host file.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HostInterface {
    pub imports: Vec<HostImport>,
    pub exports: Vec<HostExport>,
}

impl HostInterface {
    pub fn is_empty(&self) -> bool {
        self.imports.is_empty() && self.exports.is_empty()
    }

    /// Stable text manifest used by `--map` and, later, by adapters.
    pub fn render(&self, file_name: &str, host_source: &str) -> String {
        let mut output = format!("polyglot-interface v1\nfile {file_name}\n");
        for import in &self.imports {
            let (line, column) = line_column(host_source, import.span.start);
            output.push_str(&format!(
                "import {}: {} @ {}:{}\n",
                import.name, import.turch_type, line, column
            ));
        }
        for export in &self.exports {
            let (line, column) = line_column(host_source, export.span.start);
            if export.host_name == export.name {
                output.push_str(&format!("export {} @ {}:{}\n", export.name, line, column));
            } else {
                output.push_str(&format!(
                    "export {} as {} @ {}:{}\n",
                    export.name, export.host_name, line, column
                ));
            }
        }
        output
    }
}
