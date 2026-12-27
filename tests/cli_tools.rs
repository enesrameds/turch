use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_ID: AtomicU64 = AtomicU64::new(0);

struct Source {
    path: PathBuf,
}

impl Source {
    fn new(contents: &str) -> Self {
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("turch_tools_{}_{}.turch", std::process::id(), id));
        fs::write(&path, contents).unwrap();
        Self { path }
    }
}

impl Drop for Source {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
        let _ = fs::remove_file(self.path.with_extension("tbc"));
    }
}

/// `turch native` writes `.exe` on Windows and `.out` elsewhere
/// (see `native_command` in `src/cli.rs`).
fn native_executable(source: &Source) -> PathBuf {
    source
        .path
        .with_extension(if cfg!(windows) { "exe" } else { "out" })
}

fn cli(args: &[&str]) -> (i32, String, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_turch"))
        .args(args)
        .output()
        .unwrap();
    (
        output.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&output.stdout).replace("\r\n", "\n"),
        String::from_utf8_lossy(&output.stderr).replace("\r\n", "\n"),
    )
}

#[test]
fn build_writes_a_bytecode_listing() {
    let source = Source::new("print(1 + 2)\n");
    let path = source.path.to_string_lossy();
    let (code, stdout, stderr) = cli(&["build", &path]);
    assert_eq!(code, 0, "{stderr}");
    assert!(stdout.contains("Wrote"));
    let listing = fs::read_to_string(source.path.with_extension("tbc")).unwrap();
    assert!(listing.contains(".chunk main"));
    assert!(listing.contains("PushInt"));
}

#[test]
fn run_with_vm_flag_executes_source() {
    let source = Source::new("print(2 + 3 * 4)\n");
    let path = source.path.to_string_lossy();
    let (code, stdout, stderr) = cli(&["run", "--vm", &path]);
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(stdout, "14\n");
}

#[test]
fn fmt_updates_indentation() {
    let source = Source::new("if true {\nprint(1)\n}\n");
    let path = source.path.to_string_lossy();
    let (code, stdout, stderr) = cli(&["fmt", &path]);
    assert_eq!(code, 0, "{stderr}");
    assert!(stdout.contains("Formatted"));
    assert_eq!(
        fs::read_to_string(&source.path).unwrap(),
        "if true {\n    print(1)\n}\n"
    );
}

#[test]
fn testing_module_assertions_work() {
    let source = Source::new(
        "import testing\n\nfn test_ok() -> Bool {\n    testing.assert(1 + 1 == 2)\n    testing.assert_eq(4, 2 + 2)\n    testing.assert_eq_str(\"ab\", \"a\" + \"b\")\n    return true\n}\n",
    );
    let path = source.path.to_string_lossy();
    let (code, stdout, _stderr) = cli(&["test", &path]);
    assert_eq!(code, 0);
    assert!(stdout.contains("PASS: test_ok"));
}

#[test]
fn failing_assertion_fails_the_run() {
    let source = Source::new(
        "import testing\n\nfn test_bad() -> Bool {\n    testing.assert_eq(2 + 2, 5)\n    return true\n}\n",
    );
    let path = source.path.to_string_lossy();
    let (code, _stdout, stderr) = cli(&["test", &path]);
    assert_eq!(code, 1);
    assert!(stderr.contains("E0338"));
    assert!(stderr.contains("expected 5, found 4"));
}

#[test]
fn test_command_runs_test_functions() {
    let source = Source::new(
        "fn test_add() -> Bool { return 1 + 1 == 2 }\nfn test_bad() -> Bool { return false }\n",
    );
    let path = source.path.to_string_lossy();
    let (code, stdout, _stderr) = cli(&["test", &path]);
    assert_eq!(code, 1);
    assert!(stdout.contains("PASS: test_add"));
    assert!(stdout.contains("FAIL: test_bad"));
}

#[test]
fn build_output_is_deterministic() {
    let source = Source::new(
        "fn alpha() -> Int { return 1 }\nfn beta(n: Int) -> Int {\n    if n > 0 {\n        return beta(n - 1)\n    }\n    return 0\n}\nprint(alpha() + beta(3))\n",
    );
    let path = source.path.to_string_lossy();
    let (code, first, _stderr) = cli(&["build", &path]);
    assert_eq!(code, 0);
    for _ in 0..3 {
        let (code, again, _stderr) = cli(&["build", &path]);
        assert_eq!(code, 0);
        assert_eq!(again, first);
    }
    // Function chunks are listed in sorted order after `main`.
    let alpha = first.find("  alpha: max operand stack depth").unwrap();
    let beta = first.find("  beta: max operand stack depth").unwrap();
    assert!(alpha < beta, "{first}");
}

#[test]
fn vm_flag_is_positional() {
    // Lab finding LAB50-W2-003: `--vm` used to be stripped anywhere.
    let source = Source::new("import system\nprint(system.args())\nlet a = [1]\nprint(a[0])\n");
    let path = source.path.to_string_lossy();

    // Before the file: the VM runs and rejects the array with E0400.
    let (code, _stdout, stderr) = cli(&["run", "--vm", &path]);
    assert_eq!(code, 1);
    assert!(stderr.contains("E0400"), "{stderr}");

    // After the file: the interpreter runs and `--vm` is a program argument.
    let (code, stdout, stderr) = cli(&["run", &path, "--vm"]);
    assert_eq!(code, 0, "{stderr}");
    assert!(stdout.contains("[--vm]"), "{stdout}");

    // `check` has no VM mode: `--vm` before the file is the (rejected) engine flag.
    let (code, _stdout, stderr) = cli(&["check", "--vm", &path]);
    assert_eq!(code, 2);
    assert!(stderr.contains("does not use the VM"), "{stderr}");

    // After the file, `--vm` is a program argument, which `check` rejects generically.
    let (code, _stdout, stderr) = cli(&["check", &path, "--vm"]);
    assert_eq!(code, 2);
    assert!(
        stderr.contains("does not take program arguments"),
        "{stderr}"
    );
}

#[test]
fn run_passes_program_arguments() {
    let source = Source::new(
        "import system\nlet arguments = system.args()\nfor argument in arguments {\n    print(argument)\n}\nprint(arguments)\n",
    );
    let path = source.path.to_string_lossy();
    let (code, stdout, stderr) = cli(&["run", &path, "--", "alpha", "beta"]);
    assert_eq!(code, 0, "{stderr}");
    assert!(stdout.contains("alpha"), "{stdout}");
    assert!(stdout.contains("beta"), "{stdout}");
    assert!(stdout.contains("[alpha, beta]"), "{stdout}");

    // `check` does not take program arguments.
    let (code, _, _) = cli(&["check", &path, "--", "alpha"]);
    assert_eq!(code, 2);
}

#[test]
fn word_count_example_counts_a_file() {
    let app = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/wordcount.turch");
    if !app.exists() {
        eprintln!("skipping: the wordcount example is not present");
        return;
    }
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    let root = std::env::temp_dir().join(format!("turch_wc_{}_{}", std::process::id(), id));
    fs::create_dir_all(&root).unwrap();
    let sample = root.join("sample.txt");
    fs::write(&sample, "hello world\nsecond line\n").unwrap();
    let (code, stdout, stderr) = cli(&["run", &app.to_string_lossy(), &sample.to_string_lossy()]);
    assert_eq!(code, 0, "{stderr}");
    assert!(stdout.contains("lines: 2"), "{stdout}");
    assert!(stdout.contains("words: 4"), "{stdout}");
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn project_example_runs_in_a_copy() {
    let project = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/project");
    if !project.exists() {
        eprintln!("skipping: the project example is not present");
        return;
    }
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    let root = std::env::temp_dir().join(format!("turch_proj_{}_{}", std::process::id(), id));
    fs::create_dir_all(&root).unwrap();
    // Copy the example so running it cannot modify ecosystem-owned data files.
    for entry in walk(&project) {
        let relative = entry.strip_prefix(&project).unwrap();
        let target = root.join(relative);
        if entry.is_dir() {
            fs::create_dir_all(&target).unwrap();
        } else {
            fs::create_dir_all(target.parent().unwrap()).unwrap();
            fs::copy(&entry, &target).unwrap();
        }
    }
    let output = Command::new(env!("CARGO_BIN_EXE_turch"))
        .args(["run", "src/main.turch"])
        .current_dir(&root)
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{stderr}");
    assert!(stdout.contains("entries:"), "{stdout}");
    let _ = fs::remove_dir_all(&root);
}

fn walk(root: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut paths = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(path) = stack.pop() {
        paths.push(path.clone());
        if path.is_dir() {
            for entry in fs::read_dir(&path).unwrap().flatten() {
                stack.push(entry.path());
            }
        }
    }
    paths
}
#[test]
fn module_parse_errors_name_the_module() {
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    let root = std::env::temp_dir().join(format!("turch_moderr_{}_{}", std::process::id(), id));
    fs::create_dir_all(&root).unwrap();
    fs::write(root.join("helper.turch"), "fn broken( {\n").unwrap();
    let main = root.join("main.turch");
    fs::write(&main, "import helper\nprint(1)\n").unwrap();
    let (code, _stdout, stderr) = cli(&["check", &main.to_string_lossy()]);
    assert_eq!(code, 1);
    assert!(stderr.contains("while loading module"), "{stderr}");
    assert!(stderr.contains("helper.turch"), "{stderr}");
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn deps_check_exit_codes() {
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    let root = std::env::temp_dir().join(format!("turch_deps_{}_{}", std::process::id(), id));
    let app = root.join("app");
    let helper = root.join("helper");
    fs::create_dir_all(&app).unwrap();
    fs::create_dir_all(&helper).unwrap();
    fs::write(
        app.join("turch.pkg"),
        "name = app\ndependency helper = ../helper\n",
    )
    .unwrap();
    fs::write(helper.join("turch.pkg"), "name = helper\nversion = 1.0.0\n").unwrap();
    fs::write(
        helper.join("helper.turch"),
        "fn one() -> Int { return 1 }\n",
    )
    .unwrap();

    let deps = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_turch"))
            .args(args)
            .current_dir(&app)
            .output()
            .unwrap()
            .status
            .code()
    };
    assert_eq!(deps(&["deps", "--check"]), Some(2), "no lock file");
    assert_eq!(deps(&["deps"]), Some(0), "write lock");
    assert_eq!(deps(&["deps", "--check"]), Some(0), "up to date");
    fs::write(
        helper.join("helper.turch"),
        "fn one() -> Int { return 2 }\n",
    )
    .unwrap();
    assert_eq!(deps(&["deps", "--check"]), Some(1), "drifted contents");
    fs::write(app.join("turch.lock"), "# x\npackage broken line\n").unwrap();
    assert_eq!(deps(&["deps", "--check"]), Some(2), "malformed lock");
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn doc_handles_degenerate_inputs() {
    // Empty file: just the header.
    let empty = Source::new("");
    let path = empty.path.to_string_lossy();
    let (code, stdout, stderr) = cli(&["doc", &path]);
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(stdout.trim(), "# TURCH API");

    // Syntax error: a diagnostic, not a panic.
    let broken = Source::new("let x = \n");
    let path = broken.path.to_string_lossy();
    let (code, _stdout, stderr) = cli(&["doc", &path]);
    assert_eq!(code, 1);
    assert!(stderr.contains("E0102"), "{stderr}");

    // Default trait methods are rendered.
    let traits = Source::new(
        "/// A greeter.\ntrait Greeter {\n    /// Says hello.\n    fn hello(self) -> String {\n        return \"hi\"\n    }\n}\n",
    );
    let path = traits.path.to_string_lossy();
    let (code, stdout, stderr) = cli(&["doc", &path]);
    assert_eq!(code, 0, "{stderr}");
    assert!(stdout.contains("`trait Greeter`"), "{stdout}");
    assert!(stdout.contains("Says hello."), "{stdout}");
}

#[test]
fn doc_generates_markdown() {
    let source =
        Source::new("/// Doubles a value.\nfn double(x: Int) -> Int {\n    return x * 2\n}\n");
    let path = source.path.to_string_lossy();
    let (code, stdout, stderr) = cli(&["doc", &path]);
    assert_eq!(code, 0, "{stderr}");
    assert!(stdout.contains("`fn double(x: Int) -> Int`"), "{stdout}");
    assert!(stdout.contains("Doubles a value."), "{stdout}");
}

#[test]
fn fmt_is_idempotent() {
    let source = Source::new("fn  add( a:Int ,b : Int)->Int{\nreturn a+b\n}\nif true{\nlet x=1\nwhile x<3{\nx=x+1\n}\n}\n");
    let path = source.path.to_string_lossy();
    let (code, _stdout, stderr) = cli(&["fmt", &path]);
    assert_eq!(code, 0, "{stderr}");
    let first = fs::read_to_string(&source.path).unwrap();
    let (code, _stdout, stderr) = cli(&["fmt", &path]);
    assert_eq!(code, 0, "{stderr}");
    let second = fs::read_to_string(&source.path).unwrap();
    assert_eq!(first, second, "fmt must be idempotent");
    // The canonical printer normalizes spacing as well as indentation.
    assert!(first.contains("fn add(a: Int, b: Int) -> Int {"), "{first}");
}

#[test]
fn parameterized_test_functions_are_diagnosed() {
    let source = Source::new("fn test_with_param(n: Int) -> Bool { return true }\nfn test_ok() -> Bool { return true }\n");
    let path = source.path.to_string_lossy();
    let (code, stdout, stderr) = cli(&["test", &path]);
    assert_eq!(code, 1);
    assert!(stderr.contains("E0300"), "{stderr}");
    assert!(stderr.contains("must take no parameters"), "{stderr}");
    assert!(stdout.contains("PASS: test_ok"), "{stdout}");
}

#[test]
fn test_runner_reports_every_test_after_failures() {
    let source = Source::new(
        "import testing\n\nfn test_a() -> Bool {\n    testing.assert(false)\n    return true\n}\n\nfn test_b() -> Bool { return true }\n\nfn test_c() -> Bool { return false }\n",
    );
    let path = source.path.to_string_lossy();
    let (code, stdout, stderr) = cli(&["test", &path]);
    assert_eq!(code, 1);
    assert!(stdout.contains("FAIL: test_a"), "{stdout}");
    assert!(stdout.contains("PASS: test_b"), "{stdout}");
    assert!(stdout.contains("FAIL: test_c"), "{stdout}");
    assert!(stdout.contains("1 passed, 2 failed"), "{stdout}");
    assert!(stderr.contains("E0338"), "{stderr}");
}

#[test]
fn malformed_test_functions_are_diagnosed() {
    // Lab finding LAB50-013: a test_* function returning non-Bool was skipped.
    let source = Source::new("fn test_bad() -> Int { return 1 }\n");
    let path = source.path.to_string_lossy();
    let (code, _stdout, stderr) = cli(&["test", &path]);
    assert_eq!(code, 1);
    assert!(stderr.contains("E0300"), "{stderr}");

    // A well-formed test still runs alongside the malformed one.
    let source =
        Source::new("fn test_bad() -> Int { return 1 }\nfn test_ok() -> Bool { return true }\n");
    let path = source.path.to_string_lossy();
    let (code, stdout, stderr) = cli(&["test", &path]);
    assert_eq!(code, 1);
    assert!(stdout.contains("PASS: test_ok"), "{stdout}");
    assert!(stderr.contains("E0300"), "{stderr}");
}

#[test]
fn lint_reports_unreachable_code_without_failing() {
    let source = Source::new("fn f() -> Int {\n    return 1\n    print(2)\n}\n");
    let path = source.path.to_string_lossy();
    let (code, _stdout, stderr) = cli(&["lint", &path]);
    assert_eq!(code, 0);
    assert!(stderr.contains("warning[W0001]"), "{stderr}");
    assert!(stderr.contains("Unreachable statement"), "{stderr}");
}

#[test]
fn lint_is_quiet_on_clean_code() {
    let source = Source::new("fn f() -> Int {\n    return 1\n}\n");
    let path = source.path.to_string_lossy();
    let (code, stdout, _stderr) = cli(&["lint", &path]);
    assert_eq!(code, 0);
    assert!(stdout.contains("No lint warnings"));
}

#[test]
fn native_builds_and_runs_an_executable() {
    if std::process::Command::new("gcc")
        .arg("--version")
        .output()
        .is_err()
    {
        eprintln!("skipping: gcc is not installed");
        return;
    }
    let source = Source::new(
        "let total = 0\nlet i = 0\nwhile i < 5 {\n    total = total + i\n    i = i + 1\n}\nprint(total)\n",
    );
    let path = source.path.to_string_lossy();
    let (code, stdout, stderr) = cli(&["native", &path]);
    assert_eq!(code, 0, "stderr: {stderr}");
    assert!(stdout.contains("Built"), "{stdout}");

    let executable = native_executable(&source);
    let output = std::process::Command::new(&executable).output().unwrap();
    assert_eq!(String::from_utf8_lossy(&output.stdout).trim(), "10");
    let _ = std::fs::remove_file(&executable);
    let _ = std::fs::remove_file(source.path.with_extension("native.c"));
}

#[test]
fn host_files_without_turch_blocks_run_normally() {
    if Command::new("node").arg("--version").output().is_err() {
        eprintln!("skipping: node is not installed");
        return;
    }
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    let root = std::env::temp_dir().join(format!("turch_plain_{}_{}", std::process::id(), id));
    fs::create_dir_all(&root).unwrap();
    let script = root.join("plain.js");
    fs::write(
        &script,
        "console.log(\"hello from host\");\nprocess.exit(3);\n",
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_turch"))
        .args(["polyglot", "run", &script.to_string_lossy()])
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("hello from host"), "{stdout}");
    // The host exit code is propagated.
    assert_eq!(output.status.code(), Some(3));
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn polyglot_artifacts_do_not_clobber_other_sources() {
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    let root = std::env::temp_dir().join(format!("turch_clobber_{}_{}", std::process::id(), id));
    fs::create_dir_all(&root).unwrap();
    let block = "// @turch\nlet x = 1\n// @endturch\nconsole.log(x);\n";
    let js = root.join("demo.js");
    let mjs = root.join("demo.mjs");
    fs::write(&js, block).unwrap();
    fs::write(&mjs, block).unwrap();

    let build = |path: &std::path::Path| {
        Command::new(env!("CARGO_BIN_EXE_turch"))
            .args(["polyglot", "build", &path.to_string_lossy()])
            .output()
            .unwrap()
    };
    assert_eq!(build(&js).status.code(), Some(0));
    let output = build(&mjs);
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("was generated from `demo.js`"), "{stderr}");
    // The original source can still rebuild its own artifact.
    assert_eq!(build(&js).status.code(), Some(0));
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn native_rebuilds_only_when_sources_change() {
    if std::process::Command::new("gcc")
        .arg("--version")
        .output()
        .is_err()
    {
        eprintln!("skipping: gcc is not installed");
        return;
    }
    let source = Source::new("let total = 0\nlet i = 0\nwhile i < 3 {\n    total = total + i\n    i = i + 1\n}\nprint(total)\n");
    let path = source.path.to_string_lossy();
    let (code, first, stderr) = cli(&["native", &path]);
    assert_eq!(code, 0, "{stderr}");
    assert!(first.contains("Built"), "{first}");

    let (code, second, stderr) = cli(&["native", &path]);
    assert_eq!(code, 0, "{stderr}");
    assert!(second.contains("Up to date"), "{second}");

    // Touching the source invalidates the artifact.
    fs::write(&source.path, "print(1)\n").unwrap();
    let (code, third, stderr) = cli(&["native", &path]);
    assert_eq!(code, 0, "{stderr}");
    assert!(third.contains("Built"), "{third}");

    let _ = fs::remove_file(native_executable(&source));
    let _ = fs::remove_file(source.path.with_extension("native.c"));
}

#[test]
fn native_rejects_unsupported_programs_cleanly() {
    let source = Source::new("let values = [1, 2]\nprint(values[0])\n");
    let path = source.path.to_string_lossy();
    let (code, _stdout, stderr) = cli(&["native", &path]);
    assert_eq!(code, 1);
    assert!(
        stderr.contains("native prototype does not support"),
        "{stderr}"
    );
}

#[test]
fn backends_reports_the_capability_matrix() {
    let (code, stdout, _stderr) = cli(&["backends"]);
    assert_eq!(code, 0);
    assert!(stdout.contains("interpreter"));
    assert!(stdout.contains("vm"));
    assert!(stdout.contains("polyglot-js"));
    assert!(stdout.contains("host_bridge"));
}

#[test]
fn build_reports_operand_stack_depths() {
    let source = Source::new(
        "fn add(a: Int, b: Int) -> Int {\n    return a + b\n}\nlet x = add(1, 2) * 3\nprint(x)\n",
    );
    let path = source.path.to_string_lossy();
    let (code, stdout, _stderr) = cli(&["build", &path]);
    assert_eq!(code, 0);
    assert!(stdout.contains("main: max operand stack depth"), "{stdout}");
    assert!(stdout.contains("add: max operand stack depth"), "{stdout}");
}

#[test]
fn package_add_and_remove_commands() {
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    let root = std::env::temp_dir().join(format!("turch_addrm_{}_{}", std::process::id(), id));
    let app = root.join("app");
    let helper = root.join("helper");
    fs::create_dir_all(&app).unwrap();
    fs::create_dir_all(&helper).unwrap();
    fs::write(app.join("turch.pkg"), "name = app\nversion = 0.1.0\n").unwrap();
    fs::write(helper.join("turch.pkg"), "name = helper\nversion = 1.4.2\n").unwrap();

    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_turch"))
            .args(args)
            .current_dir(&app)
            .output()
            .unwrap()
    };
    let output = run(&["add", "helper", "../helper", "^1.0"]);
    assert_eq!(
        output.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let manifest = fs::read_to_string(app.join("turch.pkg")).unwrap();
    assert!(
        manifest.contains("dependency helper = ../helper ^1.0"),
        "{manifest}"
    );
    let lock = fs::read_to_string(app.join("turch.lock")).unwrap();
    assert!(lock.contains("helper 1.4.2"), "{lock}");

    // A conflicting constraint is rejected on refresh.
    let output = run(&["add", "other", "../helper", "^2.0"]);
    assert_eq!(output.status.code(), Some(1));
    // Undo that manifest edit for the removal check.
    let manifest = fs::read_to_string(app.join("turch.pkg")).unwrap();
    let cleaned: String = manifest
        .lines()
        .filter(|line| !line.starts_with("dependency other"))
        .map(|line| format!("{line}\n"))
        .collect();
    fs::write(app.join("turch.pkg"), cleaned).unwrap();

    let output = run(&["remove", "helper"]);
    assert_eq!(output.status.code(), Some(0));
    let manifest = fs::read_to_string(app.join("turch.pkg")).unwrap();
    assert!(!manifest.contains("helper"), "{manifest}");
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn clean_removes_only_generated_artifacts() {
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    let root = std::env::temp_dir().join(format!("turch_clean_{}_{}", std::process::id(), id));
    let nested = root.join("nested");
    fs::create_dir_all(&nested).unwrap();
    let artifacts = [
        root.join("main.tbc"),
        root.join("demo.polyglot.mjs"),
        root.join("demo.polyglot.mjs.map"),
        root.join("demo.polyglot.bridge.mjs"),
        nested.join("script.polyglot.py"),
    ];
    let sources = [
        root.join("main.turch"),
        root.join("demo.js"),
        nested.join("script.py"),
    ];
    for path in artifacts.iter().chain(sources.iter()) {
        fs::write(path, "x").unwrap();
    }

    let (code, stdout, _stderr) = cli(&["clean", &root.to_string_lossy()]);
    assert_eq!(code, 0);
    assert!(stdout.contains("Removed 5 generated file(s)."));
    for path in &artifacts {
        assert!(!path.exists(), "{} should be removed", path.display());
    }
    for path in &sources {
        assert!(path.exists(), "{} must be preserved", path.display());
    }
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn fmt_edge_cases() {
    // Empty file stays empty.
    let empty = Source::new("");
    let path = empty.path.to_string_lossy();
    assert_eq!(cli(&["fmt", &path]).0, 0);
    assert_eq!(fs::read_to_string(&empty.path).unwrap(), "");

    // A file with only comments keeps them.
    let comments = Source::new("// nothing here\n/* nor here */\n");
    let path = comments.path.to_string_lossy();
    assert_eq!(cli(&["fmt", &path]).0, 0);
    assert_eq!(
        fs::read_to_string(&comments.path).unwrap(),
        "// nothing here\n/* nor here */\n"
    );

    // Missing trailing newline is normalized.
    let nonl = Source::new("let x=1\n// trailing");
    let path = nonl.path.to_string_lossy();
    assert_eq!(cli(&["fmt", &path]).0, 0);
    assert_eq!(
        fs::read_to_string(&nonl.path).unwrap(),
        "let x = 1\n// trailing\n"
    );

    // A UTF-8 BOM is accepted (and dropped).
    let bom = Source::new("\u{feff}// c\nlet x=1\n");
    let path = bom.path.to_string_lossy();
    assert_eq!(cli(&["fmt", &path]).0, 0);
    assert_eq!(fs::read_to_string(&bom.path).unwrap(), "// c\nlet x = 1\n");
}

#[test]
fn fmt_preserves_comments() {
    let source = Source::new(
        "// keep me\nlet x=1\nfn f() -> Int {\n    // inside\n    return 1\n}\n// trailing\n",
    );
    let path = source.path.to_string_lossy();
    let (code, _stdout, stderr) = cli(&["fmt", &path]);
    assert_eq!(code, 0, "{stderr}");
    let formatted = fs::read_to_string(&source.path).unwrap();
    assert_eq!(
        formatted,
        "// keep me\nlet x = 1\nfn f() -> Int {\n    // inside\n    return 1\n}\n// trailing\n"
    );
    // Idempotent.
    let (code, _stdout, _stderr) = cli(&["fmt", &path]);
    assert_eq!(code, 0);
    assert_eq!(fs::read_to_string(&source.path).unwrap(), formatted);
}

#[test]
fn native_unary_negation_links_and_runs() {
    // Lab finding LAB-LIVE-023: the generated C missed stdio/stdlib includes.
    if Command::new("gcc").arg("--version").output().is_err() {
        eprintln!("skipping: gcc is not installed");
        return;
    }
    let source = Source::new("print(-7 % 3)\n");
    let path = source.path.to_string_lossy();
    let (code, _stdout, stderr) = cli(&["native", &path]);
    assert_eq!(code, 0, "gcc must accept the generated C: {stderr}");
    let executable = native_executable(&source);
    let output = Command::new(&executable).output().unwrap();
    assert_eq!(String::from_utf8_lossy(&output.stdout).trim(), "-1");
    let _ = fs::remove_file(&executable);
    let _ = fs::remove_file(source.path.with_extension("native.c"));
}

#[test]
fn parallel_native_builds_in_one_directory_do_not_race() {
    // Regression: `turch native` writes fixed-name runtime files
    // (turch_runtime.c/.h) into the source directory. Parallel builds used
    // to truncate each other's runtime file while gcc was reading it,
    // producing undefined references to `sp`/`stack` on Linux CI.
    if Command::new("gcc").arg("--version").output().is_err() {
        eprintln!("skipping: gcc is not installed");
        return;
    }
    for _ in 0..3 {
        let a = Source::new("print(1)\n");
        let b = Source::new("print(2)\n");
        let pa = a.path.to_string_lossy().into_owned();
        let pb = b.path.to_string_lossy().into_owned();
        let (ra, rb) = std::thread::scope(|scope| {
            let ha = scope.spawn(|| cli(&["native", &pa]));
            let hb = scope.spawn(|| cli(&["native", &pb]));
            (ha.join().unwrap(), hb.join().unwrap())
        });
        assert_eq!(ra.0, 0, "stderr: {}", ra.2);
        assert_eq!(rb.0, 0, "stderr: {}", rb.2);
        let _ = fs::remove_file(native_executable(&a));
        let _ = fs::remove_file(native_executable(&b));
        let _ = fs::remove_file(a.path.with_extension("native.c"));
        let _ = fs::remove_file(b.path.with_extension("native.c"));
    }
}

#[test]
fn install_records_an_index_dependency() {
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    let root = std::env::temp_dir().join(format!("turch_install_{}_{}", std::process::id(), id));
    let app = root.join("app");
    let helper = root.join("helper-1.4");
    fs::create_dir_all(&app).unwrap();
    fs::create_dir_all(&helper).unwrap();
    fs::write(app.join("turch.pkg"), "name = app\nversion = 0.1.0\n").unwrap();
    fs::write(
        app.join("turch.index"),
        "package helper 1.2.0 ../helper-1.2\npackage helper 1.4.2 ../helper-1.4\n",
    )
    .unwrap();
    fs::write(helper.join("turch.pkg"), "name = helper\nversion = 1.4.2\n").unwrap();
    fs::write(
        helper.join("helper.turch"),
        "fn one() -> Int { return 1 }\n",
    )
    .unwrap();

    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_turch"))
            .args(args)
            .current_dir(&app)
            .output()
            .unwrap()
    };
    let output = run(&["install", "helper", "^1.0"]);
    assert_eq!(
        output.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let manifest = fs::read_to_string(app.join("turch.pkg")).unwrap();
    assert!(manifest.contains("dependency helper = ^1.0"), "{manifest}");
    let lock = fs::read_to_string(app.join("turch.lock")).unwrap();
    assert!(lock.contains("helper 1.4.2"), "{lock}");

    // A second install is a no-op for the manifest.
    let output = run(&["install", "helper", "^1.0"]);
    assert_eq!(output.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&output.stdout).contains("already declared"));

    // An unsatisfiable constraint fails.
    assert_eq!(run(&["install", "ghost"]).status.code(), Some(1));
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn resolve_uses_the_local_index() {
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    let root = std::env::temp_dir().join(format!("turch_resolve_{}_{}", std::process::id(), id));
    fs::create_dir_all(&root).unwrap();
    fs::write(
        root.join("turch.index"),
        "package helper 1.2.0 helper-1.2\npackage helper 1.4.2 helper-1.4\n",
    )
    .unwrap();
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_turch"))
            .args(args)
            .current_dir(&root)
            .output()
            .unwrap()
    };
    let output = run(&["resolve", "helper", "^1.0"]);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&output.stdout).trim(),
        "helper 1.4.2 helper-1.4"
    );
    assert_eq!(run(&["resolve", "helper", "^9"]).status.code(), Some(1));
    fs::remove_file(root.join("turch.index")).unwrap();
    assert_eq!(run(&["resolve", "helper"]).status.code(), Some(2));
    let _ = fs::remove_dir_all(&root);
}
