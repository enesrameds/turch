//! CLI regressions that need a real `turch` process.
//!
//! These are ignored while the findings are open. Run them explicitly with:
//!   cargo test --manifest-path lab/Cargo.toml --test cli_regressions -- --ignored
//!
//! If the debug binary has not been built the test returns early; the Lab never
//! builds or edits production code from here.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

static NEXT: AtomicUsize = AtomicUsize::new(0);

fn turch_binary() -> Option<PathBuf> {
    let name = if cfg!(windows) { "turch.exe" } else { "turch" };
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("target")
        .join("debug")
        .join(name);
    path.exists().then_some(path)
}

fn temp_dir(label: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "turch_lab_cli_{label}_{}_{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::SeqCst)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// W2-003: `check --vm` must either reject `--vm` or actually validate the VM.
/// A program the VM rejects (structures) must not report success.
#[test]
#[ignore = "open W2-003: turch check --vm silently ignores --vm"]
fn check_vm_does_not_report_success_for_a_vm_unsupported_program() {
    let Some(binary) = turch_binary() else {
        eprintln!("skipping: debug turch binary is not built");
        return;
    };
    let dir = temp_dir("check_vm");
    let file = dir.join("main.turch");
    std::fs::write(
        &file,
        "struct P {\n    x: Int,\n}\nlet p = P { x: 1 }\nprint(p.x)\n",
    )
    .unwrap();
    let output = Command::new(&binary)
        .arg("check")
        .arg("--vm")
        .arg(&file)
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        !output.status.success(),
        "check --vm reported success for a VM-unsupported program\nstdout: {stdout}\nstderr: {stderr}"
    );
    std::fs::remove_dir_all(&dir).ok();
}

/// W2-002: after adding a dependency to `turch.pkg`, `deps --check` must not
/// say the dependencies are up to date.
#[test]
#[ignore = "open W2-002: deps --check ignores dependencies added to the manifest"]
fn deps_check_detects_a_dependency_added_to_the_manifest() {
    let Some(binary) = turch_binary() else {
        eprintln!("skipping: debug turch binary is not built");
        return;
    };
    let root = temp_dir("deps_added");
    for name in ["one", "two"] {
        let dependency = root.join(name);
        std::fs::create_dir_all(&dependency).unwrap();
        std::fs::write(
            dependency.join("turch.pkg"),
            format!("name = {name}\nversion = 0.1.0\n"),
        )
        .unwrap();
        std::fs::write(
            dependency.join(format!("{name}.turch")),
            "fn value() -> Int { return 1 }\n",
        )
        .unwrap();
    }
    std::fs::write(
        root.join("turch.pkg"),
        "name = app\nversion = 0.1.0\ndependency one = \"one\"\n",
    )
    .unwrap();
    std::fs::write(root.join("main.turch"), "print(1)\n").unwrap();

    let first = Command::new(&binary)
        .arg("deps")
        .arg(&root)
        .output()
        .unwrap();
    assert!(first.status.success(), "initial deps should succeed");

    std::fs::write(
        root.join("turch.pkg"),
        "name = app\nversion = 0.1.0\ndependency one = \"one\"\ndependency two = \"two\"\n",
    )
    .unwrap();
    let check = Command::new(&binary)
        .arg("deps")
        .arg("--check")
        .arg(&root)
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&check.stdout);
    let stderr = String::from_utf8_lossy(&check.stderr);
    assert!(
        !check.status.success(),
        "deps --check accepted a stale lock after adding a dependency\nstdout: {stdout}\nstderr: {stderr}"
    );
    std::fs::remove_dir_all(&root).ok();
}

/// New finding (2026-12-16): a failed `turch add` (constraint conflict) leaves
/// the dependency in the manifest even though the command exits 1.
#[test]
#[ignore = "open: failed turch add does not roll back the manifest"]
fn failed_add_does_not_modify_the_manifest() {
    let Some(binary) = turch_binary() else {
        eprintln!("skipping: debug turch binary is not built");
        return;
    };
    let root = temp_dir("add_rollback");
    let helper = root.join("helper");
    std::fs::create_dir_all(&helper).unwrap();
    std::fs::write(helper.join("turch.pkg"), "name = helper\nversion = 1.4.2\n").unwrap();
    std::fs::write(
        helper.join("helper.turch"),
        "fn value() -> Int { return 1 }\n",
    )
    .unwrap();
    let manifest = root.join("turch.pkg");
    let original = "name = app\nversion = 0.1.0\n";
    std::fs::write(&manifest, original).unwrap();

    let output = Command::new(&binary)
        .current_dir(&root)
        .args(["add", "helper", "helper", "^2.0"])
        .output()
        .unwrap();
    assert!(!output.status.success(), "conflicting add should fail");
    assert_eq!(
        std::fs::read_to_string(&manifest).unwrap(),
        original,
        "a failed add must not leave a half-written dependency"
    );
    std::fs::remove_dir_all(&root).ok();
}
