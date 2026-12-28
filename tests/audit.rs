use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use turch::{check_file, check_source, compile_vm, run_file, run_source, run_vm_source, vm};

static NEXT_ID: AtomicU64 = AtomicU64::new(0);

struct Source {
    dir: PathBuf,
    path: PathBuf,
}

impl Source {
    fn new(contents: &str) -> Self {
        Self::with_files(contents, &[])
    }

    fn with_files(contents: &str, files: &[(&str, &str)]) -> Self {
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let dir =
            std::env::temp_dir().join(format!("turch_audit_test_{}_{}", std::process::id(), id));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("main.turch");
        fs::write(&path, contents).unwrap();
        for (name, body) in files {
            fs::write(dir.join(name), body).unwrap();
        }
        Self { dir, path }
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for Source {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn cli(cwd: &Path, args: &[&str]) -> (i32, String, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_turch"))
        .current_dir(cwd)
        .args(args)
        .output()
        .unwrap();
    (
        output.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&output.stdout).replace("\r\n", "\n"),
        String::from_utf8_lossy(&output.stderr).replace("\r\n", "\n"),
    )
}

fn diag_codes(diagnostics: &[turch::diagnostics::Diagnostic]) -> Vec<&str> {
    diagnostics.iter().map(|d| d.code).collect()
}

#[test]
fn vm_division_overflow_is_a_diagnostic_not_a_panic() {
    let source = "let m = -9223372036854775807 - 1\nprint(m / -1)\n";
    let bytecode = compile_vm(source).unwrap();
    let mut output = Vec::new();
    let errors = vm::run(&bytecode, &mut output).unwrap_err();
    // Phase 25/28 parity: VM overflow is E0302, same as the interpreter.
    assert!(diag_codes(&errors).contains(&"E0302"));

    let source = "let m = -9223372036854775807 - 1\nprint(m % -1)\n";
    let bytecode = compile_vm(source).unwrap();
    let mut output = Vec::new();
    let errors = vm::run(&bytecode, &mut output).unwrap_err();
    assert!(diag_codes(&errors).contains(&"E0302"));
}

#[test]
fn vm_short_circuit_matches_interpreter() {
    let cases = [
        (
            "fn side() -> Bool { print(\"SIDE\") return true }\nif false && side() { print(\"YES\") } else { print(\"NO\") }\n",
            "NO\n",
        ),
        (
            "fn side() -> Bool { print(\"SIDE\") return true }\nif true || side() { print(\"YES\") } else { print(\"NO\") }\n",
            "YES\n",
        ),
    ];
    for (source, expected) in cases {
        let mut tree = Vec::new();
        run_source(source, &mut tree).unwrap();
        let mut bytecode = Vec::new();
        run_vm_source(source, &mut bytecode).unwrap();
        assert_eq!(String::from_utf8(tree).unwrap(), expected);
        assert_eq!(String::from_utf8(bytecode).unwrap(), expected);
    }
}

#[test]
fn vm_rejects_features_it_cannot_model() {
    let cases = [
        "let x = 1\nif true { let x = 2 print(x) }\n",
        "let i = 99\nfor i in 1..3 { print(i) }\n",
        "fn f() -> Int { return 1 }\nlet g = f\nprint(g())\n",
        "import math\nprint(math.sqrt(4))\n",
    ];
    for source in cases {
        let errors = compile_vm(source).unwrap_err();
        assert!(
            diag_codes(&errors).contains(&"E0400"),
            "expected E0400 for: {source}"
        );
    }
}

#[test]
fn local_bindings_shadow_named_functions() {
    let source = "fn f() -> Int { return 1 }\nlet f = fn() -> Int { return 2 }\nprint(f())\n";
    let mut output = Vec::new();
    run_source(source, &mut output).unwrap();
    assert_eq!(String::from_utf8(output).unwrap(), "2\n");

    // The VM's flat namespace cannot model function shadowing; reject it
    // instead of silently calling the named function.
    let errors = compile_vm(source).unwrap_err();
    assert!(diag_codes(&errors).contains(&"E0400"));
}

#[test]
fn reserved_builtin_names_cannot_be_bound() {
    for source in [
        "let print = 1\nprint(print)\n",
        "fn f(Ok: Int) -> Void { }\n",
        "let g = fn(Err: Int) -> Void { }\n",
    ] {
        let errors = check_source(source).unwrap_err();
        assert!(
            diag_codes(&errors).contains(&"E0207"),
            "expected E0207 for: {source}"
        );
    }
}

#[test]
fn deep_nesting_reports_diagnostics_instead_of_crashing() {
    // The diagnostic paths recurse to the depth limits; a debug build needs
    // more than the default 2 MiB test-thread stack for that.
    let handle = std::thread::Builder::new()
        .stack_size(16 * 1024 * 1024)
        .spawn(|| {
            let parens = format!(
                "let x = {}1{}\nprint(x)\n",
                "(".repeat(500),
                ")".repeat(500)
            );
            let errors = check_source(&parens).unwrap_err();
            assert!(diag_codes(&errors).contains(&"E0106"));

            let chain = format!("let x = {}\nprint(x)\n", vec!["1"; 5000].join("+"));
            let errors = check_source(&chain).unwrap_err();
            assert!(diag_codes(&errors).contains(&"E0239"));
        })
        .unwrap();
    handle.join().unwrap();
}

#[test]
fn pow_exponent_is_checked_before_cast() {
    let source = "import math\nprint(math.pow(2, 4294967296))\n";
    let mut output = Vec::new();
    let errors = run_source(source, &mut output).unwrap_err();
    assert!(diag_codes(&errors).contains(&"E0302"));
}

#[test]
fn float_to_int_conversion_rejects_out_of_range_values() {
    let mut output = Vec::new();
    let errors = run_source(
        "print(999999999999999999999999999999.0 as Int)\n",
        &mut output,
    )
    .unwrap_err();
    assert!(diag_codes(&errors).contains(&"E0330"));

    // In-range values still convert, truncating toward zero.
    let mut output = Vec::new();
    run_source("print(2.9 as Int)\nprint(-2.9 as Int)\n", &mut output).unwrap();
    assert_eq!(String::from_utf8(output).unwrap(), "2\n-2\n");
}

#[test]
fn fmt_handles_braces_in_strings_and_preserves_comments() {
    // Braces inside strings and comments survive formatting.
    let file =
        Source::new("let s = \"a { b\"\n// } not a brace\n/* { */\nif true {\nprint(s)\n}\n");
    let path = file.path().to_string_lossy();
    let (code, _stdout, stderr) = cli(&file.dir, &["fmt", &path]);
    assert_eq!(code, 0, "{stderr}");
    let formatted = fs::read_to_string(file.path()).unwrap();
    assert_eq!(
        formatted,
        "let s = \"a { b\"\n// } not a brace\n/* { */\nif true {\n    print(s)\n}\n"
    );
}

#[test]
fn fmt_rejects_invalid_source_before_writing() {
    let file = Source::new("let x = ;\n");
    let path = file.path().to_string_lossy();
    let (code, _stdout, stderr) = cli(&file.dir, &["fmt", &path]);
    assert_eq!(code, 1, "{stderr}");
    assert!(stderr.contains("E01"));
    assert_eq!(fs::read_to_string(file.path()).unwrap(), "let x = ;\n");
}

#[test]
fn test_command_resolves_imports_relative_to_source_file() {
    let file = Source::with_files(
        "import helper\nfn test_ok() -> Bool { return helper.double(2) == 4 }\n",
        &[(
            "helper.turch",
            "fn double(x: Int) -> Int { return x * 2 }\n",
        )],
    );
    let parent = file.dir.parent().unwrap();
    let relative = format!(
        "{}/main.turch",
        file.dir.file_name().unwrap().to_string_lossy()
    );
    let (code, stdout, stderr) = cli(parent, &["test", &relative]);
    assert_eq!(code, 0, "{stderr}");
    assert!(stdout.contains("PASS: test_ok"));
}

#[test]
fn build_uses_file_relative_import_resolution() {
    let file = Source::with_files(
        "import helper\nprint(helper.double(2))\n",
        &[(
            "helper.turch",
            "fn double(x: Int) -> Int { return x * 2 }\n",
        )],
    );
    let parent = file.dir.parent().unwrap();
    let relative = format!(
        "{}/main.turch",
        file.dir.file_name().unwrap().to_string_lossy()
    );
    let (code, stdout, stderr) = cli(parent, &["build", &relative]);
    assert_eq!(code, 1, "{stdout}");
    assert!(stderr.contains("E0400"), "{stderr}");
    assert!(!stderr.contains("E0241"), "{stderr}");
}

#[test]
fn closures_must_return_and_cannot_break_out_of_enclosing_loops() {
    let missing = "let f = fn() -> Int { print(\"x\") }\nprint(f())\n";
    let errors = check_source(missing).unwrap_err();
    assert!(diag_codes(&errors).contains(&"E0213"));

    let break_case = "for i in 0..1 { let c = fn() -> Void { break } c() }\n";
    let errors = check_source(break_case).unwrap_err();
    assert!(diag_codes(&errors).contains(&"E0217"));

    let continue_case = "for i in 0..1 { let c = fn() -> Void { continue } c() }\n";
    let errors = check_source(continue_case).unwrap_err();
    assert!(diag_codes(&errors).contains(&"E0218"));
}

#[test]
fn module_functions_require_a_qualified_call() {
    let file = Source::with_files(
        "import helper\nprint(helper.double(2))\n",
        &[(
            "helper.turch",
            "fn double(x: Int) -> Int { return x * 2 }\n",
        )],
    );
    let mut output = Vec::new();
    run_file(file.path(), &mut output).unwrap();
    assert_eq!(String::from_utf8(output).unwrap(), "4\n");

    let file = Source::with_files(
        "import helper\nprint(double(2))\n",
        &[(
            "helper.turch",
            "fn double(x: Int) -> Int { return x * 2 }\n",
        )],
    );
    let errors = check_file(file.path()).unwrap_err();
    assert!(diag_codes(&errors).contains(&"E0203"));
}

#[test]
fn nested_module_imports_resolve_transitively() {
    let file = Source::with_files(
        "import helper\nprint(helper.value())\n",
        &[
            (
                "helper.turch",
                "import other\nfn value() -> Int { return other.value() + 1 }\n",
            ),
            ("other.turch", "fn value() -> Int { return 1 }\n"),
        ],
    );
    assert!(check_file(file.path()).is_ok());
    let mut output = Vec::new();
    run_file(file.path(), &mut output).unwrap();
    assert_eq!(String::from_utf8(output).unwrap(), "2\n");
}

#[test]
fn differential_fuzz_scalar_programs() {
    // Deterministic LCG: no external crates and reproducible failures.
    let mut seed = 0x1234_5678_u64;
    let mut next = || {
        seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (seed >> 33) as u32
    };

    for _ in 0..200 {
        let mut expr = format!("{}", next() % 9 + 1);
        for _ in 0..(next() % 4) {
            let op = ["+", "-", "*"][(next() % 3) as usize];
            let rhs = next() % 9 + 1;
            expr = format!("({expr} {op} {rhs})");
        }
        let flip = next() % 2 == 0;
        let condition = if flip {
            format!("{expr} > 0")
        } else {
            format!("{expr} <= 100000")
        };
        let source =
            format!("let a = {expr}\nif {condition} {{ print(a) }} else {{ print(-a) }}\n");

        let mut tree = Vec::new();
        let mut bytecode = Vec::new();
        let tree_result = run_source(&source, &mut tree);
        let vm_result = run_vm_source(&source, &mut bytecode);
        assert_eq!(tree_result.is_ok(), vm_result.is_ok(), "source: {source}");
        if tree_result.is_ok() {
            assert_eq!(tree, bytecode, "source: {source}");
        }
    }
}

#[test]
fn leading_utf8_bom_is_ignored() {
    let plain = "fn main() -> Void {\n    print(1)\n}\n";
    let with_bom = format!("\u{feff}{plain}");
    assert!(check_source(plain).is_ok());
    assert!(check_source(&with_bom).is_ok());

    let mut expected = Vec::new();
    let mut actual = Vec::new();
    run_source(plain, &mut expected).expect("plain source should run");
    run_source(&with_bom, &mut actual).expect("BOM source should run");
    assert_eq!(expected, actual);
}

#[test]
fn lexer_fuzz_never_panics() {
    let alphabet = [
        'a', '1', '.', '+', '-', '*', '/', '(', ')', '[', ']', '{', '}', '"', '=', '<', '>', '!',
        '&', '|', ' ', '\n', '@',
    ];
    let mut seed = 0xdead_beef_u64;
    let mut next = || {
        seed = seed
            .wrapping_mul(2862933555777941757)
            .wrapping_add(3037000493);
        (seed >> 32) as usize
    };
    for _ in 0..500 {
        let len = next() % 40;
        let source: String = (0..len)
            .map(|_| alphabet[next() % alphabet.len()])
            .collect();
        // The result may be Ok or Err; the requirement is that it never panics.
        let _ = check_source(&source);
    }
}
