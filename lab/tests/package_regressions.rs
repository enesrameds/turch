//! Package-manager edge-case regressions.
//!
//! These cases were confirmed defects (whitespace-delimited lock paths and a
//! rejected UTF-8 BOM) and now run as permanent regressions after the fixes.

use std::sync::atomic::{AtomicUsize, Ordering};

use turch::package::{resolve, verify_lock, write_lock};

static NEXT: AtomicUsize = AtomicUsize::new(0);

fn temp_dir(label: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "turch_lab_pkg_{label}_{}_{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::SeqCst)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn write(path: &std::path::Path, text: &str) {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).unwrap();
    }
    std::fs::write(path, text).unwrap();
}

#[test]
fn lockfile_round_trips_paths_with_spaces() {
    let root = temp_dir("space_root");
    let dependency = root.join("my dependency");
    write(
        &dependency.join("turch.pkg"),
        "name = helper\nversion = 0.1.0\n",
    );
    write(
        &dependency.join("lib.turch"),
        "fn value() -> Int { return 7 }\n",
    );
    write(
        &root.join("turch.pkg"),
        "name = app\nversion = 0.1.0\ndependency helper = \"my dependency\"\n",
    );

    let resolved = resolve(&root).expect("dependency should resolve");
    write_lock(&root, &resolved).expect("lock should be written");
    let drifted = verify_lock(&root).expect("lock with a space-containing path should parse");
    assert!(drifted.is_empty(), "unexpected drift: {drifted:?}");

    std::fs::remove_dir_all(&root).ok();
}

#[test]
fn manifest_accepts_a_utf8_bom() {
    let root = temp_dir("bom");
    let text = "\u{feff}name = app\nversion = 0.1.0\n";
    std::fs::write(root.join("turch.pkg"), text).unwrap();
    let resolved = resolve(&root).expect("a BOM-prefixed manifest should load");
    assert!(resolved.is_empty());
    std::fs::remove_dir_all(&root).ok();
}
