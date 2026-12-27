use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use crate::ast::{Item, Module, Program};
use crate::diagnostics::Diagnostic;

pub mod ast;
pub mod backend;
pub mod checker;
pub mod cli;
pub mod debug;
pub mod diagnostics;
pub mod docgen;
pub mod interpreter;
pub mod ir;
pub mod lexer;
pub mod lint;
pub mod lsp;
pub mod package;
pub mod parser;
pub mod polyglot;
pub mod pretty;
pub mod repl;
pub mod token;
pub mod types;
pub mod vm;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const LANGUAGE_VERSION: &str = "0.2.0-beta";

/// Compile a source string with no module resolution context.
pub fn compile(source: &str) -> Result<Program, Vec<Diagnostic>> {
    let base = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let program = load_source("main.turch", source, &base, &mut HashSet::new())?;
    checker::check(&program)?;
    Ok(program)
}

/// Compile a source file, resolving `import` declarations relative to it.
pub fn compile_file(path: &Path) -> Result<Program, Vec<Diagnostic>> {
    let mut stack = HashSet::new();
    let program = load_path(path, &mut stack)?;
    checker::check(&program)?;
    Ok(program)
}

/// Compile source to bytecode after static checking.
pub fn compile_vm(source: &str) -> Result<vm::Bytecode, Vec<Diagnostic>> {
    let program = compile(source)?;
    vm::compile(&program)
}

/// Execute source through the bytecode VM.
pub fn run_vm_source<W: Write>(source: &str, output: &mut W) -> Result<(), Vec<Diagnostic>> {
    let bytecode = compile_vm(source)?;
    vm::run(&bytecode, output)
}

/// Check a source string without executing it.
pub fn check_source(source: &str) -> Result<(), Vec<Diagnostic>> {
    compile(source).map(|_| ())
}

/// Check a source file and its imports without executing it.
pub fn check_file(path: &Path) -> Result<(), Vec<Diagnostic>> {
    compile_file(path).map(|_| ())
}

/// Compile and execute a source string, writing `print` output to `output`.
pub fn run_source<W: Write>(source: &str, output: &mut W) -> Result<(), Vec<Diagnostic>> {
    let program = compile(source)?;
    interpreter::run(&program, output)
}

/// Compile and execute a source file and its imports.
pub fn run_file<W: Write>(path: &Path, output: &mut W) -> Result<(), Vec<Diagnostic>> {
    let program = compile_file(path)?;
    interpreter::run(&program, output)
}

fn load_path(path: &Path, stack: &mut HashSet<PathBuf>) -> Result<Program, Vec<Diagnostic>> {
    let key = canonical_key(path);
    if !stack.insert(key.clone()) {
        return Err(vec![Diagnostic::new(
            "E0240",
            format!("Circular import of `{}`", path.display()),
            None,
        )
        .with_help(
            "Break the cycle by moving shared declarations into a third module.",
        )]);
    }

    let source = fs::read_to_string(path).map_err(|error| {
        vec![Diagnostic::new(
            "E0241",
            format!("Cannot read module `{}`: {error}", path.display()),
            None,
        )]
    })?;

    let base = path
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."));
    let result = load_source(&path.to_string_lossy(), &source, &base, stack);
    stack.remove(&key);
    // Module diagnostics carry no file name; name the module so a reader does
    // not mistake them for errors in the importing file.
    result.map_err(|diagnostics| {
        diagnostics
            .into_iter()
            .map(|diagnostic| {
                diagnostic.with_note(format!("while loading module `{}`", path.display()))
            })
            .collect::<Vec<_>>()
    })
}

const STDLIB_MODULES: [&str; 11] = [
    "math",
    "string",
    "collections",
    "io",
    "time",
    "system",
    "path",
    "testing",
    "json",
    "error",
    "net",
];

fn load_source(
    source_name: &str,
    source: &str,
    base: &Path,
    stack: &mut HashSet<PathBuf>,
) -> Result<Program, Vec<Diagnostic>> {
    let tokens = lexer::lex(source)?;
    // Recover at statement boundaries so a file reports several independent
    // syntax errors instead of only the first one.
    let (mut program, parse_diagnostics) = parser::parse_recovering(&tokens);
    if !parse_diagnostics.is_empty() {
        return Err(parse_diagnostics);
    }

    let mut imports = Vec::new();
    for item in &program.items {
        if let Item::Import(import) = item {
            imports.push(import.clone());
        }
    }

    let mut aliases = HashSet::new();
    for import in imports {
        if !aliases.insert(import.alias.clone()) {
            return Err(vec![Diagnostic::new(
                "E0207",
                format!("Duplicate import alias `{}`", import.alias),
                Some(import.path_span),
            )
            .with_help("Use `as` to give each imported module a unique name.")]);
        }

        if STDLIB_MODULES.contains(&import.module.as_str()) {
            program.stdlib.push(crate::ast::StdlibImport {
                name: import.module,
                alias: import.alias,
            });
            continue;
        }

        let local_path = base.join(format!("{}.turch", import.module));
        // A module can also come from a resolved package dependency
        // (`turch.pkg` at or above the importing file).
        let module_path = if local_path.exists() {
            local_path
        } else {
            match crate::package::find_module(base, &import.module) {
                Some(found) => found,
                None => local_path,
            }
        };
        if !module_path.exists() {
            return Err(vec![Diagnostic::new(
                "E0241",
                format!("Module `{}` not found", import.module),
                Some(import.path_span),
            )
            .with_help(format!(
                "Expected file `{}` next to the importing source file.",
                module_path.display()
            ))]);
        }

        let module_program = load_path(&module_path, stack)?;
        // Kept for diagnostics: spans in the module AST index this text.
        let module_source = fs::read_to_string(&module_path).unwrap_or_default();
        program.modules.push(Module {
            alias: import.alias,
            path: module_path.to_string_lossy().to_string(),
            program: Box::new(module_program),
            source: module_source,
        });
    }

    // Imports are transitive. Modules nested inside a loaded module are moved
    // to this program's flat module list so every alias is visible everywhere,
    // matching TURCH's flat namespace. Standard-library aliases are flattened
    // the same way.
    let mut queue: std::collections::VecDeque<Module> = program.modules.drain(..).collect();
    let mut flat: Vec<Module> = Vec::new();
    let mut aliases: HashMap<String, String> = HashMap::new();
    while let Some(mut module) = queue.pop_front() {
        let nested: Vec<Module> = std::mem::take(&mut module.program.modules);
        for import in &module.program.stdlib {
            if !program
                .stdlib
                .iter()
                .any(|existing| existing.alias == import.alias)
            {
                program.stdlib.push(import.clone());
            }
        }
        queue.extend(nested);

        if let Some(existing) = aliases.get(&module.alias) {
            if *existing != module.path {
                return Err(vec![Diagnostic::new(
                    "E0207",
                    format!(
                        "Module alias `{}` refers to two different files",
                        module.alias
                    ),
                    None,
                )
                .with_help("Rename one import with `as` to give it a unique alias.")]);
            }
        }
        aliases.insert(module.alias.clone(), module.path.clone());
        if !flat
            .iter()
            .any(|existing| existing.alias == module.alias && existing.path == module.path)
        {
            flat.push(module);
        }
    }
    program.modules = flat;

    let _ = source_name;
    Ok(program)
}

fn canonical_key(path: &Path) -> PathBuf {
    fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}
