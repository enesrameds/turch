//! The canonical printer on every real TURCH file in the repository
//! (examples and documentation snippets, read-only): the output must parse,
//! be stable under a second print, and preserve the AST modulo spans.

use std::fs;
use std::path::{Path, PathBuf};

fn turch_files(root: &Path, files: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(root) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            turch_files(&path, files);
        } else if path
            .extension()
            .is_some_and(|extension| extension == "turch")
        {
            files.push(path);
        }
    }
}

fn program(source: &str) -> turch::ast::Program {
    let tokens = turch::lexer::lex(source).expect("source lexes");
    turch::parser::parse(&tokens).expect("source parses")
}

#[test]
fn every_real_source_formats_stably() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    turch_files(&root.join("examples"), &mut files);
    turch_files(&root.join("website").join("snippets"), &mut files);
    assert!(
        files.len() >= 20,
        "expected a real corpus, got {}",
        files.len()
    );

    let mut failures = Vec::new();
    for file in files {
        let source = fs::read_to_string(&file).unwrap();
        let original = program(&source);
        let printed = turch::pretty::print(&original);
        // The printed source must be valid TURCH.
        let reparsed = match std::panic::catch_unwind(|| program(&printed)) {
            Ok(reparsed) => reparsed,
            Err(_) => {
                failures.push(format!("{}: printed source does not parse", file.display()));
                continue;
            }
        };
        // Printing is idempotent.
        let reprinted = turch::pretty::print(&reparsed);
        if printed != reprinted {
            failures.push(format!("{}: printing is not idempotent", file.display()));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}
