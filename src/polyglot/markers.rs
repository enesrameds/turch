//! Marker configuration and host-language presets.
//!
//! A marker is a host-language comment whose text is a polyglot directive:
//!
//! ```text
//! // @turch
//! // @endturch
//! ```
//!
//! The comment wrapper is language-specific (`//`, `#`, `<!-- -->`, ...), so it
//! is configuration, never an assumption. Directives are recognized only when
//! they are the first non-whitespace text on a line.

use std::path::Path;

use super::scanner::Dialect;

/// How the host language writes comments.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CommentSyntax {
    /// A line comment, for example `//` or `#`.
    Line { prefix: String },
    /// A block comment, for example `<!--` ... `-->` or `/*` ... `*/`.
    Block { open: String, close: String },
    /// No comment wrapper: the directive itself is the marker line.
    Bare,
}

impl CommentSyntax {
    pub fn line(prefix: &str) -> Self {
        Self::Line {
            prefix: prefix.to_owned(),
        }
    }

    pub fn block(open: &str, close: &str) -> Self {
        Self::Block {
            open: open.to_owned(),
            close: close.to_owned(),
        }
    }

    /// The comment wrapper as written in documentation.
    pub fn describe(&self) -> String {
        match self {
            Self::Line { prefix } => format!("line comment starting with `{prefix}`"),
            Self::Block { open, close } => format!("block comment `{open} ... {close}`"),
            Self::Bare => "bare directive (no comment wrapper)".to_owned(),
        }
    }
}

/// Configurable marker directives.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MarkerConfig {
    pub comment: CommentSyntax,
    /// Opening directive; an optional trailing `{` is accepted.
    pub open: String,
    /// Closing directive.
    pub close: String,
    /// Export directive: `@export name` or `@export name as hostName`.
    pub export: String,
    /// Import directive: `@import name: Type`.
    pub import: String,
    /// Force the next mixed segment to be treated as host syntax.
    pub host: String,
    /// Force the next mixed segment to be treated as TURCH code.
    pub turch_code: String,
}

impl MarkerConfig {
    pub fn new(comment: CommentSyntax) -> Self {
        Self {
            comment,
            open: "@turch".to_owned(),
            close: "@endturch".to_owned(),
            export: "@export".to_owned(),
            import: "@import".to_owned(),
            host: "@host".to_owned(),
            turch_code: "@turch-code".to_owned(),
        }
    }
}

/// A host language preset: comment syntax, lexical dialect, and a stable name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Language {
    pub name: &'static str,
    pub config: MarkerConfig,
    pub dialect: Dialect,
}

impl Language {
    fn new(name: &'static str, comment: CommentSyntax, dialect: Dialect) -> Self {
        Self {
            name,
            config: MarkerConfig::new(comment),
            dialect,
        }
    }

    /// All preset names accepted by `--lang`.
    pub const NAMES: &'static [&'static str] = &[
        "javascript",
        "python",
        "rust",
        "c",
        "html",
        "css",
        "sql",
        "shell",
        "ruby",
        "lua",
        "haskell",
        "yaml",
        "markdown",
        "ini",
        "powershell",
        "plain",
    ];

    /// Resolve a preset by language name. Names are case-insensitive and a few
    /// common aliases (`js`, `ts`, `py`, `c++`, ...) are accepted.
    pub fn preset(name: &str) -> Option<Self> {
        let name = name.to_ascii_lowercase();
        let canonical = match name.as_str() {
            "javascript" | "js" | "jsx" | "typescript" | "ts" | "tsx" | "mjs" | "cjs" => {
                "javascript"
            }
            "python" | "py" => "python",
            "rust" | "rs" => "rust",
            "c" | "cpp" | "c++" | "h" | "hpp" | "cc" => "c",
            "html" | "htm" | "xml" | "svg" => "html",
            "css" | "scss" => "css",
            "sql" => "sql",
            "shell" | "sh" | "bash" | "zsh" => "shell",
            "ruby" | "rb" => "ruby",
            "lua" => "lua",
            "haskell" | "hs" => "haskell",
            "yaml" | "yml" | "toml" => "yaml",
            "markdown" | "md" => "markdown",
            "ini" => "ini",
            "powershell" | "ps1" => "powershell",
            "plain" | "text" | "txt" => "plain",
            other => other,
        };
        let language = match canonical {
            "javascript" => Self::new("javascript", CommentSyntax::line("//"), Dialect::JsLike),
            "python" => Self::new("python", CommentSyntax::line("#"), Dialect::Python),
            "rust" => Self::new("rust", CommentSyntax::line("//"), Dialect::CLike),
            "c" => Self::new("c", CommentSyntax::line("//"), Dialect::CLike),
            "html" => Self::new("html", CommentSyntax::block("<!--", "-->"), Dialect::Html),
            "css" => Self::new("css", CommentSyntax::block("/*", "*/"), Dialect::CLike),
            "sql" => Self::new("sql", CommentSyntax::line("--"), Dialect::HashLike),
            "shell" => Self::new("shell", CommentSyntax::line("#"), Dialect::HashLike),
            "ruby" => Self::new("ruby", CommentSyntax::line("#"), Dialect::HashLike),
            "lua" => Self::new("lua", CommentSyntax::line("--"), Dialect::HashLike),
            "haskell" => Self::new("haskell", CommentSyntax::line("--"), Dialect::HashLike),
            "yaml" => Self::new("yaml", CommentSyntax::line("#"), Dialect::HashLike),
            "markdown" => Self::new(
                "markdown",
                CommentSyntax::block("<!--", "-->"),
                Dialect::Html,
            ),
            "ini" => Self::new("ini", CommentSyntax::line(";"), Dialect::HashLike),
            "powershell" => Self::new("powershell", CommentSyntax::line("#"), Dialect::HashLike),
            "plain" => Self::new("plain", CommentSyntax::Bare, Dialect::Plain),
            _ => return None,
        };
        Some(language)
    }

    /// Infer a preset from a file extension. Returns `None` for unknown or
    /// comment-less formats such as JSON.
    pub fn for_path(path: &Path) -> Option<Self> {
        let extension = path
            .extension()
            .map(|extension| extension.to_string_lossy().to_ascii_lowercase())?;
        let name = match extension.as_str() {
            "js" | "jsx" | "ts" | "tsx" | "mjs" | "cjs" => "javascript",
            "py" | "pyw" => "python",
            "rs" => "rust",
            "c" | "h" | "cpp" | "hpp" | "cc" | "cxx" => "c",
            "html" | "htm" | "xml" | "svg" => "html",
            "css" | "scss" => "css",
            "sql" => "sql",
            "sh" | "bash" | "zsh" => "shell",
            "rb" => "ruby",
            "lua" => "lua",
            "hs" => "haskell",
            "yaml" | "yml" | "toml" => "yaml",
            "md" | "markdown" => "markdown",
            "ini" => "ini",
            "ps1" => "powershell",
            "txt" => "plain",
            _ => return None,
        };
        Self::preset(name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_have_distinct_comment_syntax() {
        assert_eq!(
            Language::preset("js").unwrap().config.comment,
            CommentSyntax::line("//")
        );
        assert_eq!(
            Language::preset("python").unwrap().config.comment,
            CommentSyntax::line("#")
        );
        assert_eq!(
            Language::preset("html").unwrap().config.comment,
            CommentSyntax::block("<!--", "-->")
        );
    }

    #[test]
    fn unknown_language_has_no_preset() {
        assert!(Language::preset("brainfuck").is_none());
        assert!(Language::for_path(Path::new("data.json")).is_none());
        assert!(Language::for_path(Path::new("page.html")).is_some());
    }
}
