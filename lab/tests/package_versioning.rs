//! Independent checks of Core's new package-versioning primitives
//! (`version_satisfies`, `select_version`, `add_dependency`,
//! `remove_dependency`, and constraint-aware resolution).

use std::sync::atomic::{AtomicUsize, Ordering};

use turch::package::{
    add_dependency, remove_dependency, resolve, select_version, version_satisfies, Manifest,
};

static NEXT: AtomicUsize = AtomicUsize::new(0);

fn temp_dir(label: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "turch_lab_versions_{label}_{}_{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::SeqCst)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn constraints_follow_the_documented_operators() {
    assert!(version_satisfies("1.4.2", "^1.0").unwrap());
    assert!(!version_satisfies("1.4.2", "^2.0").unwrap());
    assert!(version_satisfies("1.4.2", "~1.4").unwrap());
    assert!(!version_satisfies("1.4.2", "~1.2").unwrap());
    assert!(version_satisfies("1.4.2", ">=1.0").unwrap());
    assert!(!version_satisfies("1.4.2", ">1.4.2").unwrap());
    assert!(version_satisfies("1.4.2", "=1.4.2").unwrap());
    assert!(version_satisfies("1.4.2", "1.4.2").unwrap());
    assert!(version_satisfies("v1.4.2", "^1").unwrap());
    assert!(!version_satisfies("1.4.2", "^2").unwrap());
    assert!(version_satisfies("1.4.2", "not-a-version").is_err());
}

#[test]
fn select_version_takes_the_highest_satisfying_candidate() {
    let candidates = ["1.2.0", "1.4.2", "2.0.0"];
    let candidates: Vec<String> = candidates.iter().map(|value| (*value).to_owned()).collect();
    assert_eq!(
        select_version(&candidates, &["^1.0".to_owned()]).unwrap(),
        Some("1.4.2".to_owned())
    );
    assert_eq!(
        select_version(&candidates, &["~1.2".to_owned()]).unwrap(),
        Some("1.2.0".to_owned())
    );
    assert_eq!(
        select_version(&candidates, &["^1.0".to_owned(), "^2.0".to_owned()]).unwrap(),
        None
    );
    assert!(select_version(&candidates, &["bogus".to_owned()]).is_err());
}

#[test]
fn manifest_parses_a_path_and_constraint() {
    let manifest = Manifest::parse("name = app\ndependency helper = ../helper ^1.2\n").unwrap();
    assert_eq!(manifest.dependencies.len(), 1);
    assert_eq!(
        manifest.dependencies[0].path,
        Some(std::path::PathBuf::from("../helper"))
    );
    assert_eq!(manifest.dependencies[0].constraint.as_deref(), Some("^1.2"));
}

#[test]
fn add_then_remove_restores_the_original_manifest() {
    let original = "# keep me\nname = app\nversion = 1.0.0\n";
    let added = add_dependency(original, "helper", "../helper", Some("^1.2")).unwrap();
    assert!(added.starts_with(original));
    assert!(added.contains("dependency helper = ../helper ^1.2"));
    let removed = remove_dependency(&added, "helper").unwrap();
    assert_eq!(removed, original);
    assert!(add_dependency(&added, "helper", "../other", None).is_err());
    assert!(remove_dependency(original, "helper").is_err());
}

#[test]
fn resolution_enforces_the_declared_constraint() {
    let root = temp_dir("resolve");
    let dependency = root.join("helper");
    std::fs::create_dir_all(&dependency).unwrap();
    std::fs::write(
        dependency.join("turch.pkg"),
        "name = helper\nversion = 1.4.2\n",
    )
    .unwrap();
    std::fs::write(
        dependency.join("helper.turch"),
        "fn value() -> Int { return 1 }\n",
    )
    .unwrap();

    std::fs::write(
        root.join("turch.pkg"),
        "name = app\ndependency helper = helper ^1.0\n",
    )
    .unwrap();
    let resolved = resolve(&root).unwrap();
    assert_eq!(resolved[0].version, "1.4.2");

    std::fs::write(
        root.join("turch.pkg"),
        "name = app\ndependency helper = helper ^2.0\n",
    )
    .unwrap();
    let error = resolve(&root).unwrap_err();
    assert!(error.contains("^2.0"), "{error}");
    std::fs::remove_dir_all(&root).ok();
}

#[test]
fn quoted_path_with_constraint_round_trips() {
    let manifest = Manifest::parse("dependency helper = \"my dependency\" ^1.0\n").unwrap();
    assert_eq!(
        manifest.dependencies[0].path,
        Some(std::path::PathBuf::from("my dependency"))
    );
    assert_eq!(manifest.dependencies[0].constraint.as_deref(), Some("^1.0"));
}
