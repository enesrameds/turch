use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use turch::run_source;

fn project_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn read(path: &Path) -> String {
    fs::read_to_string(path)
        .unwrap_or_else(|error| panic!("could not read {}: {error}", path.display()))
}

#[test]
fn documentation_snippets_execute_with_expected_output() {
    let snippets = project_root().join("website").join("snippets");
    let mut checked = 0usize;

    let mut entries: Vec<_> = fs::read_dir(&snippets)
        .expect("snippets directory should exist")
        .map(|entry| entry.expect("readable entry").path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "turch"))
        .collect();
    entries.sort();

    for source_path in entries {
        let source = read(&source_path);
        let file_name = source_path.file_name().unwrap().to_string_lossy();
        let mut output = Vec::new();
        run_source(&source, &mut output).unwrap_or_else(|diagnostics| {
            let rendered: String = diagnostics
                .iter()
                .map(|diagnostic| diagnostic.render(&file_name, &source))
                .collect();
            panic!("snippet {file_name} failed:\n{rendered}");
        });

        let expected_path = source_path.with_extension("out");
        if expected_path.exists() {
            let expected = read(&expected_path).replace("\r\n", "\n");
            let actual = String::from_utf8(output)
                .expect("snippet output should be UTF-8")
                .replace("\r\n", "\n");
            assert_eq!(actual, expected, "output mismatch for {file_name}");
        }
        checked += 1;
    }

    assert!(
        checked >= 10,
        "expected at least ten documentation snippets"
    );
}

#[test]
fn generated_site_contains_the_browser_demo() {
    let site = project_root().join("docs").join("index.html");
    let html = read(&site);
    assert!(
        html.contains("data-playground"),
        "generated site must include the playground markup"
    );
    assert!(
        html.contains("TURCH_DEMO"),
        "generated site must embed the browser demo interpreter"
    );
    assert!(
        html.contains("Browser demo scope"),
        "generated site must label the demo as a subset"
    );
}

#[test]
fn every_documentation_directive_resolves_to_a_real_program() {
    let root = project_root();
    let content_dir = root.join("website").join("content");
    let snippets_dir = root.join("website").join("snippets");
    let examples_dir = root.join("examples");

    let mut referenced_snippets = BTreeSet::new();
    let mut referenced_examples = BTreeSet::new();
    let mut pages = 0usize;

    let mut entries: Vec<_> = fs::read_dir(&content_dir)
        .expect("content directory should exist")
        .map(|entry| entry.expect("readable entry").path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "html"))
        .collect();
    entries.sort();

    let directive = find_directives;

    for page_path in entries {
        pages += 1;
        let content = read(&page_path);
        for (_, kind, name) in directive(&content) {
            match kind.as_str() {
                "example" => {
                    let path = examples_dir.join(format!("{name}.turch"));
                    assert!(
                        path.exists(),
                        "missing example {name} used by {}",
                        page_path.display()
                    );
                    referenced_examples.insert(name);
                }
                "code" => {
                    let path = snippets_dir.join(format!("{name}.turch"));
                    assert!(
                        path.exists(),
                        "missing snippet {name} used by {}",
                        page_path.display()
                    );
                    referenced_snippets.insert(name);
                }
                other => panic!("unknown directive kind {other}"),
            }
        }
    }

    assert_eq!(pages, 10, "the site should contain ten content pages");
    assert!(!referenced_snippets.is_empty());
    assert!(!referenced_examples.is_empty());

    let all_snippets: BTreeSet<String> = fs::read_dir(&snippets_dir)
        .unwrap()
        .filter_map(|entry| {
            let path = entry.ok()?.path();
            (path.extension()? == "turch").then(|| {
                path.file_stem()
                    .map(|stem| stem.to_string_lossy().to_string())
                    .unwrap_or_default()
            })
        })
        .collect();

    let unused: Vec<_> = all_snippets
        .difference(&referenced_snippets)
        .cloned()
        .collect();
    assert!(
        unused.is_empty(),
        "unused documentation snippets: {}",
        unused.join(", ")
    );
}

/// A deliberately tiny matcher for the fixed `{{kind:name}}` directive shape.
/// It avoids adding a regular-expression dependency to the compiler crate.
fn find_directives(content: &str) -> Vec<(usize, String, String)> {
    let mut found = Vec::new();
    let mut cursor = 0;
    while let Some(open) = content[cursor..].find("{{") {
        let start = cursor + open;
        let Some(close) = content[start..].find("}}") else {
            break;
        };
        let body = &content[start + 2..start + close];
        let Some((kind, name)) = body.split_once(':') else {
            cursor = start + close + 2;
            continue;
        };
        if matches!(kind, "example" | "code")
            && !name.is_empty()
            && name
                .chars()
                .all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '-')
        {
            found.push((start, kind.to_string(), name.to_string()));
        }
        cursor = start + close + 2;
    }
    found
}
