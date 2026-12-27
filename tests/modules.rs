use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use turch::{check_file, run_file};

static NEXT_DIR: AtomicU64 = AtomicU64::new(0);

struct Project {
    root: PathBuf,
}

impl Project {
    fn new() -> Self {
        let id = NEXT_DIR.fetch_add(1, Ordering::Relaxed);
        let root =
            std::env::temp_dir().join(format!("turch_modules_{}_{}", std::process::id(), id));
        fs::create_dir_all(&root).unwrap();
        Self { root }
    }

    fn write(&self, name: &str, contents: &str) -> PathBuf {
        let path = self.root.join(name);
        fs::write(&path, contents).unwrap();
        path
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

#[test]
fn imports_functions_from_a_local_module() {
    let project = Project::new();
    project.write(
        "helper.turch",
        "fn double(x: Int) -> Int { return x * 2 }\n",
    );
    let main = project.write("main.turch", "import helper\nprint(helper.double(21))\n");

    let mut output = Vec::new();
    run_file(&main, &mut output).expect("module program should run");
    assert_eq!(String::from_utf8(output).unwrap(), "42\n");
    assert!(check_file(&main).is_ok());
}

#[test]
fn modules_can_import_other_modules() {
    let project = Project::new();
    project.write("b.turch", "fn ping() -> Int { return 1 }\n");
    project.write(
        "a.turch",
        "import b\nfn twice(x: Int) -> Int { return b.ping() + x }\n",
    );
    let main = project.write(
        "main.turch",
        "import a\nprint(a.twice(41))\nprint(b.ping())\n",
    );
    let mut output = Vec::new();
    run_file(&main, &mut output).expect("transitive imports should run");
    assert_eq!(String::from_utf8(output).unwrap(), "42\n1\n");
    assert!(check_file(&main).is_ok());
}

#[test]
fn a_module_can_use_the_standard_library() {
    let project = Project::new();
    project.write(
        "helper.turch",
        "import math\nfn magnitude(x: Int) -> Int { return math.abs(x) }\n",
    );
    let main = project.write("main.turch", "import helper\nprint(helper.magnitude(-5))\n");
    let mut output = Vec::new();
    run_file(&main, &mut output).expect("module stdlib imports should run");
    assert_eq!(String::from_utf8(output).unwrap(), "5\n");
}

#[test]
fn diamond_imports_are_loaded_once() {
    let project = Project::new();
    project.write("shared.turch", "fn value() -> Int { return 1 }\n");
    project.write(
        "a.turch",
        "import shared\nfn from_a() -> Int { return shared.value() }\n",
    );
    project.write(
        "b.turch",
        "import shared\nfn from_b() -> Int { return shared.value() + 1 }\n",
    );
    let main = project.write(
        "main.turch",
        "import a\nimport b\nprint(a.from_a())\nprint(b.from_b())\n",
    );
    let mut output = Vec::new();
    run_file(&main, &mut output).expect("diamond imports should run");
    assert_eq!(String::from_utf8(output).unwrap(), "1\n2\n");
}

#[test]
fn conflicting_module_aliases_are_rejected() {
    let project = Project::new();
    project.write("first.turch", "fn one() -> Int { return 1 }\n");
    project.write("second.turch", "fn two() -> Int { return 2 }\n");
    project.write(
        "a.turch",
        "import first as shared\nfn from_a() -> Int { return shared.one() }\n",
    );
    let main = project.write(
        "main.turch",
        "import a\nimport second as shared\nprint(a.from_a())\n",
    );
    let errors = check_file(&main).unwrap_err();
    assert!(errors.iter().any(|error| error.code == "E0207"));
}

#[test]
fn import_aliases_work() {
    let project = Project::new();
    project.write(
        "words.turch",
        "fn shout(s: String) -> String { return s + \"!\" }\n",
    );
    let main = project.write(
        "main.turch",
        "import words as text\nprint(text.shout(\"hi\"))\n",
    );
    let mut output = Vec::new();
    run_file(&main, &mut output).unwrap();
    assert_eq!(String::from_utf8(output).unwrap(), "hi!\n");
}

#[test]
fn missing_module_reports_a_useful_error() {
    let project = Project::new();
    let main = project.write("main.turch", "import missing\n");
    let diagnostics = check_file(&main).unwrap_err();
    assert_eq!(diagnostics[0].code, "E0241");
    assert!(diagnostics[0].message.contains("missing"));
}

#[test]
fn a_module_importing_itself_is_a_cycle() {
    let project = Project::new();
    let main = project.write("main.turch", "import main\nprint(1)\n");
    let errors = check_file(&main).unwrap_err();
    assert!(
        errors.iter().any(|error| error.code == "E0240"),
        "{errors:?}"
    );
}

#[test]
fn circular_imports_are_detected() {
    let project = Project::new();
    project.write("a.turch", "import b\n");
    project.write("b.turch", "import a\n");
    let main = project.write("main.turch", "import a\n");
    let diagnostics = check_file(&main).unwrap_err();
    assert!(diagnostics.iter().any(|error| error.code == "E0240"));
}

#[test]
fn module_diagnostics_keep_their_position() {
    // Lab finding LAB-LIVE-007: line and column were dropped.
    let project = Project::new();
    project.write(
        "helper.turch",
        "fn broken() -> Int {\n    return \"s\"\n}\n",
    );
    let main = project.write("main.turch", "import helper\nprint(helper.broken())\n");
    let errors = check_file(&main).unwrap_err();
    let note = errors[0]
        .notes
        .iter()
        .find(|note| note.contains("in module `helper`"))
        .expect("a module note");
    // helper.turch line 2, column 12 (the string), 1-based.
    assert!(note.contains(":2:12"), "{note}");
}
