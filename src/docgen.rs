//! Minimal documentation generator: Markdown from top-level declarations and
//! `///` doc comments.
//!
//! Doc comments are ordinary line comments whose text starts with `///`; they
//! are attached to the declaration that starts on the next line. The AST is
//! unchanged - the generator reads the source text alongside it.

use crate::ast::{Item, Program, TypeExpr};
use crate::token::Span;

/// Generate Markdown documentation for a checked program.
pub fn generate(program: &Program, source: &str) -> String {
    let lines: Vec<&str> = source.lines().collect();
    let mut output = String::from("# TURCH API\n");

    let mut functions = String::new();
    let mut types = String::new();
    let mut traits = String::new();
    let mut aliases = String::new();

    for item in &program.items {
        match item {
            Item::Function(function) => {
                let doc = doc_for(&lines, function.name_span);
                functions.push_str(&format!(
                    "\n### `fn {}({}) -> {}`\n\n",
                    function.name,
                    function
                        .params
                        .iter()
                        .map(|param| format!("{}: {}", param.name, render_type(&param.ty)))
                        .collect::<Vec<_>>()
                        .join(", "),
                    render_type(&function.return_type)
                ));
                if !function.type_params.is_empty() {
                    functions.push_str(&format!(
                        "Type parameters: {}\n\n",
                        render_type_params(&function.type_params)
                    ));
                }
                push_doc(&mut functions, &doc);
            }
            Item::Struct(declaration) => {
                let doc = doc_for(&lines, declaration.name_span);
                types.push_str(&format!(
                    "\n### `struct {}{}`\n\n",
                    declaration.name,
                    render_type_params(&declaration.type_params)
                ));
                for field in &declaration.fields {
                    types.push_str(&format!("- `{}: {}`\n", field.name, render_type(&field.ty)));
                    for line in doc_for(&lines, field.name_span).lines() {
                        types.push_str(&format!("  {line}\n"));
                    }
                }
                if !declaration.fields.is_empty() {
                    types.push('\n');
                }
                push_doc(&mut types, &doc);
            }
            Item::Enum(declaration) => {
                let doc = doc_for(&lines, declaration.name_span);
                types.push_str(&format!("\n### `enum {}`\n\n", declaration.name));
                for variant in &declaration.variants {
                    if variant.payload.is_empty() {
                        types.push_str(&format!("- `{}`\n", variant.name));
                        for line in doc_for(&lines, variant.name_span).lines() {
                            types.push_str(&format!("  {line}\n"));
                        }
                    } else {
                        types.push_str(&format!(
                            "- `{}({})`\n",
                            variant.name,
                            variant
                                .payload
                                .iter()
                                .map(render_type)
                                .collect::<Vec<_>>()
                                .join(", ")
                        ));
                        for line in doc_for(&lines, variant.name_span).lines() {
                            types.push_str(&format!("  {line}\n"));
                        }
                    }
                }
                types.push('\n');
                push_doc(&mut types, &doc);
            }
            Item::Trait(declaration) => {
                let doc = doc_for(&lines, declaration.name_span);
                traits.push_str(&format!("\n### `trait {}`\n\n", declaration.name));
                for (name, _) in &declaration.associated {
                    traits.push_str(&format!("- associated type `{name}`\n"));
                }
                for method in &declaration.methods {
                    traits.push_str(&format!(
                        "- `fn {}({}) -> {}`\n",
                        method.name,
                        method
                            .params
                            .iter()
                            .map(|param| format!("{}: {}", param.name, render_type(&param.ty)))
                            .collect::<Vec<_>>()
                            .join(", "),
                        render_type(&method.return_type)
                    ));
                    // Method-level `///` comments are kept, indented under the
                    // signature line.
                    for line in doc_for(&lines, method.name_span).lines() {
                        traits.push_str(&format!("  {line}\n"));
                    }
                }
                traits.push('\n');
                push_doc(&mut traits, &doc);
            }
            Item::TypeAlias(alias) => {
                let doc = doc_for(&lines, alias.name_span);
                aliases.push_str(&format!(
                    "\n### `type {} = {}`\n\n",
                    alias.name,
                    render_type(&alias.ty)
                ));
                push_doc(&mut aliases, &doc);
            }
            _ => {}
        }
    }

    for (title, body) in [
        ("Functions", functions),
        ("Types", types),
        ("Traits", traits),
        ("Type aliases", aliases),
    ] {
        if !body.is_empty() {
            output.push_str(&format!("## {title}\n{body}"));
        }
    }
    output
}

fn render_type_params(params: &[crate::ast::TypeParam]) -> String {
    if params.is_empty() {
        return String::new();
    }
    let rendered: Vec<String> = params
        .iter()
        .map(|param| {
            if param.bounds.is_empty() {
                param.name.clone()
            } else {
                format!("{}: {}", param.name, param.bounds.join(" + "))
            }
        })
        .collect();
    format!("[{}]", rendered.join(", "))
}

fn push_doc(output: &mut String, doc: &str) {
    if doc.is_empty() {
        output.push_str("_No documentation._\n\n");
    } else {
        output.push_str(doc);
        output.push_str("\n\n");
    }
}

/// Contiguous `///` comments immediately above a declaration, joined.
fn doc_for(lines: &[&str], span: Span) -> String {
    let mut offset = 0usize;
    let mut declaration_line = 0usize;
    let mut line_start = 0usize;
    for (index, line) in lines.iter().enumerate() {
        if offset + line.len() >= span.start {
            declaration_line = index;
            line_start = offset;
            break;
        }
        offset += line.len() + 1;
    }
    let _ = line_start;
    let mut collected: Vec<String> = Vec::new();
    let mut index = declaration_line;
    while index > 0 {
        index -= 1;
        // A UTF-8 BOM on the first line is not whitespace for `trim_start`.
        let line = lines[index]
            .trim_start()
            .trim_start_matches('\u{feff}')
            .trim_start();
        if let Some(text) = line.strip_prefix("///") {
            collected.push(text.strip_prefix(' ').unwrap_or(text).to_owned());
        } else {
            break;
        }
    }
    collected.reverse();
    collected.join("\n")
}

/// Render a type expression back to TURCH-ish text (used in signatures).
pub fn render_type(ty: &TypeExpr) -> String {
    match ty {
        TypeExpr::Named { name, .. } => name.clone(),
        TypeExpr::Generic { name, args, .. } => format!(
            "{name}[{}]",
            args.iter().map(render_type).collect::<Vec<_>>().join(", ")
        ),
        TypeExpr::Array { element, .. } => format!("[{}]", render_type(element)),
        TypeExpr::Tuple { elements, .. } => format!(
            "({})",
            elements
                .iter()
                .map(render_type)
                .collect::<Vec<_>>()
                .join(", ")
        ),
        TypeExpr::Map { key, value, .. } => {
            format!("Map[{}, {}]", render_type(key), render_type(value))
        }
        TypeExpr::Result { ok, error, .. } => {
            format!("Result[{}, {}]", render_type(ok), render_type(error))
        }
        TypeExpr::Option { inner, .. } => format!("Option[{}]", render_type(inner)),
        TypeExpr::TraitObject { name, .. } => format!("dyn {name}"),
        TypeExpr::Function {
            params,
            return_type,
            ..
        } => format!(
            "fn({}) -> {}",
            params
                .iter()
                .map(render_type)
                .collect::<Vec<_>>()
                .join(", "),
            render_type(return_type)
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn documented(source: &str) -> String {
        let tokens = crate::lexer::lex(source).unwrap();
        let program = crate::parser::parse(&tokens).unwrap();
        generate(&program, source)
    }

    #[test]
    fn functions_and_types_are_documented() {
        let source = "/// Adds two values.\n/// Saturates nothing.\nfn add(a: Int, b: Int) -> Int {\n    return a + b\n}\n\nstruct Point {\n    x: Int,\n    y: Int,\n}\n\nenum Color {\n    Red,\n    Shade(Int),\n}\n";
        let markdown = documented(source);
        assert!(markdown.contains("## Functions"), "{markdown}");
        assert!(
            markdown.contains("### `fn add(a: Int, b: Int) -> Int`"),
            "{markdown}"
        );
        assert!(
            markdown.contains("Adds two values.\nSaturates nothing."),
            "{markdown}"
        );
        assert!(markdown.contains("## Types"), "{markdown}");
        assert!(markdown.contains("`struct Point`"), "{markdown}");
        assert!(markdown.contains("- `x: Int`"), "{markdown}");
        assert!(markdown.contains("- `Shade(Int)`"), "{markdown}");
    }

    #[test]
    fn single_line_doc_comments_are_kept() {
        // Reported by the Ecosystem Engineer as missing; pinned here.
        let markdown = documented("/// One line.\nfn f() -> Int {\n    return 1\n}\n\n/// A point.\nstruct P {\n    x: Int,\n}\n");
        assert!(markdown.contains("One line."), "{markdown}");
        assert!(markdown.contains("A point."), "{markdown}");
        assert!(!markdown.contains("_No documentation._"), "{markdown}");
    }

    #[test]
    fn a_first_line_doc_comment_survives_a_bom() {
        // ECO-CORE-001: `trim_start` does not remove a UTF-8 BOM.
        let with_bom = "\u{feff}/// First line doc.\nfn f() -> Int {\n    return 1\n}\n";
        let markdown = documented(with_bom);
        assert!(markdown.contains("First line doc."), "{markdown}");
        let without_bom = "/// First line doc.\nfn f() -> Int {\n    return 1\n}\n";
        assert_eq!(documented(without_bom).contains("First line doc."), true);
    }

    #[test]
    fn undocumented_declarations_are_listed() {
        let markdown = documented("fn silent() -> Void {\n}\n");
        assert!(markdown.contains("`fn silent() -> Void`"), "{markdown}");
        assert!(markdown.contains("_No documentation._"), "{markdown}");
    }

    #[test]
    fn traits_and_aliases_are_documented() {
        let source = "type Score = Int\n\n/// A shape.\ntrait Shape {\n    type Area\n    fn area(self) -> Int\n}\n";
        let markdown = documented(source);
        assert!(markdown.contains("`type Score = Int`"), "{markdown}");
        assert!(markdown.contains("`trait Shape`"), "{markdown}");
        assert!(markdown.contains("associated type `Area`"), "{markdown}");
        assert!(markdown.contains("A shape."), "{markdown}");
    }

    #[test]
    fn generic_parameters_bounds_and_member_docs_are_rendered() {
        // Lab finding LAB-LIVE-018.
        let source = "/// A pair.
struct Pair[A, B] {
    /// The first value.
    first: A,
    second: B,
}

/// A shape.
enum Shape {
    /// A circle.
    Circle(Int),
    Empty,
}

/// Bounded.
fn pick[T: Show](value: T) -> T {
    return value
}
";
        let markdown = documented(source);
        assert!(markdown.contains("`struct Pair[A, B]`"), "{markdown}");
        assert!(markdown.contains("The first value."), "{markdown}");
        assert!(markdown.contains("A circle."), "{markdown}");
        assert!(
            markdown.contains("Type parameters: [T: Show]"),
            "{markdown}"
        );
    }

    #[test]
    fn compound_types_render() {
        let source = "fn many(items: [Int], pair: (Int, String), map: Map[String, Int], r: Result[Int, String], o: Option[Int], f: fn(Int) -> Bool) -> Void {\n}\n";
        let markdown = documented(source);
        assert!(
            markdown.contains(
                "`fn many(items: [Int], pair: (Int, String), map: Map[String, Int], r: Result[Int, String], o: Option[Int], f: fn(Int) -> Bool) -> Void`"
            ),
            "{markdown}"
        );
    }
}
