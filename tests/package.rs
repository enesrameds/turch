//! Local dependency prototype tests: manifests, transitive resolution, lock
//! integrity, cycles, and missing dependencies.

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use turch::package::{resolve, verify_lock, write_lock, Manifest};

static NEXT_ID: AtomicU64 = AtomicU64::new(0);

struct Project {
    root: PathBuf,
}

impl Project {
    fn new() -> Self {
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!("turch_pkg_{}_{}", std::process::id(), id));
        fs::create_dir_all(&root).unwrap();
        Self { root }
    }

    fn write(&self, relative: &str, contents: &str) -> PathBuf {
        let path = self.root.join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, contents).unwrap();
        path
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn app(project: &Project) -> PathBuf {
    fs::create_dir_all(project.root.join("app")).unwrap();
    project.root.join("app")
}

#[test]
fn resolves_transitively_and_writes_a_lock() {
    let project = Project::new();
    let app = app(&project);
    project.write(
        "app/turch.pkg",
        "name = app\ndependency helper = ../helper\n",
    );
    project.write(
        "helper/turch.pkg",
        "name = helper\ndependency util = ../util\n",
    );
    project.write(
        "helper/helper.turch",
        "fn double(x: Int) -> Int { return x * 2 }\n",
    );
    project.write("util/turch.pkg", "name = util\n");
    project.write("util/util.turch", "fn one() -> Int { return 1 }\n");

    let resolved = resolve(&app).unwrap();
    let names: Vec<&str> = resolved.iter().map(|entry| entry.name.as_str()).collect();
    assert_eq!(names, vec!["helper", "util"]);
    write_lock(&app, &resolved).unwrap();
    assert!(verify_lock(&app).unwrap().is_empty());
}

#[test]
fn lock_check_detects_content_drift() {
    let project = Project::new();
    let app = app(&project);
    project.write(
        "app/turch.pkg",
        "name = app\ndependency helper = ../helper\n",
    );
    project.write("helper/turch.pkg", "name = helper\n");
    project.write("helper/helper.turch", "fn one() -> Int { return 1 }\n");
    let resolved = resolve(&app).unwrap();
    write_lock(&app, &resolved).unwrap();
    assert!(verify_lock(&app).unwrap().is_empty());

    project.write("helper/helper.turch", "fn one() -> Int { return 2 }\n");
    assert_eq!(verify_lock(&app).unwrap(), vec!["helper".to_owned()]);
}

#[test]
fn cycles_are_rejected() {
    let project = Project::new();
    let app = app(&project);
    project.write("app/turch.pkg", "name = app\ndependency a = ../a\n");
    project.write("a/turch.pkg", "name = a\ndependency app = ../app\n");
    let errors = resolve(&app).unwrap_err();
    assert!(errors.contains("cycle"), "{errors}");
}

#[test]
fn missing_dependencies_are_reported() {
    let project = Project::new();
    let app = app(&project);
    project.write("app/turch.pkg", "name = app\ndependency ghost = ../ghost\n");
    let errors = resolve(&app).unwrap_err();
    assert!(errors.contains("ghost"), "{errors}");
}

#[test]
fn one_name_cannot_point_to_two_directories() {
    let project = Project::new();
    let app = app(&project);
    project.write(
        "app/turch.pkg",
        "name = app\ndependency shared = ../one\ndependency x = ../x\n",
    );
    project.write("x/turch.pkg", "name = x\ndependency shared = ../two\n");
    project.write("one/turch.pkg", "name = one\n");
    project.write("two/turch.pkg", "name = two\n");
    let errors = resolve(&app).unwrap_err();
    assert!(errors.contains("two different directories"), "{errors}");
}

#[test]
fn the_same_dependency_declared_twice_is_deduplicated() {
    let project = Project::new();
    let app = app(&project);
    project.write(
        "app/turch.pkg",
        "name = app\ndependency helper = ../helper\ndependency helper = ../helper\n",
    );
    project.write("helper/turch.pkg", "name = helper\n");
    let resolved = resolve(&app).unwrap();
    assert_eq!(resolved.len(), 1);
    assert_eq!(resolved[0].name, "helper");
}

#[test]
fn lock_check_reports_a_deleted_dependency() {
    let project = Project::new();
    let app = app(&project);
    project.write(
        "app/turch.pkg",
        "name = app\ndependency helper = ../helper\n",
    );
    project.write("helper/turch.pkg", "name = helper\n");
    project.write("helper/helper.turch", "fn one() -> Int { return 1 }\n");
    let resolved = resolve(&app).unwrap();
    write_lock(&app, &resolved).unwrap();
    assert!(verify_lock(&app).unwrap().is_empty());
    fs::remove_dir_all(project.root.join("helper")).unwrap();
    assert_eq!(verify_lock(&app).unwrap(), vec!["helper".to_owned()]);
}

#[test]
fn lock_check_without_a_lock_file_is_an_error() {
    let project = Project::new();
    let app = app(&project);
    project.write("app/turch.pkg", "name = app\n");
    assert!(verify_lock(&app).is_err());
}

#[test]
fn workspace_members_share_one_dependency_namespace() {
    let project = Project::new();
    fs::create_dir_all(project.root.join("workspace")).unwrap();
    project.write(
        "workspace/turch.pkg",
        "name = workspace\nmember app = packages/app\nmember tool = packages/tool\n",
    );
    project.write(
        "workspace/packages/app/turch.pkg",
        "name = app\ndependency shared = ../../shared\n",
    );
    project.write(
        "workspace/packages/tool/turch.pkg",
        "name = tool\ndependency shared = ../../shared\n",
    );
    project.write("workspace/shared/turch.pkg", "name = shared\n");
    project.write(
        "workspace/shared/shared.turch",
        "fn one() -> Int { return 1 }\n",
    );

    let resolved = resolve(&project.root.join("workspace")).unwrap();
    assert_eq!(resolved.len(), 1);
    assert_eq!(resolved[0].name, "shared");
}

#[test]
fn workspace_member_conflicts_are_detected() {
    let project = Project::new();
    fs::create_dir_all(project.root.join("workspace")).unwrap();
    project.write(
        "workspace/turch.pkg",
        "name = workspace\nmember app = packages/app\nmember tool = packages/tool\n",
    );
    project.write(
        "workspace/packages/app/turch.pkg",
        "name = app\ndependency shared = ../../one\n",
    );
    project.write(
        "workspace/packages/tool/turch.pkg",
        "name = tool\ndependency shared = ../../two\n",
    );
    project.write("workspace/one/turch.pkg", "name = one\n");
    project.write("workspace/two/turch.pkg", "name = two\n");
    let errors = resolve(&project.root.join("workspace")).unwrap_err();
    assert!(errors.contains("two different directories"), "{errors}");
}

#[test]
fn a_missing_workspace_member_is_reported() {
    let project = Project::new();
    fs::create_dir_all(project.root.join("workspace")).unwrap();
    project.write(
        "workspace/turch.pkg",
        "name = workspace\nmember app = packages/missing\n",
    );
    let errors = resolve(&project.root.join("workspace")).unwrap_err();
    assert!(errors.contains("Workspace member `app`"), "{errors}");
}

#[test]
fn manifests_reject_unknown_keys() {
    assert!(Manifest::parse("mystery = 1\n").is_err());
}

#[test]
fn resolved_packages_supply_imported_modules() {
    // Lab finding LAB50-007: `turch deps` resolved a package but `import`
    // could not see it.
    let project = Project::new();
    project.write(
        "app/turch.pkg",
        "name = app\ndependency helper = ../helper\n",
    );
    project.write("helper/turch.pkg", "name = helper\n");
    project.write(
        "helper/helper.turch",
        "fn double(x: Int) -> Int { return x * 2 }\n",
    );
    let main = project.write(
        "app/main.turch",
        "import helper\nprint(helper.double(21))\n",
    );
    let mut output = Vec::new();
    turch::run_file(&main, &mut output).expect("a resolved package should be importable");
    assert_eq!(String::from_utf8(output).unwrap(), "42\n");
}

#[test]
fn an_unresolved_module_still_reports_e0241() {
    let project = Project::new();
    project.write("app/turch.pkg", "name = app\n");
    let main = project.write("app/main.turch", "import ghost\nprint(1)\n");
    let errors = turch::check_file(&main).unwrap_err();
    assert!(
        errors.iter().any(|error| error.code == "E0241"),
        "{errors:?}"
    );
}

#[test]
fn the_lock_records_dependency_versions() {
    let project = Project::new();
    let app = app(&project);
    project.write(
        "app/turch.pkg",
        "name = app\nversion = 0.1.0\ndependency helper = ../helper\n",
    );
    project.write("helper/turch.pkg", "name = helper\nversion = 1.2.3\n");
    project.write("helper/helper.turch", "fn one() -> Int { return 1 }\n");
    let resolved = resolve(&app).unwrap();
    assert_eq!(resolved[0].version, "1.2.3");
    let lock = turch::package::lock_text(&resolved);
    assert!(lock.contains("package helper 1.2.3 "), "{lock}");
    write_lock(&app, &resolved).unwrap();
    assert!(verify_lock(&app).unwrap().is_empty());
}

#[test]
fn a_legacy_lock_without_versions_still_verifies() {
    let project = Project::new();
    let app = app(&project);
    project.write(
        "app/turch.pkg",
        "name = app\ndependency helper = ../helper\n",
    );
    project.write("helper/turch.pkg", "name = helper\n");
    let helper = project.root.join("helper");
    let hash = turch::package::hash_directory(&helper).unwrap();
    let legacy = format!(
        "# Generated by `turch deps`. Do not edit.\npackage helper {} {:016x}\n",
        helper.display(),
        hash
    );
    std::fs::write(app.join("turch.lock"), legacy).unwrap();
    assert!(verify_lock(&app).unwrap().is_empty());
}

#[test]
fn version_constraints_are_parsed_and_checked() {
    use turch::package::{parse_version, version_satisfies};
    assert_eq!(parse_version("1.2.3"), Ok((1, 2, 3)));
    assert_eq!(parse_version("v2"), Ok((2, 0, 0)));
    assert!(parse_version("1.x").is_err());
    assert!(parse_version("").is_err());

    assert_eq!(version_satisfies("1.2.3", "=1.2.3"), Ok(true));
    assert_eq!(version_satisfies("1.2.4", "=1.2.3"), Ok(false));
    assert_eq!(version_satisfies("1.9.0", "^1.2.3"), Ok(true));
    assert_eq!(version_satisfies("2.0.0", "^1.2.3"), Ok(false));
    assert_eq!(version_satisfies("1.2.9", "~1.2"), Ok(true));
    assert_eq!(version_satisfies("1.3.0", "~1.2"), Ok(false));
    assert_eq!(version_satisfies("2.0.0", ">=1.5"), Ok(true));
    assert_eq!(version_satisfies("1.0.0", ">1.0.0"), Ok(false));
    assert_eq!(version_satisfies("1.0.0", "<=1.0.0"), Ok(true));
    assert_eq!(version_satisfies("1.0.0", "<1.0.1"), Ok(true));
    assert!(version_satisfies("1.0.0", "!!1").is_err());
}

#[test]
fn resolution_enforces_version_constraints() {
    let project = Project::new();
    let app = app(&project);
    project.write(
        "app/turch.pkg",
        "name = app\ndependency helper = ../helper ^1.0\n",
    );
    project.write("helper/turch.pkg", "name = helper\nversion = 1.4.2\n");
    let resolved = resolve(&app).unwrap();
    assert_eq!(resolved[0].version, "1.4.2");

    project.write(
        "app/turch.pkg",
        "name = app\ndependency helper = ../helper ^2.0\n",
    );
    let errors = resolve(&app).unwrap_err();
    assert!(errors.contains("requires `^2.0`"), "{errors}");
}

#[test]
fn a_constraint_without_a_declared_version_is_an_error() {
    let project = Project::new();
    let app = app(&project);
    project.write(
        "app/turch.pkg",
        "name = app\ndependency helper = ../helper >=1.0\n",
    );
    project.write("helper/turch.pkg", "name = helper\n");
    let errors = resolve(&app).unwrap_err();
    assert!(errors.contains("has no version"), "{errors}");
}

#[test]
fn all_constraints_on_a_dependency_must_hold() {
    // The root wants ^1.0, a workspace member wants ^2.0, the package is 1.4.2.
    let project = Project::new();
    fs::create_dir_all(project.root.join("workspace")).unwrap();
    project.write(
        "workspace/turch.pkg",
        "name = workspace\ndependency helper = ../helper ^1.0\nmember app = packages/app\n",
    );
    project.write(
        "workspace/packages/app/turch.pkg",
        "name = app\ndependency helper = ../../../helper ^2.0\n",
    );
    project.write("helper/turch.pkg", "name = helper\nversion = 1.4.2\n");
    let errors = resolve(&project.root.join("workspace")).unwrap_err();
    assert!(errors.contains("requires `^2.0`"), "{errors}");
    assert!(errors.contains("1.4.2"), "{errors}");
}

#[test]
fn compatible_constraints_from_several_manifests_resolve() {
    let project = Project::new();
    fs::create_dir_all(project.root.join("workspace")).unwrap();
    project.write(
        "workspace/turch.pkg",
        "name = workspace\ndependency helper = ../helper >=1.0\nmember app = packages/app\n",
    );
    project.write(
        "workspace/packages/app/turch.pkg",
        "name = app\ndependency helper = ../../../helper ^1.2\n",
    );
    project.write("helper/turch.pkg", "name = helper\nversion = 1.4.2\n");
    let resolved = resolve(&project.root.join("workspace")).unwrap();
    assert_eq!(resolved.len(), 1);
    assert_eq!(resolved[0].version, "1.4.2");
}

#[test]
fn version_selection_picks_the_highest_compatible() {
    use turch::package::select_version;
    let candidates = vec!["1.2.0".to_owned(), "1.4.2".to_owned(), "2.0.0".to_owned()];
    assert_eq!(
        select_version(&candidates, &["^1.0".to_owned()]).unwrap(),
        Some("1.4.2".to_owned())
    );
    assert_eq!(
        select_version(&candidates, &["^1.0".to_owned(), ">=1.4".to_owned()]).unwrap(),
        Some("1.4.2".to_owned())
    );
    assert_eq!(
        select_version(&candidates, &["^1.0".to_owned(), "^2.0".to_owned()]).unwrap(),
        None
    );
    assert_eq!(
        select_version(&candidates, &["~1.2".to_owned()]).unwrap(),
        Some("1.2.0".to_owned())
    );
    assert!(select_version(&candidates, &["!!1".to_owned()]).is_err());
}

#[test]
fn manifest_dependencies_can_be_added_and_removed() {
    use turch::package::{add_dependency, remove_dependency};
    let original = "name = app\nversion = 0.1.0\n";
    let added = add_dependency(original, "helper", "../helper", Some("^1.2")).unwrap();
    assert!(
        added.contains("dependency helper = ../helper ^1.2"),
        "{added}"
    );
    // The rest of the manifest is untouched.
    assert!(added.contains("name = app\nversion = 0.1.0\n"), "{added}");
    assert!(add_dependency(&added, "helper", "../helper", None).is_err());

    let removed = remove_dependency(&added, "helper").unwrap();
    assert_eq!(removed, original);
    assert!(remove_dependency(&removed, "helper").is_err());
}

#[test]
fn a_manifest_with_a_bom_loads() {
    // LAB50-004: manifests saved by Windows editors start with a BOM.
    let project = Project::new();
    let app = app(&project);
    fs::write(
        app.join("turch.pkg"),
        "\u{feff}name = app\nversion = 0.1.0\n",
    )
    .unwrap();
    let manifest = Manifest::load(&app).unwrap();
    assert_eq!(manifest.name, "app");
    assert_eq!(manifest.version, "0.1.0");
}

#[test]
fn a_quoted_dependency_path_with_spaces_resolves() {
    // LAB50-003: paths with spaces (common on Windows profiles).
    let project = Project::new();
    let app = app(&project);
    project.write(
        "app/turch.pkg",
        "name = app\ndependency helper = \"../my dependency\"\n",
    );
    project.write(
        "my dependency/turch.pkg",
        "name = helper\nversion = 1.0.0\n",
    );
    project.write(
        "my dependency/helper.turch",
        "fn one() -> Int { return 1 }\n",
    );
    let resolved = resolve(&app).unwrap();
    assert_eq!(resolved.len(), 1);
    assert!(resolved[0].path.ends_with("my dependency"));
}

#[test]
fn the_lock_round_trips_paths_with_spaces() {
    let project = Project::new();
    let app = app(&project);
    project.write(
        "app/turch.pkg",
        "name = app\ndependency helper = \"../my dependency\"\n",
    );
    project.write(
        "my dependency/turch.pkg",
        "name = helper\nversion = 1.0.0\n",
    );
    project.write(
        "my dependency/helper.turch",
        "fn one() -> Int { return 1 }\n",
    );
    let resolved = resolve(&app).unwrap();
    write_lock(&app, &resolved).unwrap();
    assert!(verify_lock(&app).unwrap().is_empty());
}

#[test]
fn a_manifest_with_a_bom_loads_and_keeps_its_entries() {
    let manifest = Manifest::parse("\u{feff}name = app\ndependency helper = ../helper\n").unwrap();
    assert_eq!(manifest.name, "app");
    assert_eq!(manifest.dependencies.len(), 1);
    assert_eq!(
        manifest.dependencies[0].path,
        Some(PathBuf::from("../helper"))
    );
}

#[test]
fn a_versioned_legacy_lock_still_verifies() {
    // Backward compatibility: locks written before `lock-format 2` had
    // `package <name> <version> <path> <hash>`.
    let project = Project::new();
    let app = app(&project);
    project.write(
        "app/turch.pkg",
        "name = app\ndependency helper = ../helper\n",
    );
    project.write("helper/turch.pkg", "name = helper\nversion = 1.2.3\n");
    let helper = project.root.join("helper");
    let hash = turch::package::hash_directory(&helper).unwrap();
    let legacy = format!(
        "# Generated by `turch deps`. Do not edit.\npackage helper 1.2.3 {} {:016x}\n",
        helper.display(),
        hash
    );
    fs::write(app.join("turch.lock"), legacy).unwrap();
    assert!(verify_lock(&app).unwrap().is_empty());
}

#[test]
fn dependency_names_must_be_turch_identifiers() {
    // Lab finding LAB-LIVE-033.
    use turch::package::add_dependency;
    let manifest = "name = app\n";
    assert!(add_dependency(manifest, "my-dep", "../helper", None).is_err());
    assert!(add_dependency(manifest, "1helper", "../helper", None).is_err());
    assert!(add_dependency(manifest, "helper", "../helper", None).is_ok());
    assert!(add_dependency(manifest, "_helper", "../helper", None).is_ok());
    assert!(add_dependency(manifest, "café", "../helper", None).is_ok());
}

#[test]
fn a_local_index_resolves_the_highest_matching_version() {
    use turch::package::PackageIndex;
    let index = PackageIndex::parse(
        "# local index\npackage helper 1.2.0 ../helper-1.2\npackage helper 1.4.2 ../helper-1.4\npackage helper 2.0.0 ../helper-2.0\npackage other 0.1.0 ../other\n",
    )
    .unwrap();
    assert_eq!(index.candidates("helper").len(), 3);
    let chosen = index
        .resolve("helper", &["^1.0".to_owned()])
        .unwrap()
        .unwrap();
    assert_eq!(chosen.version, "1.4.2");
    assert_eq!(chosen.path, std::path::PathBuf::from("../helper-1.4"));

    let none = index
        .resolve("helper", &["^1.0".to_owned(), "^2.0".to_owned()])
        .unwrap();
    assert!(none.is_none());
    assert!(index.resolve("ghost", &[]).unwrap().is_none());
    assert!(index.resolve("helper", &["nope".to_owned()]).is_err());
}

#[test]
fn a_malformed_index_is_rejected() {
    use turch::package::PackageIndex;
    assert!(PackageIndex::parse("package helper\n").is_err());
    assert!(PackageIndex::parse("package helper 1.0\n").is_err());
    assert!(PackageIndex::parse("package helper x.y ../helper\n").is_err());
}

#[test]
fn a_package_is_cached_once_and_reused() {
    use turch::package::{cache_package, IndexEntry};
    let project = Project::new();
    project.write("source/lib.turch", "fn one() -> Int { return 1 }\n");
    project.write("source/nested/data.txt", "payload\n");
    let cache = project.root.join("cache");
    let entry = IndexEntry {
        name: "helper".to_owned(),
        version: "1.0.0".to_owned(),
        path: project.root.join("source"),
    };
    let first = cache_package(&entry, &cache).unwrap();
    assert!(first.join("lib.turch").is_file());
    assert!(first.join("nested/data.txt").is_file());
    // A marker proves the second call reuses the copy instead of recopying.
    std::fs::write(first.join("marker.txt"), "kept").unwrap();
    let second = cache_package(&entry, &cache).unwrap();
    assert_eq!(first, second);
    assert!(second.join("marker.txt").is_file());
}

#[test]
fn index_dependencies_resolve_through_the_cache() {
    let project = Project::new();
    project.write("app/turch.pkg", "name = app\ndependency helper = ^1.0\n");
    project.write(
        "app/turch.index",
        "package helper 1.2.0 ../helper-1.2\npackage helper 1.4.2 ../helper-1.4\n",
    );
    project.write("helper-1.4/turch.pkg", "name = helper\nversion = 1.4.2\n");
    project.write(
        "helper-1.4/helper.turch",
        "fn double(x: Int) -> Int { return x * 2 }\n",
    );
    let main = project.write(
        "app/main.turch",
        "import helper\nprint(helper.double(21))\n",
    );
    let mut output = Vec::new();
    turch::run_file(&main, &mut output).expect("an index dependency should be importable");
    assert_eq!(String::from_utf8(output).unwrap(), "42\n");
    let cache = project
        .root
        .join("app/.turch/cache/helper/1.4.2/helper.turch");
    assert!(cache.is_file(), "{}", cache.display());
}

#[test]
fn an_index_dependency_without_a_matching_version_fails() {
    let project = Project::new();
    let app = app(&project);
    project.write("app/turch.pkg", "name = app\ndependency helper = ^9.0\n");
    project.write("app/turch.index", "package helper 1.4.2 ../helper\n");
    project.write("helper/turch.pkg", "name = helper\nversion = 1.4.2\n");
    let errors = resolve(&app).unwrap_err();
    assert!(errors.contains("No version of `helper`"), "{errors}");
}

#[test]
fn lock_check_detects_a_dependency_added_to_the_manifest() {
    // Lab W2-002: --check only re-hashed the recorded entries.
    let project = Project::new();
    let app = app(&project);
    project.write("app/turch.pkg", "name = app\n");
    let resolved = resolve(&app).unwrap();
    write_lock(&app, &resolved).unwrap();
    assert!(verify_lock(&app).unwrap().is_empty());

    project.write(
        "app/turch.pkg",
        "name = app\ndependency helper = ../helper\n",
    );
    project.write("helper/turch.pkg", "name = helper\n");
    assert_eq!(verify_lock(&app).unwrap(), vec!["helper".to_owned()]);
}

#[test]
fn lock_check_detects_a_changed_dependency_path() {
    let project = Project::new();
    let app = app(&project);
    project.write("app/turch.pkg", "name = app\ndependency helper = ../one\n");
    project.write("one/turch.pkg", "name = helper\n");
    project.write("two/turch.pkg", "name = helper\n");
    let resolved = resolve(&app).unwrap();
    write_lock(&app, &resolved).unwrap();
    assert!(verify_lock(&app).unwrap().is_empty());

    project.write("app/turch.pkg", "name = app\ndependency helper = ../two\n");
    assert_eq!(verify_lock(&app).unwrap(), vec!["helper".to_owned()]);
}
