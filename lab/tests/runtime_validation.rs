//! Compiler and runtime validation (lab phases 21-30).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

use turch::backend::{BackendStatus, Support};
use turch::diagnostics::Diagnostic;
use turch::polyglot::source_map::{line_column, SourceMap};
use turch::token::Span;
use turch::vm::{self, Bytecode, Chunk, Op};

static TEMP_COUNTER: AtomicUsize = AtomicUsize::new(0);

fn temp_dir(label: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "turch_lab_{label}_{}_{}",
        std::process::id(),
        TEMP_COUNTER.fetch_add(1, Ordering::SeqCst)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn write(dir: &Path, name: &str, content: &str) -> PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, content).unwrap();
    path
}

#[test]
fn bytecode_is_internally_consistent() {
    let programs = [
        "print(1 + 2)\n",
        "let x = 3\nif x > 2 { print(x) } else { print(0) }\n",
        "let total = 0\nfor i in 0..10 { total = total + i }\nprint(total)\n",
        "fn add(a: Int, b: Int) -> Int { return a + b }\nprint(add(2, 3))\n",
        "fn fact(n: Int) -> Int {\n    if n <= 1 { return 1 }\n    return n * fact(n - 1)\n}\nprint(fact(4))\n",
    ];
    for source in programs {
        let bytecode = turch::compile_vm(source).expect("VM should compile the scalar program");
        vm::validate(&bytecode).expect("bytecode should validate");
        let stats = vm::validate_with_stats(&bytecode).expect("stats should validate");
        assert!(!stats.is_empty());
        let listing = vm::disassemble(&bytecode);
        assert!(listing.contains("main"));
        for chunk in std::iter::once(&bytecode.main).chain(bytecode.functions.values()) {
            assert_eq!(
                chunk.code.len(),
                chunk.spans.len(),
                "spans must be parallel to code"
            );
            assert!(!chunk.code.is_empty());
            assert!(matches!(chunk.code.last(), Some(Op::Halt | Op::Return)));
        }
    }
}

fn invalid_bytecode() -> Vec<(&'static str, Bytecode)> {
    let chunk = |code: Vec<Op>, spans: usize| Chunk {
        name: "main".to_owned(),
        params: Vec::new(),
        locals: 0,
        code,
        spans: vec![Span::new(0, 0); spans],
    };
    let empty_functions = HashMap::new();
    vec![
        (
            "jump out of range",
            Bytecode {
                main: chunk(vec![Op::Jump(99), Op::Halt], 2),
                functions: empty_functions.clone(),
            },
        ),
        (
            "missing function",
            Bytecode {
                main: chunk(
                    vec![Op::PushInt(1), Op::Call("missing".to_owned(), 1), Op::Halt],
                    3,
                ),
                functions: empty_functions.clone(),
            },
        ),
        (
            "unknown cast",
            Bytecode {
                main: chunk(
                    vec![Op::PushInt(1), Op::Cast("Nope".to_owned()), Op::Halt],
                    3,
                ),
                functions: empty_functions.clone(),
            },
        ),
        (
            "empty chunk",
            Bytecode {
                main: chunk(Vec::new(), 0),
                functions: empty_functions.clone(),
            },
        ),
        (
            "truncated chunk",
            Bytecode {
                main: chunk(vec![Op::PushInt(1)], 1),
                functions: empty_functions.clone(),
            },
        ),
        (
            "stack underflow",
            Bytecode {
                main: chunk(vec![Op::Add, Op::Halt], 2),
                functions: empty_functions.clone(),
            },
        ),
        (
            "span/code length mismatch",
            Bytecode {
                main: chunk(vec![Op::Add, Op::Halt], 1),
                functions: empty_functions.clone(),
            },
        ),
        (
            "huge jump target",
            Bytecode {
                main: chunk(vec![Op::Jump(usize::MAX), Op::Halt], 2),
                functions: empty_functions.clone(),
            },
        ),
    ]
}

#[test]
fn invalid_bytecode_is_rejected_without_panicking() {
    for (name, bytecode) in invalid_bytecode() {
        let validated = std::panic::catch_unwind(|| vm::validate(&bytecode));
        assert!(validated.is_ok(), "{name}: validate panicked");
        let run = std::panic::catch_unwind(|| {
            let mut output = Vec::new();
            vm::run(&bytecode, &mut output)
        });
        assert!(run.is_ok(), "{name}: run panicked");
        let rejected = validated.unwrap().is_err() || run.unwrap().is_err();
        assert!(rejected, "{name}: invalid bytecode was accepted");
    }
}

#[test]
fn source_maps_are_monotonic_and_clamped() {
    let mut map = SourceMap::default();
    map.push(0..5, 100..105);
    map.push(5..9, 200..204);
    assert_eq!(map.map_offset(0), Some(100));
    assert_eq!(map.map_offset(4), Some(104));
    assert_eq!(map.map_offset(5), Some(200));
    assert_eq!(map.map_offset(9), Some(204));
    assert_eq!(map.map_offset(10), None);
    assert_eq!(map.map_span(Span::new(1, 8)), Some(Span::new(101, 105)));
    assert_eq!(map.map_span(Span::new(20, 30)), None);
    let generated = "let x = 1\nlet y = 2\n";
    let host = "// host\nlet x = 1\nlet y = 2\n";
    let rendered = map.render(generated, host);
    assert!(rendered.starts_with("polyglot-sourcemap v1"));
    assert_eq!(line_column("a\nbé\n", 2), (2, 1));
    assert_eq!(line_column("a\nbé\n", 5), (2, 3));
}

#[test]
fn error_propagation_is_consistent_and_located() {
    let cases = [
        ("parser", "if true {\n"),
        ("checker", "let x: Int = \"s\"\n"),
        ("runtime", "print(1 / 0)\n"),
    ];
    for (kind, source) in cases {
        let mut output = Vec::new();
        let errors: Vec<Diagnostic> = turch::run_source(source, &mut output).unwrap_err();
        assert!(!errors.is_empty(), "{kind}: expected a diagnostic");
        assert!(!errors[0].code.is_empty());
        assert!(errors[0].span.is_some(), "{kind}: expected a source span");
        let rendered = errors[0].render("case.turch", source);
        assert!(rendered.contains("error["));
    }
    // The documented VM/interpreter code split for overflow remains visible
    // rather than silently normalized.
    let mut output = Vec::new();
    let interpreter =
        turch::run_source("print(9223372036854775807 + 1)\n", &mut output).unwrap_err();
    assert_eq!(interpreter[0].code, "E0302");
    let mut output = Vec::new();
    let vm = turch::run_vm_source("print(9223372036854775807 + 1)\n", &mut output).unwrap_err();
    assert_eq!(vm[0].code, "E0401");
}

#[test]
fn module_resolution_handles_transitive_imports_and_errors() {
    let dir = temp_dir("modules");
    write(
        &dir,
        "nested.turch",
        "fn double(x: Int) -> Int { return x * 2 }\n",
    );
    write(
        &dir,
        "helper.turch",
        "import nested\nfn quadruple(x: Int) -> Int { return nested.double(nested.double(x)) }\n",
    );
    let main = write(
        &dir,
        "main.turch",
        "import helper\nprint(helper.quadruple(5))\n",
    );
    let mut output = Vec::new();
    turch::run_file(&main, &mut output).unwrap();
    assert_eq!(String::from_utf8(output).unwrap(), "20\n");

    let missing = write(&dir, "missing.turch", "import nope\nprint(1)\n");
    let errors = turch::check_file(&missing).unwrap_err();
    assert_eq!(errors[0].code, "E0241");

    write(&dir, "a.turch", "import b\nfn a() -> Int { return 1 }\n");
    write(&dir, "b.turch", "import a\nfn b() -> Int { return 2 }\n");
    let circular = write(&dir, "circular.turch", "import a\nprint(a.a())\n");
    let errors = turch::check_file(&circular).unwrap_err();
    assert_eq!(errors[0].code, "E0240");

    write(&dir, "other.turch", "fn other() -> Int { return 3 }\n");
    let duplicate = write(
        &dir,
        "duplicate.turch",
        "import helper\nimport other as helper\nprint(1)\n",
    );
    let errors = turch::check_file(&duplicate).unwrap_err();
    assert_eq!(errors[0].code, "E0207");

    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn cross_module_generics_work() {
    let dir = temp_dir("module_generics");
    write(
        &dir,
        "helper.turch",
        "fn id[T](value: T) -> T { return value }\n",
    );
    let main = write(
        &dir,
        "main.turch",
        "import helper\nprint(helper.id(7))\nprint(helper.id(\"s\"))\n",
    );
    let mut output = Vec::new();
    turch::run_file(&main, &mut output).unwrap();
    assert_eq!(String::from_utf8(output).unwrap(), "7\ns\n");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn backend_capability_claims_match_behavior() {
    let backends = turch::backend::backends();
    let interpreter = backends.iter().find(|b| b.name == "interpreter").unwrap();
    assert_eq!(interpreter.status, BackendStatus::Implemented);
    assert!(interpreter.executable);
    for feature in turch::backend::FEATURES {
        assert_eq!(
            interpreter.support(feature),
            Some(Support::Yes),
            "{feature}"
        );
    }
    let vm_backend = backends.iter().find(|b| b.name == "vm").unwrap();
    assert_eq!(vm_backend.status, BackendStatus::Experimental);
    assert_eq!(vm_backend.support("structures"), Some(Support::No));

    // The VM claim is bound to real accept/reject behavior.
    let mut output = Vec::new();
    turch::run_source(
        "struct P { x: Int }\nlet p = P { x: 1 }\nprint(p.x)\n",
        &mut output,
    )
    .unwrap();
    let mut output = Vec::new();
    let errors = turch::run_vm_source(
        "struct P { x: Int }\nlet p = P { x: 1 }\nprint(p.x)\n",
        &mut output,
    )
    .unwrap_err();
    assert!(errors.iter().all(|error| error.code == "E0400"));
}

#[test]
fn generated_c_output_compiles_and_runs() {
    if Command::new("gcc").arg("--version").output().is_err() {
        eprintln!("skipping: gcc is not installed");
        return;
    }
    let source = "print(2 + 3)\nprint(10 - 4)\n";
    let program = turch::compile(source).unwrap();
    let ir = turch::ir::IrProgram::lower(&program).unwrap();
    let expected = ir.run("main").unwrap();
    let c = ir.emit_c("main").unwrap();
    assert!(c.contains("int main(void)"));

    let dir = temp_dir("c_backend");
    let c_path = write(&dir, "program.c", &c);
    let exe = dir.join(if cfg!(windows) {
        "program.exe"
    } else {
        "program"
    });
    let status = Command::new("gcc")
        .arg(&c_path)
        .arg("-o")
        .arg(&exe)
        .status()
        .unwrap();
    assert!(status.success(), "gcc failed for generated C");
    let output = Command::new(&exe).output().unwrap();
    assert!(output.status.success());
    let actual: Vec<String> = String::from_utf8(output.stdout)
        .unwrap()
        .lines()
        .map(str::to_owned)
        .collect();
    assert_eq!(actual, expected);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn generated_wasm_output_is_valid_and_runs_in_node() {
    if Command::new("node").arg("--version").output().is_err() {
        eprintln!("skipping: node is not installed");
        return;
    }
    let source = "print(1 + 2)\n";
    let program = turch::compile(source).unwrap();
    let ir = turch::ir::IrProgram::lower(&program).unwrap();
    let wasm = ir.emit_wasm("main").unwrap();
    assert_eq!(&wasm[..4], b"\0asm");

    let dir = temp_dir("wasm_backend");
    let wasm_path = write(&dir, "module.wasm", "");
    std::fs::write(&wasm_path, &wasm).unwrap();
    let script = write(
        &dir,
        "run.cjs",
        "const fs = require('fs');\n\
         const bytes = fs.readFileSync(process.argv[2]);\n\
         const wasmModule = new WebAssembly.Module(bytes);\n\
         const instance = new WebAssembly.Instance(wasmModule, { env: { print: (v) => console.log(v.toString()) } });\n\
         instance.exports.run();\n\
         console.log('abi=' + instance.exports.abi_version.value);\n",
    );
    let output = Command::new("node")
        .arg(&script)
        .arg(&wasm_path)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "node rejected the generated wasm: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.contains('3'), "unexpected wasm output: {stdout}");
    assert!(stdout.contains("abi=0"));
    std::fs::remove_dir_all(&dir).ok();
}
