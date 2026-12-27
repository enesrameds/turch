use std::ffi::OsString;
use std::fs;
use std::io::{self, Write};
use std::path::Path;
use std::process::Command;

use crate::ast::{Item, TypeExpr};
use crate::diagnostics::{render_all, Diagnostic};
use crate::token::Span;
use crate::{check_file, compile_file, interpreter, run_file, vm, VERSION};

pub const EXIT_SUCCESS: i32 = 0;
pub const EXIT_SOURCE_ERROR: i32 = 1;
pub const EXIT_USAGE_ERROR: i32 = 2;

/// Entry point for the command-line interface. Returns the process exit code.
pub fn main() -> i32 {
    // The 32-frame TURCH call limit protects against runaway recursion, but a
    // debug build uses a lot of native stack per frame and the platform's
    // main-thread stack can be smaller than that limit assumes (Lab finding
    // LAB50-002). Run the CLI on a dedicated thread with a known stack size.
    let worker = std::thread::Builder::new()
        .name("turch-cli".to_owned())
        .stack_size(32 * 1024 * 1024)
        .spawn(|| run(std::env::args_os().skip(1)));
    match worker {
        Ok(handle) => handle.join().unwrap_or(EXIT_SOURCE_ERROR),
        Err(_) => run(std::env::args_os().skip(1)),
    }
}

fn run<I>(args: I) -> i32
where
    I: IntoIterator<Item = OsString>,
{
    let args: Vec<OsString> = args.into_iter().collect();

    if args.is_empty() {
        print_help();
        return EXIT_SUCCESS;
    }

    let command = args[0].to_string_lossy();
    match command.as_ref() {
        "help" | "--help" | "-h" => {
            if args.len() > 1 {
                return usage_error("The `help` command does not take arguments.");
            }
            print_help();
            EXIT_SUCCESS
        }
        "version" | "--version" | "-V" => {
            if args.len() > 1 {
                return usage_error("The `version` command does not take arguments.");
            }
            println!("turch {VERSION}");
            EXIT_SUCCESS
        }
        "run" => run_file_command(&args[1..], false),
        "check" => run_file_command(&args[1..], true),
        "build" => build_command(&args[1..]),
        "test" => test_command(&args[1..]),
        "fmt" => format_command(&args[1..]),
        "polyglot" => polyglot_command(&args[1..]),
        "clean" => clean_command(&args[1..]),
        "doc" => doc_command(&args[1..]),
        "debug" => debug_command(&args[1..]),
        "native" => native_command(&args[1..]),
        "backends" => {
            if args.len() > 1 {
                return usage_error("The `backends` command does not take arguments.");
            }
            print!("{}", crate::backend::render_matrix());
            EXIT_SUCCESS
        }
        "deps" => deps_command(&args[1..]),
        "add" => package_add_command(&args[1..]),
        "resolve" => package_resolve_command(&args[1..]),
        "install" => package_install_command(&args[1..]),
        "remove" => package_remove_command(&args[1..]),
        "repl" => {
            if args.len() > 1 {
                return usage_error("The `repl` command does not take arguments.");
            }
            crate::repl::run(io::stdin().lock(), &mut io::stdout())
        }
        "lint" => lint_command(&args[1..]),
        "lsp" => {
            if args.len() > 1 {
                return usage_error("The `lsp` command does not take arguments.");
            }
            match crate::lsp::run(io::stdin().lock(), &mut io::stdout()) {
                Ok(()) => EXIT_SUCCESS,
                Err(error) => {
                    eprintln!("error: {error}");
                    EXIT_USAGE_ERROR
                }
            }
        }
        "bridge" => bridge_command(),
        other => usage_error(&format!(
            "Unknown command `{other}`. Run `turch help` for the list of commands."
        )),
    }
}

fn run_file_command(args: &[OsString], check_only: bool) -> i32 {
    let command = if check_only { "check" } else { "run" };
    // `--vm` is an engine flag only before the file: after it (or after `--`)
    // it belongs to the program (Lab finding LAB50-W2-003).
    let mut use_vm = false;
    let mut index = 0;
    while index < args.len() && args[index] == "--vm" {
        use_vm = true;
        index += 1;
    }
    let args = &args[index..];
    if check_only && use_vm {
        return usage_error(
            "`turch check` does not use the VM; drop `--vm` or use `turch run --vm`.",
        );
    }
    if args.is_empty() {
        return usage_error(&format!(
            "`turch {command}` requires a source file.\n\nUsage: turch {command} <file.turch>"
        ));
    }
    let path = Path::new(&args[0]);
    // Everything after the file is passed to the program as `system.args`
    // (an optional `--` separator is dropped). `check` takes no arguments.
    let program_args: Vec<String> = args[1..]
        .iter()
        .map(|argument| argument.to_string_lossy().to_string())
        .collect();
    let program_args: Vec<String> = match program_args.first() {
        Some(first) if first == "--" => program_args[1..].to_vec(),
        _ => program_args,
    };
    if check_only && !program_args.is_empty() {
        return usage_error("`turch check` does not take program arguments.");
    }
    interpreter::set_program_args(program_args);
    let display_path = path.display().to_string();

    let source = match fs::read_to_string(path) {
        Ok(source) => source,
        Err(error) => {
            eprintln!("error: could not read `{display_path}`: {error}");
            eprintln!("  = help: Check that the file exists and is valid UTF-8 text.");
            return EXIT_USAGE_ERROR;
        }
    };

    if check_only {
        match check_file(path) {
            Ok(()) => {
                println!("Checked {display_path}: no issues found.");
                EXIT_SUCCESS
            }
            Err(diagnostics) => {
                eprint!("{}", render_all(&diagnostics, &display_path, &source));
                EXIT_SOURCE_ERROR
            }
        }
    } else {
        match if use_vm {
            let stdout = io::stdout();
            let mut output = stdout.lock();
            let result = run_vm_file(path, &mut output);
            let _ = output.flush();
            result
        } else {
            let stdout = io::stdout();
            let mut output = stdout.lock();
            let result = run_file(path, &mut output);
            let _ = output.flush();
            result
        } {
            Ok(()) => EXIT_SUCCESS,
            Err(diagnostics) => {
                eprint!("{}", render_all(&diagnostics, &display_path, &source));
                EXIT_SOURCE_ERROR
            }
        }
    }
}

fn run_vm_file(
    path: &Path,
    output: &mut impl Write,
) -> Result<(), Vec<crate::diagnostics::Diagnostic>> {
    let program = compile_file(path)?;
    let bytecode = vm::compile(&program)?;
    vm::run(&bytecode, output)
}

fn one_file<'a>(args: &'a [OsString], command: &str) -> Result<&'a Path, i32> {
    if args.is_empty() || args.len() > 1 {
        return Err(usage_error(&format!(
            "`turch {command}` requires exactly one source file."
        )));
    }
    Ok(Path::new(&args[0]))
}

fn build_command(args: &[OsString]) -> i32 {
    let path = match one_file(args, "build") {
        Ok(path) => path,
        Err(code) => return code,
    };
    let source = match fs::read_to_string(path) {
        Ok(source) => source,
        Err(error) => {
            eprintln!("error: could not read `{}`: {error}", path.display());
            return EXIT_USAGE_ERROR;
        }
    };
    match compile_file(path).and_then(|program| vm::compile(&program)) {
        Ok(bytecode) => {
            let listing = vm::disassemble(&bytecode);
            let output_path = path.with_extension("tbc");
            if let Err(error) = fs::write(&output_path, listing) {
                eprintln!(
                    "error: could not write `{}`: {error}",
                    output_path.display()
                );
                return EXIT_USAGE_ERROR;
            }
            println!("Wrote {}", output_path.display());
            // Memory diagnostic: the operand-stack high-water mark per chunk.
            match vm::validate_with_stats(&bytecode) {
                Ok(stats) => {
                    for (chunk, depth) in stats {
                        println!("  {chunk}: max operand stack depth {depth}");
                    }
                }
                Err(diagnostics) => {
                    eprint!(
                        "{}",
                        render_all(&diagnostics, &path.to_string_lossy(), &source)
                    );
                    return EXIT_SOURCE_ERROR;
                }
            }
            EXIT_SUCCESS
        }
        Err(diagnostics) => {
            eprint!(
                "{}",
                render_all(&diagnostics, &path.to_string_lossy(), &source)
            );
            EXIT_SOURCE_ERROR
        }
    }
}

fn test_command(args: &[OsString]) -> i32 {
    let path = match one_file(args, "test") {
        Ok(path) => path,
        Err(code) => return code,
    };
    let source = match fs::read_to_string(path) {
        Ok(source) => source,
        Err(error) => {
            eprintln!("error: could not read `{}`: {error}", path.display());
            return EXIT_USAGE_ERROR;
        }
    };
    let program = match compile_file(path) {
        Ok(program) => program,
        Err(diagnostics) => {
            eprint!(
                "{}",
                render_all(&diagnostics, &path.to_string_lossy(), &source)
            );
            return EXIT_SOURCE_ERROR;
        }
    };

    let mut tests: Vec<(String, Span)> = Vec::new();
    let mut malformed: Vec<Diagnostic> = Vec::new();
    for item in &program.items {
        let Item::Function(function) = item else {
            continue;
        };
        if !function.name.starts_with("test_") {
            continue;
        }
        if !function.params.is_empty() {
            // Parameterised tests cannot be invoked by the runner.
            malformed.push(
                Diagnostic::new(
                    "E0300",
                    format!("Test function `{}` must take no parameters", function.name),
                    Some(function.name_span),
                )
                .with_help("Move setup into the test body or a helper function."),
            );
            continue;
        }
        if matches!(&function.return_type, TypeExpr::Named { name, .. } if name == "Bool") {
            tests.push((function.name.clone(), function.name_span));
        } else {
            // A `test_*` function that cannot report success is a broken test,
            // not an absent one (Lab finding LAB50-013).
            malformed.push(
                Diagnostic::new(
                    "E0300",
                    format!("Test function `{}` must return `Bool`", function.name),
                    Some(function.name_span),
                )
                .with_help("Return `true` when the test passes and `false` otherwise."),
            );
        }
    }
    if !malformed.is_empty() {
        eprint!(
            "{}",
            render_all(&malformed, &path.to_string_lossy(), &source)
        );
        if tests.is_empty() {
            return EXIT_SOURCE_ERROR;
        }
    }

    if tests.is_empty() {
        println!("No test_* functions found.");
        return EXIT_SUCCESS;
    }

    let mut session = interpreter::Session::new();
    if let Err(diagnostics) = session.load_program(&program) {
        eprint!(
            "{}",
            render_all(&diagnostics, &path.to_string_lossy(), &source)
        );
        return EXIT_SOURCE_ERROR;
    }

    // Each test runs in the same session, but a failure (returned false or a
    // runtime diagnostic such as a failed assertion) does not stop the rest.
    let mut passed = 0usize;
    let mut failed = 0usize;
    for (name, _span) in &tests {
        let mut capture: Vec<u8> = Vec::new();
        let outcome = session.call(name, &[], &mut capture);
        print!("{}", String::from_utf8_lossy(&capture));
        match outcome {
            Ok(crate::polyglot::json::Json::Bool(true)) => {
                println!("PASS: {name}");
                passed += 1;
            }
            Ok(crate::polyglot::json::Json::Bool(false)) => {
                println!("FAIL: {name}");
                failed += 1;
            }
            Ok(other) => {
                println!("FAIL: {name} (returned {other:?}, expected Bool)");
                failed += 1;
            }
            Err(diagnostics) => {
                println!("FAIL: {name}");
                eprint!(
                    "{}",
                    render_all(&diagnostics, &path.to_string_lossy(), &source)
                );
                failed += 1;
            }
        }
    }
    let failed = failed + malformed.len();
    println!();
    println!("{passed} passed, {failed} failed");
    if failed > 0 {
        EXIT_SOURCE_ERROR
    } else {
        EXIT_SUCCESS
    }
}

fn format_command(args: &[OsString]) -> i32 {
    let path = match one_file(args, "fmt") {
        Ok(path) => path,
        Err(code) => return code,
    };
    let source = match fs::read_to_string(path) {
        Ok(source) => source,
        Err(error) => {
            eprintln!("error: could not read `{}`: {error}", path.display());
            return EXIT_USAGE_ERROR;
        }
    };

    // Formatting validates syntax only. A file may be valid to format even
    // when it does not type-check on its own (for example a module whose types
    // are only complete in the importing program) - Lab finding LAB-LIVE-030.
    let tokens = match crate::lexer::lex(&source) {
        Ok(tokens) => tokens,
        Err(diagnostics) => {
            eprint!(
                "{}",
                render_all(&diagnostics, &path.to_string_lossy(), &source)
            );
            return EXIT_SOURCE_ERROR;
        }
    };
    let (program, parse_diagnostics) = crate::parser::parse_recovering(&tokens);
    if !parse_diagnostics.is_empty() {
        eprint!(
            "{}",
            render_all(&parse_diagnostics, &path.to_string_lossy(), &source)
        );
        return EXIT_SOURCE_ERROR;
    }

    let output = crate::pretty::print_source(&program, &source);
    if let Err(error) = fs::write(path, output) {
        eprintln!("error: could not write `{}`: {error}", path.display());
        return EXIT_USAGE_ERROR;
    }
    println!("Formatted {}", path.display());
    EXIT_SUCCESS
}

fn polyglot_command(args: &[OsString]) -> i32 {
    if args.is_empty() {
        return usage_error(
            "`turch polyglot` requires a subcommand.\n\nUsage: turch polyglot <scan|check|extract|languages> [file] [--lang <name>]",
        );
    }

    let subcommand = args[0].to_string_lossy().to_string();
    if subcommand == "languages" {
        if args.len() > 1 {
            return usage_error("`turch polyglot languages` does not take arguments.");
        }
        println!("polyglot-languages v1");
        for name in crate::polyglot::Language::NAMES {
            match crate::polyglot::Language::preset(name) {
                Some(language) => {
                    println!("{name:<12} {}", language.config.comment.describe())
                }
                None => println!("{name}"),
            }
        }
        return EXIT_SUCCESS;
    }

    let mode = match subcommand.as_str() {
        "scan" | "check" | "extract" | "build" | "run" => subcommand.as_str(),
        other => {
            return usage_error(&format!(
                "Unknown polyglot subcommand `{other}`. Expected `scan`, `check`, `extract`, `build`, `run`, or `languages`."
            ))
        }
    };

    let mut path: Option<&OsString> = None;
    let mut language_name: Option<String> = None;
    let mut show_map = false;
    let mut mixed = false;
    let mut bridge_mode = crate::polyglot::javascript::BridgeMode::Persistent;
    let mut keep_artifacts = false;
    let mut index = 1;
    while index < args.len() {
        let argument = args[index].to_string_lossy();
        match argument.as_ref() {
            "--lang" => {
                index += 1;
                if index >= args.len() {
                    return usage_error("`--lang` requires a host language name.");
                }
                language_name = Some(args[index].to_string_lossy().to_string());
            }
            "--map" => show_map = true,
            "--mixed" => mixed = true,
            "--keep" => keep_artifacts = true,
            "--bridge" => {
                index += 1;
                if index >= args.len() {
                    return usage_error("`--bridge` requires `persistent` or `oneshot`.");
                }
                bridge_mode = match args[index].to_string_lossy().as_ref() {
                    "persistent" => crate::polyglot::javascript::BridgeMode::Persistent,
                    "oneshot" => crate::polyglot::javascript::BridgeMode::OneShot,
                    other => {
                        return usage_error(&format!(
                            "Unknown bridge mode `{other}`. Expected `persistent` or `oneshot`."
                        ))
                    }
                };
            }
            flag if flag.starts_with("--") => {
                return usage_error(&format!("Unknown option `{flag}`."));
            }
            _ => {
                if path.is_some() {
                    return usage_error("`turch polyglot` accepts exactly one source file.");
                }
                path = Some(&args[index]);
            }
        }
        index += 1;
    }

    let Some(path) = path else {
        return usage_error("`turch polyglot` requires a source file.");
    };
    let path = Path::new(path);
    let display_path = path.display().to_string();

    let language = match language_name {
        Some(name) => match crate::polyglot::Language::preset(&name) {
            Some(language) => language,
            None => {
                return usage_error(&format!(
                    "Unknown host language `{name}`. Run `turch polyglot languages` for the list."
                ))
            }
        },
        None => match crate::polyglot::Language::for_path(path) {
            Some(language) => language,
            None => {
                return usage_error(&format!(
                    "Cannot infer a host language from `{display_path}`. Pass `--lang <name>`."
                ))
            }
        },
    };

    let source = match fs::read_to_string(path) {
        Ok(source) => source,
        Err(error) => {
            eprintln!("error: could not read `{display_path}`: {error}");
            eprintln!("  = help: Check that the file exists and is valid UTF-8 text.");
            return EXIT_USAGE_ERROR;
        }
    };

    let processed = match crate::polyglot::process(&source, &language) {
        Ok(processed) => processed,
        Err(diagnostics) => {
            eprint!("{}", render_all(&diagnostics, &display_path, &source));
            return EXIT_SOURCE_ERROR;
        }
    };

    let mixed_analysis = if mixed {
        match crate::polyglot::mixed::analyze(&processed, &source, &language) {
            Ok(analysis) => Some(analysis),
            Err(diagnostics) => {
                eprint!("{}", render_all(&diagnostics, &display_path, &source));
                return EXIT_SOURCE_ERROR;
            }
        }
    } else {
        None
    };

    match mode {
        "scan" => {
            println!("polyglot-scan v1");
            println!("file {display_path}");
            println!("language {}", language.name);
            println!("blocks {}", processed.blocks.len());
            for block in &processed.blocks {
                println!(
                    "block {}: host lines {}-{}",
                    block.index, block.open_line, block.close_line
                );
            }
            if let Some(analysis) = &mixed_analysis {
                for block in analysis {
                    for (index, node) in block.nodes.iter().enumerate() {
                        let range = node.host_range();
                        let (line, _) =
                            crate::polyglot::source_map::line_column(&source, range.start);
                        println!(
                            "block {} node {}: {} from host line {}",
                            block.block_index,
                            index + 1,
                            node.language.label(),
                            line
                        );
                    }
                }
            }
            if !processed.interface.is_empty() {
                print!("{}", processed.interface.render(&display_path, &source));
            }
            EXIT_SUCCESS
        }
        "extract" => {
            let (generated, map) = processed.extract(&source);
            if show_map {
                print!("{}", map.render(&generated, &source));
            } else {
                print!("{generated}");
            }
            EXIT_SUCCESS
        }
        "build" | "run" => {
            let extension = path
                .extension()
                .map(|extension| extension.to_string_lossy().to_ascii_lowercase())
                .unwrap_or_default();
            if matches!(extension.as_str(), "py" | "pyw") {
                return polyglot_python(
                    mode,
                    path,
                    &source,
                    &display_path,
                    bridge_mode,
                    keep_artifacts,
                );
            }
            if language.name != "javascript" {
                return usage_error(&format!(
                    "The JavaScript adapter requires a JavaScript host, found `{}`.",
                    language.name
                ));
            }
            if extension == "tsx" || extension == "jsx" {
                return usage_error(
                    "TSX/JSX is not supported: JSX is not erasable TypeScript syntax.",
                );
            }
            let is_typescript = matches!(extension.as_str(), "ts" | "mts" | "cts");
            let file_name = path
                .file_name()
                .map(|name| name.to_string_lossy().to_string())
                .unwrap_or_else(|| display_path.clone());
            let output_extension = if is_typescript {
                "polyglot.mts"
            } else {
                "polyglot.mjs"
            };
            let output_path = path.with_extension(output_extension);
            let output_name = output_path
                .file_name()
                .map(|name| name.to_string_lossy().to_string())
                .unwrap_or_else(|| format!("output.{output_extension}"));
            let generated = match crate::polyglot::javascript::build(
                &source,
                &file_name,
                &language,
                &output_name,
                bridge_mode,
            ) {
                Ok(generated) => generated,
                Err(diagnostics) => {
                    eprint!("{}", render_all(&diagnostics, &display_path, &source));
                    return EXIT_SOURCE_ERROR;
                }
            };
            // Two sources with the same stem but different extensions
            // (demo.js and demo.ts) map to one artifact name. Refuse to
            // silently overwrite another source's output.
            if let Some(owner) = artifact_owner(&output_path) {
                if owner != file_name {
                    eprintln!(
                        "error: `{}` was generated from `{owner}`",
                        output_path.display()
                    );
                    eprintln!(
                        "  = help: rename one of the sources; artifacts are named after the file stem."
                    );
                    return EXIT_SOURCE_ERROR;
                }
            }
            if let Err(error) = fs::write(&output_path, &generated.source) {
                eprintln!(
                    "error: could not write `{}`: {error}",
                    output_path.display()
                );
                return EXIT_USAGE_ERROR;
            }
            let map_path = std::path::PathBuf::from(format!("{}.map", output_path.display()));
            if let Err(error) = fs::write(&map_path, &generated.source_map) {
                eprintln!("error: could not write `{}`: {error}", map_path.display());
                return EXIT_USAGE_ERROR;
            }
            if let Some((worker_name, worker_source)) = &generated.worker {
                let worker_path = output_path.with_file_name(worker_name);
                if let Err(error) = fs::write(&worker_path, worker_source) {
                    eprintln!(
                        "error: could not write `{}`: {error}",
                        worker_path.display()
                    );
                    return EXIT_USAGE_ERROR;
                }
            }
            if mode == "build" {
                println!("Built {}", output_path.display());
                return EXIT_SUCCESS;
            }
            if is_typescript {
                match type_check_typescript(&output_path, &generated.line_map, &display_path) {
                    TypeCheck::Clean => {}
                    TypeCheck::Errors => return EXIT_SOURCE_ERROR,
                    TypeCheck::Unavailable => {
                        eprintln!(
                            "note: `tsc` is not available; running without TypeScript type checking."
                        );
                    }
                }
            }
            let turch_bin =
                std::env::current_exe().unwrap_or_else(|_| std::path::PathBuf::from("turch"));
            match Command::new("node")
                .arg("--enable-source-maps")
                .arg(&output_path)
                .env("TURCH_BIN", &turch_bin)
                .status()
            {
                Ok(status) if status.success() && !keep_artifacts => {
                    // A successful run leaves no generated artifacts behind;
                    // failures keep them for debugging, and `--keep` preserves
                    // them always.
                    let _ = fs::remove_file(&output_path);
                    let _ = fs::remove_file(&map_path);
                    if let Some((worker_name, _)) = &generated.worker {
                        let _ = fs::remove_file(output_path.with_file_name(worker_name));
                    }
                    EXIT_SUCCESS
                }
                Ok(status) => status.code().unwrap_or(EXIT_SOURCE_ERROR),
                Err(error) => {
                    eprintln!("error: could not run `node`: {error}");
                    eprintln!("  = help: Install Node.js or run the built file manually.");
                    EXIT_USAGE_ERROR
                }
            }
        }
        _ => {
            let unit = match &mixed_analysis {
                Some(analysis) => processed.mixed_check_unit(&source, analysis),
                None => processed.check_unit(&source),
            };
            let unit = match unit {
                Ok(unit) => unit,
                Err(diagnostics) => {
                    eprint!("{}", render_all(&diagnostics, &display_path, &source));
                    return EXIT_SOURCE_ERROR;
                }
            };
            match crate::check_source(&unit.source) {
                Ok(()) => {
                    println!("Checked {display_path}: no issues found.");
                    EXIT_SUCCESS
                }
                Err(mut diagnostics) => {
                    for diagnostic in &mut diagnostics {
                        diagnostic.span = diagnostic
                            .span
                            .and_then(|span| unit.source_map.map_span(span));
                    }
                    eprint!("{}", render_all(&diagnostics, &display_path, &source));
                    EXIT_SOURCE_ERROR
                }
            }
        }
    }
}

/// Internal line-oriented bridge used by polyglot host adapters.
///
/// Reads one JSON request per line from stdin and writes one JSON response per
/// line to stdout. Program output is captured and returned in the response so
/// the protocol stream stays clean.
fn bridge_command() -> i32 {
    use crate::polyglot::json::Json;
    use std::cell::RefCell;
    use std::io::BufRead;
    use std::rc::Rc;

    let input: interpreter::CallbackInput =
        Rc::new(RefCell::new(Box::new(io::BufReader::new(io::stdin()))));
    let output: interpreter::CallbackOutput = Rc::new(RefCell::new(Box::new(io::stdout())));
    let mut session = interpreter::Session::new();
    session.enable_host_callbacks(input.clone(), output.clone());
    session.enable_host_references(input.clone(), output.clone());
    let mut capture: Vec<u8> = Vec::new();

    let respond = |out: &mut dyn Write, response: Json| {
        let _ = writeln!(out, "{}", response.render());
    };

    loop {
        let mut line = String::new();
        match input.borrow_mut().read_line(&mut line) {
            Ok(0) => break,
            Ok(_) => {}
            Err(error) => {
                eprintln!("error: could not read bridge request: {error}");
                return EXIT_USAGE_ERROR;
            }
        }
        if line.trim().is_empty() {
            continue;
        }
        let request = match crate::polyglot::json::parse(&line) {
            Ok(request) => request,
            Err(reason) => {
                respond(
                    &mut *output.borrow_mut(),
                    bridge_error(
                        Json::Null,
                        &[Diagnostic::new(
                            "E0400",
                            format!("Invalid bridge JSON: {reason}"),
                            None,
                        )],
                        "",
                    ),
                );
                continue;
            }
        };
        let id = request.get("id").cloned().unwrap_or(Json::Null);

        if matches!(request.get("hello"), Some(Json::Bool(true))) {
            respond(
                &mut *output.borrow_mut(),
                json_object(vec![
                    ("id", id),
                    ("ok", Json::Bool(true)),
                    ("protocol", Json::Int(1)),
                    (
                        "capabilities",
                        Json::Array(vec![
                            Json::String("callbacks".to_owned()),
                            Json::String("references".to_owned()),
                            Json::String("shutdown".to_owned()),
                        ]),
                    ),
                ]),
            );
            continue;
        }

        if matches!(request.get("shutdown"), Some(Json::Bool(true))) {
            respond(
                &mut *output.borrow_mut(),
                json_object(vec![
                    ("id", id),
                    ("ok", Json::Bool(true)),
                    ("shutdown", Json::Bool(true)),
                ]),
            );
            break;
        }

        if let Some(Json::Object(entries)) = request.get("host") {
            let mut failure = None;
            for (name, value) in entries {
                if let Err(reason) = session.declare_host(name, value) {
                    failure = Some(Diagnostic::new(
                        "E0400",
                        format!("Host value `{name}`: {reason}"),
                        None,
                    ));
                    break;
                }
            }
            if let Some(diagnostic) = failure {
                respond(
                    &mut *output.borrow_mut(),
                    bridge_error(id, &[diagnostic], ""),
                );
                continue;
            }
        }

        capture.clear();
        if let Some(Json::String(name)) = request.get("call") {
            let args = match request.get("args") {
                Some(Json::Array(items)) => items.clone(),
                None => Vec::new(),
                Some(other) => {
                    let diagnostic = Diagnostic::new(
                        "E0400",
                        format!("`args` must be an array, found {}", other.type_name()),
                        None,
                    );
                    respond(
                        &mut *output.borrow_mut(),
                        bridge_error(id, &[diagnostic], ""),
                    );
                    continue;
                }
            };
            match session.call(name, &args, &mut capture) {
                Ok(value) => {
                    let (bindings, unconvertible) = session.bindings();
                    respond(
                        &mut *output.borrow_mut(),
                        bridge_success(id, &capture, Some(value), bindings, unconvertible),
                    );
                }
                Err(diagnostics) => respond(
                    &mut *output.borrow_mut(),
                    bridge_error(id, &diagnostics, ""),
                ),
            }
        } else if let Some(Json::String(code)) = request.get("code") {
            match session.exec(code, &mut capture) {
                Ok(()) => {
                    let (bindings, unconvertible) = session.bindings();
                    respond(
                        &mut *output.borrow_mut(),
                        bridge_success(id, &capture, None, bindings, unconvertible),
                    );
                }
                Err(diagnostics) => respond(
                    &mut *output.borrow_mut(),
                    bridge_error(id, &diagnostics, code),
                ),
            }
        } else {
            let diagnostic = Diagnostic::new(
                "E0400",
                "Bridge request needs a string `code` or `call` field",
                None,
            );
            respond(
                &mut *output.borrow_mut(),
                bridge_error(id, &[diagnostic], ""),
            );
        }
    }
    let _ = output.borrow_mut().flush();
    EXIT_SUCCESS
}

fn json_object(entries: Vec<(&str, crate::polyglot::json::Json)>) -> crate::polyglot::json::Json {
    use crate::polyglot::json::Json;
    Json::Object(
        entries
            .into_iter()
            .map(|(key, value)| (key.to_owned(), value))
            .collect(),
    )
}

fn bridge_success(
    id: crate::polyglot::json::Json,
    output: &[u8],
    value: Option<crate::polyglot::json::Json>,
    bindings: crate::polyglot::json::Json,
    unconvertible: Vec<(String, String)>,
) -> crate::polyglot::json::Json {
    use crate::polyglot::json::Json;
    let unconvertible = Json::Array(
        unconvertible
            .into_iter()
            .map(|(name, reason)| {
                json_object(vec![
                    ("name", Json::String(name)),
                    ("reason", Json::String(reason)),
                ])
            })
            .collect(),
    );
    let mut entries = vec![
        ("id", id),
        ("ok", Json::Bool(true)),
        (
            "output",
            Json::String(String::from_utf8_lossy(output).to_string()),
        ),
    ];
    if let Some(value) = value {
        entries.push(("value", value));
    }
    entries.push(("bindings", bindings));
    entries.push(("unconvertible", unconvertible));
    json_object(entries)
}

fn bridge_error(
    id: crate::polyglot::json::Json,
    diagnostics: &[Diagnostic],
    source: &str,
) -> crate::polyglot::json::Json {
    use crate::polyglot::json::Json;
    let errors = diagnostics
        .iter()
        .map(|diagnostic| {
            let mut entries = vec![
                ("code", Json::String(diagnostic.code.to_owned())),
                ("message", Json::String(diagnostic.message.clone())),
            ];
            if let Some(span) = diagnostic.span {
                if !source.is_empty() {
                    let (line, column) =
                        crate::polyglot::source_map::line_column(source, span.start);
                    entries.push(("line", Json::Int(line as i64)));
                    entries.push(("column", Json::Int(column as i64)));
                }
            }
            if let Some(help) = &diagnostic.help {
                entries.push(("help", Json::String(help.clone())));
            }
            json_object(entries)
        })
        .collect();
    json_object(vec![
        ("id", id),
        ("ok", Json::Bool(false)),
        ("errors", Json::Array(errors)),
    ])
}

enum TypeCheck {
    Clean,
    Errors,
    Unavailable,
}

/// Type-check the generated TypeScript module with `tsc --noEmit` and map
/// reported lines back to the host file.
fn type_check_typescript(path: &Path, line_map: &[Option<usize>], display_path: &str) -> TypeCheck {
    let mut command = if cfg!(windows) {
        // `tsc` is a .cmd shim on Windows, which CreateProcess cannot run
        // directly.
        let mut command = Command::new("cmd");
        command.arg("/C").arg("tsc");
        command
    } else {
        Command::new("tsc")
    };
    let output = command
        .args([
            "--noEmit",
            "--target",
            "es2022",
            "--module",
            "nodenext",
            "--moduleResolution",
            "nodenext",
            "--skipLibCheck",
            // The generated prelude is TURCH-internal machinery written
            // without strict annotations (implicit-any locals/params, catch
            // variables accessed via `.message`); newer tsc versions enable
            // strict checks by default and would reject TURCH's own
            // generated code. Host type errors (TS2322 etc.) are still
            // reported.
            "--strict",
            "false",
            "--noImplicitAny",
            "false",
        ])
        .arg(path)
        .output();
    match output {
        Ok(output) if output.status.success() => TypeCheck::Clean,
        Ok(output) => {
            let text = format!(
                "{}{}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            );
            for line in text.lines() {
                match remap_tsc_line(line, line_map, display_path) {
                    Some(mapped) => eprintln!("{mapped}"),
                    None => eprintln!("{line}"),
                }
            }
            TypeCheck::Errors
        }
        Err(_) => TypeCheck::Unavailable,
    }
}

/// Rewrite `<file>(<line>,<col>): error TS...` to
/// `<host file>:<host line>:<col>: error TS...`. Columns are unchanged because
/// host lines are copied verbatim.
fn remap_tsc_line(line: &str, line_map: &[Option<usize>], display_path: &str) -> Option<String> {
    let open = line.rfind('(')?;
    let close = open + line[open..].find(')')?;
    let inside = &line[open + 1..close];
    let (number, column) = inside.split_once(',')?;
    let generated_line: usize = number.trim().parse().ok()?;
    let original = line_map
        .get(generated_line.checked_sub(1)?)
        .copied()
        .flatten()?;
    Some(format!(
        "{display_path}:{original}:{column}{}",
        &line[close + 1..]
    ))
}

/// Print Markdown documentation generated from a checked source file.
fn doc_command(args: &[OsString]) -> i32 {
    let path = match one_file(args, "doc") {
        Ok(path) => path,
        Err(code) => return code,
    };
    let source = match fs::read_to_string(path) {
        Ok(source) => source,
        Err(error) => {
            eprintln!("error: could not read `{}`: {error}", path.display());
            return EXIT_USAGE_ERROR;
        }
    };
    match compile_file(path) {
        Ok(program) => {
            print!("{}", crate::docgen::generate(&program, &source));
            EXIT_SUCCESS
        }
        Err(diagnostics) => {
            eprint!(
                "{}",
                render_all(&diagnostics, &path.to_string_lossy(), &source)
            );
            EXIT_SOURCE_ERROR
        }
    }
}

/// Run a program under the interactive debugger.
fn debug_command(args: &[OsString]) -> i32 {
    let mut path: Option<&OsString> = None;
    let mut breakpoints: Vec<usize> = Vec::new();
    let mut index = 0;
    while index < args.len() {
        match args[index].to_string_lossy().as_ref() {
            "--break" | "-b" => {
                index += 1;
                match args
                    .get(index)
                    .and_then(|value| value.to_string_lossy().parse().ok())
                {
                    Some(line) => breakpoints.push(line),
                    None => return usage_error("`--break` requires a line number."),
                }
            }
            flag if flag.starts_with('-') => {
                return usage_error(&format!("Unknown option `{flag}`."));
            }
            _ => {
                if path.is_some() {
                    return usage_error("`turch debug` accepts exactly one source file.");
                }
                path = Some(&args[index]);
            }
        }
        index += 1;
    }
    let Some(path) = path else {
        return usage_error("`turch debug` requires a source file.");
    };
    let path = Path::new(path);
    let mut output = io::stdout();
    match crate::debug::run(path, &breakpoints, io::stdin().lock(), &mut output) {
        Ok(()) => EXIT_SUCCESS,
        Err(diagnostics) => {
            let source = fs::read_to_string(path).unwrap_or_default();
            eprint!(
                "{}",
                render_all(&diagnostics, &path.to_string_lossy(), &source)
            );
            EXIT_SOURCE_ERROR
        }
    }
}

/// Build a native executable through the IR and the C prototype.
///
/// EXPERIMENTAL: only the IR scalar subset is supported. The pipeline is
/// TURCH -> checked AST -> IR -> C -> system C compiler -> executable.
/// Write a generated artifact atomically (temp file + rename). The linked
/// runtime files (`turch_runtime.c/.h`) have fixed names in the source
/// directory, so parallel `turch native` builds in one directory must never
/// observe a truncated file while gcc is reading it.
fn write_atomic(target: &Path, contents: &str) -> std::io::Result<()> {
    let temp = target.with_extension(format!("tmp{}", std::process::id()));
    fs::write(&temp, contents)?;
    match fs::rename(&temp, target) {
        Ok(()) => Ok(()),
        Err(error) => {
            let _ = fs::remove_file(&temp);
            Err(error)
        }
    }
}

fn native_command(args: &[OsString]) -> i32 {
    let mut path: Option<&OsString> = None;
    let mut executable: Option<std::path::PathBuf> = None;
    let mut index = 0;
    while index < args.len() {
        match args[index].to_string_lossy().as_ref() {
            "-o" => {
                index += 1;
                if index >= args.len() {
                    return usage_error("`-o` requires an output path.");
                }
                executable = Some(std::path::PathBuf::from(&args[index]));
            }
            flag if flag.starts_with('-') => {
                return usage_error(&format!("Unknown option `{flag}`."));
            }
            _ => {
                if path.is_some() {
                    return usage_error("`turch native` accepts exactly one source file.");
                }
                path = Some(&args[index]);
            }
        }
        index += 1;
    }
    let Some(path) = path else {
        return usage_error("`turch native` requires a source file.");
    };
    let path = Path::new(path);
    let display_path = path.display().to_string();
    let source = match fs::read_to_string(path) {
        Ok(source) => source,
        Err(error) => {
            eprintln!("error: could not read `{display_path}`: {error}");
            return EXIT_USAGE_ERROR;
        }
    };
    let program = match compile_file(path) {
        Ok(program) => program,
        Err(diagnostics) => {
            eprint!("{}", render_all(&diagnostics, &display_path, &source));
            return EXIT_SOURCE_ERROR;
        }
    };
    let mut ir = match crate::ir::IrProgram::lower(&program) {
        Ok(ir) => ir,
        Err(reason) => {
            eprintln!("error: the native prototype does not support this program: {reason}");
            return EXIT_SOURCE_ERROR;
        }
    };
    ir.fold_constants();
    let c_source = match ir.emit_c_linked("main") {
        Ok(c_source) => c_source,
        Err(reason) => {
            eprintln!("error: the native prototype does not support this program: {reason}");
            return EXIT_SOURCE_ERROR;
        }
    };
    let c_path = path.with_extension("native.c");
    // The runtime keeps fixed names because the generated C includes
    // "turch_runtime.h".
    let directory = path.parent().unwrap_or_else(|| Path::new("."));
    let runtime_c_path = directory.join("turch_runtime.c");
    let runtime_h_path = directory.join("turch_runtime.h");
    let executable = executable
        .unwrap_or_else(|| path.with_extension(if cfg!(windows) { "exe" } else { "out" }));
    // Incremental build: skip the C compiler when every generated file is
    // unchanged and the executable already exists.
    let artifacts = [
        (c_path.clone(), c_source),
        (
            runtime_c_path.clone(),
            crate::ir::IrProgram::runtime_source(),
        ),
        (
            runtime_h_path.clone(),
            crate::ir::IrProgram::runtime_header(),
        ),
    ];
    let unchanged = executable.exists()
        && artifacts.iter().all(|(target, contents)| {
            fs::read_to_string(target)
                .map(|existing| existing == *contents)
                .unwrap_or(false)
        });
    if unchanged {
        println!("Up to date {}", executable.display());
        return EXIT_SUCCESS;
    }
    for (target, contents) in &artifacts {
        if let Err(error) = write_atomic(target, contents) {
            eprintln!("error: could not write `{}`: {error}", target.display());
            return EXIT_USAGE_ERROR;
        }
    }
    match Command::new("gcc")
        .arg(&c_path)
        .arg(&runtime_c_path)
        .arg("-o")
        .arg(&executable)
        .status()
    {
        Ok(status) if status.success() => {
            println!("Built {}", executable.display());
            EXIT_SUCCESS
        }
        Ok(status) => status.code().unwrap_or(EXIT_SOURCE_ERROR),
        Err(error) => {
            eprintln!("error: could not run `gcc`: {error}");
            eprintln!("  = help: Install a C compiler or use `turch run`.");
            EXIT_USAGE_ERROR
        }
    }
}

/// Lint a checked file. Warnings do not change the exit code.
fn lint_command(args: &[OsString]) -> i32 {
    let path = match one_file(args, "lint") {
        Ok(path) => path,
        Err(code) => return code,
    };
    let display_path = path.display().to_string();
    let source = match fs::read_to_string(path) {
        Ok(source) => source,
        Err(error) => {
            eprintln!("error: could not read `{display_path}`: {error}");
            return EXIT_USAGE_ERROR;
        }
    };
    match compile_file(path) {
        Ok(program) => {
            let warnings = crate::lint::lint(&program);
            if warnings.is_empty() {
                println!("No lint warnings in {display_path}.");
            } else {
                eprint!("{}", render_all(&warnings, &display_path, &source));
            }
            EXIT_SUCCESS
        }
        Err(diagnostics) => {
            eprint!("{}", render_all(&diagnostics, &display_path, &source));
            EXIT_SOURCE_ERROR
        }
    }
}

fn polyglot_python(
    mode: &str,
    path: &Path,
    source: &str,
    display_path: &str,
    bridge_mode: crate::polyglot::common::BridgeMode,
    keep_artifacts: bool,
) -> i32 {
    let Some(language) = crate::polyglot::Language::preset("python") else {
        return usage_error("The Python preset is unavailable.");
    };
    let file_name = path
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_else(|| display_path.to_owned());
    let output_path = path.with_extension("polyglot.py");
    let built = match crate::polyglot::python::build(source, &file_name, &language, bridge_mode) {
        Ok(built) => built,
        Err(diagnostics) => {
            eprint!("{}", render_all(&diagnostics, display_path, source));
            return EXIT_SOURCE_ERROR;
        }
    };
    if let Err(error) = fs::write(&output_path, &built.source) {
        eprintln!(
            "error: could not write `{}`: {error}",
            output_path.display()
        );
        return EXIT_USAGE_ERROR;
    }
    if !built.lines_preserved {
        eprintln!(
            "note: generated Python is longer than the source; later traceback line numbers may shift."
        );
    }
    if mode == "build" {
        println!("Built {}", output_path.display());
        return EXIT_SUCCESS;
    }
    let turch_bin = std::env::current_exe().unwrap_or_else(|_| std::path::PathBuf::from("turch"));
    let python = std::env::var("PYTHON").unwrap_or_else(|_| "python".to_owned());
    match Command::new(&python)
        .arg(&output_path)
        .env("TURCH_BIN", &turch_bin)
        .status()
    {
        Ok(status) if status.success() && !keep_artifacts => {
            // A successful run leaves no generated module behind.
            let _ = fs::remove_file(&output_path);
            EXIT_SUCCESS
        }
        Ok(status) => status.code().unwrap_or(EXIT_SOURCE_ERROR),
        Err(error) => {
            eprintln!("error: could not run `{python}`: {error}");
            eprintln!("  = help: Set the PYTHON environment variable to your Python executable.");
            EXIT_USAGE_ERROR
        }
    }
}

/// Add a dependency to ./turch.pkg and refresh the lock file.
fn package_add_command(args: &[OsString]) -> i32 {
    let parts: Vec<String> = args
        .iter()
        .map(|argument| argument.to_string_lossy().to_string())
        .collect();
    if parts.len() < 2 || parts.len() > 3 {
        return usage_error("Usage: turch add <name> <path> [version-constraint]");
    }
    let manifest = Path::new("turch.pkg");
    let text = match fs::read_to_string(manifest) {
        Ok(text) => text,
        Err(error) => {
            eprintln!("error: could not read `turch.pkg`: {error}");
            eprintln!("  = help: create a manifest first (for example `name = app`).");
            return EXIT_USAGE_ERROR;
        }
    };
    let updated = match crate::package::add_dependency(
        &text,
        &parts[0],
        &parts[1],
        parts.get(2).map(String::as_str),
    ) {
        Ok(updated) => updated,
        Err(reason) => {
            eprintln!("error: {reason}");
            return EXIT_SOURCE_ERROR;
        }
    };
    if let Err(error) = fs::write(manifest, updated) {
        eprintln!("error: could not write `turch.pkg`: {error}");
        return EXIT_USAGE_ERROR;
    }
    println!("Added dependency `{}`", parts[0]);
    refresh_lock()
}

/// Resolve a package from ./turch.index and record it in ./turch.pkg.
fn package_install_command(args: &[OsString]) -> i32 {
    if args.is_empty() {
        return usage_error("Usage: turch install <name> [version-constraint]...");
    }
    let name = args[0].to_string_lossy().to_string();
    let constraints: Vec<String> = args[1..]
        .iter()
        .map(|argument| argument.to_string_lossy().to_string())
        .collect();
    let index = match crate::package::PackageIndex::load(Path::new("turch.index")) {
        Ok(index) => index,
        Err(error) => {
            eprintln!("error: {error}");
            return EXIT_USAGE_ERROR;
        }
    };
    let entry = match index.resolve(&name, &constraints) {
        Ok(Some(entry)) => entry.clone(),
        Ok(None) => {
            eprintln!("error: no version of `{name}` matches the constraints");
            return EXIT_SOURCE_ERROR;
        }
        Err(reason) => {
            eprintln!("error: {reason}");
            return EXIT_SOURCE_ERROR;
        }
    };
    let manifest_path = Path::new("turch.pkg");
    let text = match fs::read_to_string(manifest_path) {
        Ok(text) => text,
        Err(error) => {
            eprintln!("error: could not read `turch.pkg`: {error}");
            return EXIT_USAGE_ERROR;
        }
    };
    let manifest = match crate::package::Manifest::parse(&text) {
        Ok(manifest) => manifest,
        Err(reason) => {
            eprintln!("error: {reason}");
            return EXIT_SOURCE_ERROR;
        }
    };
    if manifest.dependencies.iter().any(|dep| dep.name == name) {
        println!("`{name}` is already declared");
    } else {
        let constraint = constraints.join(" ");
        let line = if constraint.is_empty() {
            format!("dependency {name} = {}\n", entry.version)
        } else {
            format!("dependency {name} = {constraint}\n")
        };
        let mut updated = text;
        if !updated.is_empty() && !updated.ends_with('\n') {
            updated.push('\n');
        }
        updated.push_str(&line);
        if let Err(error) = fs::write(manifest_path, updated) {
            eprintln!("error: could not write `turch.pkg`: {error}");
            return EXIT_USAGE_ERROR;
        }
        println!("Installed {name} {}", entry.version);
    }
    refresh_lock()
}

/// Resolve a package version from ./turch.index.
fn package_resolve_command(args: &[OsString]) -> i32 {
    if args.is_empty() {
        return usage_error("Usage: turch resolve <name> [version-constraint]...");
    }
    let name = args[0].to_string_lossy().to_string();
    let constraints: Vec<String> = args[1..]
        .iter()
        .map(|argument| argument.to_string_lossy().to_string())
        .collect();
    let index = match crate::package::PackageIndex::load(Path::new("turch.index")) {
        Ok(index) => index,
        Err(error) => {
            eprintln!("error: {error}");
            eprintln!(
                "  = help: write a `turch.index` with `package <name> <version> <path>` lines."
            );
            return EXIT_USAGE_ERROR;
        }
    };
    match index.resolve(&name, &constraints) {
        Ok(Some(entry)) => {
            println!("{} {} {}", entry.name, entry.version, entry.path.display());
            EXIT_SUCCESS
        }
        Ok(None) => {
            eprintln!(
                "error: no version of `{name}` matches `{}`",
                if constraints.is_empty() {
                    "any".to_owned()
                } else {
                    constraints.join("`, `")
                }
            );
            EXIT_SOURCE_ERROR
        }
        Err(reason) => {
            eprintln!("error: {reason}");
            EXIT_SOURCE_ERROR
        }
    }
}

/// Remove a dependency from ./turch.pkg and refresh the lock file.
fn package_remove_command(args: &[OsString]) -> i32 {
    if args.len() != 1 {
        return usage_error("Usage: turch remove <name>");
    }
    let name = args[0].to_string_lossy().to_string();
    let manifest = Path::new("turch.pkg");
    let text = match fs::read_to_string(manifest) {
        Ok(text) => text,
        Err(error) => {
            eprintln!("error: could not read `turch.pkg`: {error}");
            return EXIT_USAGE_ERROR;
        }
    };
    let updated = match crate::package::remove_dependency(&text, &name) {
        Ok(updated) => updated,
        Err(reason) => {
            eprintln!("error: {reason}");
            return EXIT_SOURCE_ERROR;
        }
    };
    if let Err(error) = fs::write(manifest, updated) {
        eprintln!("error: could not write `turch.pkg`: {error}");
        return EXIT_USAGE_ERROR;
    }
    println!("Removed dependency `{name}`");
    refresh_lock()
}

/// Source file name recorded in a generated polyglot artifact, if any.
fn artifact_owner(path: &Path) -> Option<String> {
    let text = fs::read_to_string(path).ok()?;
    let first = text.lines().next()?;
    let marker = " from ";
    let start = first.find(marker)? + marker.len();
    let token = first[start..].split_whitespace().next()?;
    // The header ends the sentence with a dot: "from demo.js. Do not edit."
    Some(token.trim_end_matches('.').to_owned())
}

/// Resolve the current directory's manifest and rewrite the lock file.
fn refresh_lock() -> i32 {
    let root = Path::new(".");
    match crate::package::resolve(root) {
        Ok(resolved) => match crate::package::write_lock(root, &resolved) {
            Ok(path) => {
                println!("Wrote {}", path.display());
                EXIT_SUCCESS
            }
            Err(reason) => {
                eprintln!("error: {reason}");
                EXIT_SOURCE_ERROR
            }
        },
        Err(reason) => {
            eprintln!("error: {reason}");
            EXIT_SOURCE_ERROR
        }
    }
}

/// Resolve local path dependencies from `turch.pkg` and update `turch.lock`,
/// or verify the lock with `--check`. No network, no registry, no code runs.
fn deps_command(args: &[OsString]) -> i32 {
    let mut check = false;
    let mut path: Option<&OsString> = None;
    for argument in args {
        match argument.to_string_lossy().as_ref() {
            "--check" => check = true,
            flag if flag.starts_with("--") => {
                return usage_error(&format!("Unknown option `{flag}`."));
            }
            _ => {
                if path.is_some() {
                    return usage_error("`turch deps` accepts at most one directory.");
                }
                path = Some(argument);
            }
        }
    }
    let root = path
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::PathBuf::from("."));
    if check {
        return match crate::package::verify_lock(&root) {
            Ok(drifted) if drifted.is_empty() => {
                println!("Dependencies are up to date.");
                EXIT_SUCCESS
            }
            Ok(drifted) => {
                eprintln!("error: dependency contents changed: {}", drifted.join(", "));
                eprintln!("  = help: Run `turch deps` to update the lock file.");
                EXIT_SOURCE_ERROR
            }
            Err(error) => {
                eprintln!("error: {error}");
                EXIT_USAGE_ERROR
            }
        };
    }
    match crate::package::resolve(&root) {
        Ok(resolved) => match crate::package::write_lock(&root, &resolved) {
            Ok(lock_path) => {
                for entry in &resolved {
                    println!(
                        "{} {} {:016x}",
                        entry.name,
                        entry.path.display(),
                        entry.hash
                    );
                }
                println!("Wrote {}", lock_path.display());
                EXIT_SUCCESS
            }
            Err(error) => {
                eprintln!("error: {error}");
                EXIT_USAGE_ERROR
            }
        },
        Err(error) => {
            eprintln!("error: {error}");
            EXIT_SOURCE_ERROR
        }
    }
}

/// Remove generated artifacts (`.tbc`, `.polyglot.*`) under a directory.
///
/// Only exact known suffixes are removed; source files are never touched.
fn clean_command(args: &[OsString]) -> i32 {
    if args.len() > 1 {
        return usage_error("`turch clean` accepts at most one directory.");
    }
    let root = args
        .first()
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::PathBuf::from("."));
    if !root.exists() {
        eprintln!("error: `{}` does not exist", root.display());
        return EXIT_USAGE_ERROR;
    }
    if !root.is_dir() {
        return usage_error("`turch clean` expects a directory.");
    }
    let mut removed = 0usize;
    clean_directory(&root, &mut removed);
    println!("Removed {removed} generated file(s).");
    EXIT_SUCCESS
}

fn clean_directory(directory: &Path, removed: &mut usize) {
    let Ok(entries) = fs::read_dir(directory) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            clean_directory(&path, removed);
        } else if is_generated_artifact(&path) && fs::remove_file(&path).is_ok() {
            println!("Removed {}", path.display());
            *removed += 1;
        }
    }
}

fn is_generated_artifact(path: &Path) -> bool {
    let Some(name) = path.file_name().map(|name| name.to_string_lossy()) else {
        return false;
    };
    name.ends_with(".tbc")
        || name.ends_with(".polyglot.mjs")
        || name.ends_with(".polyglot.mjs.map")
        || name.ends_with(".polyglot.bridge.mjs")
        || name.ends_with(".polyglot.mts")
        || name.ends_with(".polyglot.mts.map")
        || name.ends_with(".polyglot.py")
}

fn usage_error(message: &str) -> i32 {
    eprintln!("error: {message}");
    eprintln!();
    eprintln!("Run `turch help` for usage.");
    EXIT_USAGE_ERROR
}

fn print_help() {
    println!(
        "TURCH {VERSION} - One language. Every possibility.

Usage:
  turch <command> [arguments]

Compile and run:
  run [--vm] <file>  Execute a source file (interpreter, or bytecode VM with --vm)
                     Arguments after the file are passed to the program
  check <file>       Run the lexer, parser, and type checker without executing
  build <file>       Emit a .tbc bytecode listing for a checked source file
  test <file>        Run test_* functions returning Bool in the source file
  fmt <file>         Reindent a source file in place (whitespace only)
  lint <file>        Warn about suspicious code without executing it
  native <file> [-o exe]  Build a native executable through the IR and C (experimental subset)

Interactive and editor tools:
  repl               Start an interactive session over stdin/stdout
  lsp                Run the experimental language server on stdin/stdout
  debug <file> [--break N]  Run with the debugger (breakpoints, step, vars, bt)

Polyglot (TURCH inside host files):
  polyglot <cmd>     scan, check, extract, build, run, languages
  bridge             Internal bridge process used by the generated host code

Project and diagnostics:
  deps [--check] [dir]    Resolve local path dependencies and write turch.lock
  add <name> <path> [constraint]  Add a dependency to ./turch.pkg and refresh the lock
  resolve <name> [constraint]...  Resolve a version from ./turch.index
  install <name> [constraint]...  Resolve from ./turch.index and record it in ./turch.pkg
  remove <name>          Remove a dependency from ./turch.pkg and refresh the lock
  clean [dir]            Remove generated .tbc and .polyglot.* artifacts
  doc <file>             Generate Markdown API documentation
  backends               Show the backend capability matrix

Other:
  version            Print the compiler version
  help               Show this help

Options:
  -h, --help      Show this help
  -V, --version   Print the compiler version

Exit codes:
  0  Success
  1  Source compile error or runtime error
  2  Invalid command, missing file, or I/O error

Examples:
  turch run examples/hello.turch
  turch check examples/functions.turch
  turch polyglot run polyglot/examples/showcase/inventory.js

TURCH 0.2.0-beta provides a complete interpreter and an experimental bytecode
VM. Functions are declared at the top level; closures capture their defining
scope by value."
    );
}
