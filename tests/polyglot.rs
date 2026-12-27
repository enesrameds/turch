use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use turch::polyglot::{process, Language};

static NEXT_DIR: AtomicU64 = AtomicU64::new(0);

struct Workspace {
    root: PathBuf,
}

impl Workspace {
    fn new() -> Self {
        let id = NEXT_DIR.fetch_add(1, Ordering::Relaxed);
        let root =
            std::env::temp_dir().join(format!("turch_polyglot_{}_{}", std::process::id(), id));
        fs::create_dir_all(&root).unwrap();
        Self { root }
    }

    fn write(&self, name: &str, contents: &str) -> PathBuf {
        let path = self.root.join(name);
        fs::write(&path, contents).unwrap();
        path
    }
}

impl Drop for Workspace {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn exe() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_turch"))
}

fn cli(cwd: &Path, args: &[&str]) -> (i32, String, String) {
    cli_with_env(cwd, args, &[])
}

fn cli_with_env(cwd: &Path, args: &[&str], envs: &[(&str, &str)]) -> (i32, String, String) {
    let mut command = Command::new(exe());
    command.args(args).current_dir(cwd);
    for (key, value) in envs {
        command.env(key, value);
    }
    let output = command.output().expect("turch binary should run");
    (
        output.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&output.stdout).to_string(),
        String::from_utf8_lossy(&output.stderr).to_string(),
    )
}

fn codes(diagnostics: &[turch::diagnostics::Diagnostic]) -> Vec<&str> {
    diagnostics.iter().map(|d| d.code).collect()
}

fn js() -> Language {
    Language::preset("javascript").unwrap()
}

fn python() -> Language {
    Language::preset("python").unwrap()
}

#[test]
fn marker_whitespace_variants_are_recognized() {
    // Indentation, a tab after `//`, trailing spaces, and no space all count,
    // as long as the comment is the first non-whitespace text of the line.
    let source = "// @turch\nlet a = 1\n// @endturch\n\t// @turch\nlet b = 2\n\t// @endturch\n//\t@turch\nlet c = 3\n//\t@endturch\n// @turch   \nlet d = 4\n// @endturch   \n//@turch\nlet e = 5\n//@endturch\n    // @turch\nlet f = 6\n    // @endturch\n";
    let parsed = process(source, &js()).unwrap();
    assert_eq!(parsed.blocks.len(), 6);
    let (generated, _) = parsed.extract(source);
    assert_eq!(
        generated,
        "let a = 1\nlet b = 2\nlet c = 3\nlet d = 4\nlet e = 5\nlet f = 6\n"
    );
}

#[test]
fn extracts_a_basic_block() {
    let source = "const before = 1;\n// @turch\nlet x = 10\n// @endturch\nconst after = 2;\n";
    let parsed = process(source, &js()).unwrap();
    assert_eq!(parsed.blocks.len(), 1);
    assert_eq!(parsed.blocks[0].open_line, 2);
    assert_eq!(parsed.blocks[0].close_line, 4);
    let (generated, _) = parsed.extract(source);
    assert_eq!(generated, "let x = 10\n");
}

#[test]
fn extracts_multiple_blocks_and_empty_blocks() {
    let source = "// @turch\nlet a = 1\n// @endturch\nbetween\n// @turch\n// @endturch\n// @turch\nlet b = a + 1\n// @endturch\n";
    let parsed = process(source, &js()).unwrap();
    assert_eq!(parsed.blocks.len(), 3);
    let (generated, _) = parsed.extract(source);
    assert_eq!(generated, "let a = 1\nlet b = a + 1\n");
}

#[test]
fn blocks_share_one_scope() {
    let source = "// @turch\nstruct Pair {\n    left: Int,\n    right: Int\n}\n// @endturch\nmid\n// @turch\nlet p = Pair { left: 1, right: 2 }\nprint(p.left + p.right)\n// @endturch\n";
    let parsed = process(source, &js()).unwrap();
    let unit = parsed.check_unit(source).unwrap();
    turch::check_source(&unit.source).expect("blocks should share scope");
}

#[test]
fn missing_terminator_is_e0501() {
    let source = "// @turch\nlet x = 1\n";
    let errors = process(source, &js()).unwrap_err();
    assert_eq!(codes(&errors), vec!["E0501"]);
}

#[test]
fn unexpected_terminator_is_e0502() {
    let source = "let x = 1;\n// @endturch\n";
    let errors = process(source, &js()).unwrap_err();
    assert_eq!(codes(&errors), vec!["E0502"]);
}

#[test]
fn nested_open_is_e0503() {
    let source = "// @turch\n// @turch\n// @endturch\n";
    let errors = process(source, &js()).unwrap_err();
    assert_eq!(codes(&errors), vec!["E0503"]);
}

#[test]
fn utf8_bom_is_preserved_in_offsets_but_ignored() {
    let source = "\u{feff}// @turch\nlet x = 1\n// @endturch\n";
    let parsed = process(source, &js()).unwrap();
    assert_eq!(parsed.blocks.len(), 1);
    let (generated, _) = parsed.extract(source);
    assert_eq!(generated, "let x = 1\n");
}

#[test]
fn unicode_content_round_trips() {
    let source = "// @turch\nlet s = \"merhaba dünya ✓\"\nprint(s)\n// @endturch\n";
    let parsed = process(source, &js()).unwrap();
    let unit = parsed.check_unit(source).unwrap();
    turch::check_source(&unit.source).unwrap();
    let (generated, _) = parsed.extract(source);
    assert!(generated.contains("merhaba dünya ✓"));
}

#[test]
fn crlf_and_lf_are_both_accepted() {
    let lf = "// @turch\nlet x = 1\n// @endturch\n";
    let crlf = "// @turch\r\nlet x = 1\r\n// @endturch\r\n";
    for source in [lf, crlf] {
        let parsed = process(source, &js()).unwrap();
        let unit = parsed.check_unit(source).unwrap();
        turch::check_source(&unit.source).unwrap();
    }
}

#[test]
fn marker_like_text_in_strings_is_not_a_marker() {
    let source = "const a = \"// @turch\";\nconst b = `// @endturch`;\nlet x = 1;\n";
    let parsed = process(source, &js()).unwrap();
    assert!(parsed.blocks.is_empty());
}

#[test]
fn marker_like_text_in_python_triple_quotes_is_not_a_marker() {
    let source = "s = \"\"\"\n# @turch\n\"\"\"\nlet x = 1\n";
    let parsed = process(source, &python()).unwrap();
    assert!(parsed.blocks.is_empty());
}

#[test]
fn unrelated_comments_are_not_markers() {
    let source = "// note: @turch goes here later\n/* @turch */\nlet x = 1;\n";
    let parsed = process(source, &js()).unwrap();
    assert!(parsed.blocks.is_empty());
}

#[test]
fn braces_and_multiline_expressions_are_preserved() {
    let source = "// @turch\nif true {\n    let x = [1, 2, 3]\n    print(x[0])\n}\n// @endturch\n";
    let parsed = process(source, &js()).unwrap();
    let unit = parsed.check_unit(source).unwrap();
    turch::check_source(&unit.source).unwrap();
}

#[test]
fn html_block_comment_markers() {
    let source = "<p>hi</p>\n<!-- @turch -->\nlet x = 1\n<!-- @endturch -->\n";
    let language = Language::preset("html").unwrap();
    let parsed = process(source, &language).unwrap();
    assert_eq!(parsed.blocks.len(), 1);
    let (generated, _) = parsed.extract(source);
    assert_eq!(generated, "let x = 1\n");
}

#[test]
fn python_hash_markers_and_directives() {
    let source = "# @turch\n# @import base: Int\n# @export doubled\nlet doubled = host.base * 2\n# @endturch\nprint(doubled)\n";
    let parsed = process(source, &python()).unwrap();
    assert_eq!(parsed.interface.imports.len(), 1);
    assert_eq!(parsed.interface.exports.len(), 1);
    let unit = parsed.check_unit(source).unwrap();
    turch::check_source(&unit.source).unwrap();
}

#[test]
fn duplicate_host_import_is_e0506() {
    let source = "// @turch\n// @import value: Int\n// @import value: Int\nlet x = host.value\n// @endturch\n";
    let errors = process(source, &js()).unwrap_err();
    assert!(codes(&errors).contains(&"E0506"));
}

#[test]
fn unsupported_host_import_type_is_e0507() {
    let source = "// @turch\n// @import users: [Int]\nlet x = 1\n// @endturch\n";
    let parsed = process(source, &js()).unwrap();
    let errors = parsed.check_unit(source).unwrap_err();
    assert!(codes(&errors).contains(&"E0507"));
}

#[test]
fn turch_error_maps_back_to_the_host_line() {
    let source = "const a = 1;\n// @turch\nlet x = missing_name + 1\n// @endturch\n";
    let parsed = process(source, &js()).unwrap();
    let unit = parsed.check_unit(source).unwrap();
    let errors = turch::check_source(&unit.source).unwrap_err();
    let mapped = unit
        .source_map
        .map_span(errors[0].span.unwrap())
        .expect("span should map");
    let line = source[..mapped.start].matches('\n').count() + 1;
    assert_eq!(line, 3, "error should point at the host block line");
}

#[test]
fn strict_mode_treats_a_block_as_pure_turch() {
    // Without --mixed, a block is TURCH and host statements are TURCH errors.
    let source = "// @turch\nlet x = 10;\nconst y = 20;\n// @endturch\n";
    let parsed = process(source, &js()).unwrap();
    let unit = parsed.check_unit(source).unwrap();
    assert!(turch::check_source(&unit.source).is_err());
}

#[test]
fn mixed_mode_classifies_turch_and_host_segments() {
    let source = "// @turch\nlet x = 10;\nconst y = 20;\nlet z = x + 1;\nconst values = [1, 2, 3].map(n => n * z);\nprint(z)\n// @endturch\n";
    let parsed = process(source, &js()).unwrap();
    let mixed = turch::polyglot::analyze_mixed(&parsed, source, &js()).unwrap();
    let ownership: Vec<turch::polyglot::Ownership> =
        mixed[0].nodes.iter().map(|node| node.language).collect();
    use turch::polyglot::Ownership::{Host, Turch};
    assert_eq!(ownership, vec![Turch, Host, Turch, Host, Turch]);

    let unit = parsed.mixed_check_unit(source, &mixed).unwrap();
    turch::check_source(&unit.source).expect("mixed TURCH segments should check");
}

#[test]
fn mixed_mode_keeps_host_values_out_of_the_turch_check() {
    // `name` is a host binding; TURCH must not be checked as if it were TURCH.
    let source = "// @turch\nlet greeting = \"hi\";\nconst name = \"Enes\";\n// @endturch\n";
    let parsed = process(source, &js()).unwrap();
    let mixed = turch::polyglot::analyze_mixed(&parsed, source, &js()).unwrap();
    let unit = parsed.mixed_check_unit(source, &mixed).unwrap();
    turch::check_source(&unit.source).unwrap();
}

#[test]
fn mixed_mode_multiline_host_callback() {
    let source = "// @turch\nconst adults = users.filter(user => {\n    return user.age >= 18;\n});\nlet count = 1\n// @endturch\n";
    let parsed = process(source, &js()).unwrap();
    let mixed = turch::polyglot::analyze_mixed(&parsed, source, &js()).unwrap();
    assert_eq!(mixed[0].nodes[0].language, turch::polyglot::Ownership::Host);
    assert_eq!(mixed[0].nodes[0].lines.len(), 3);
    let unit = parsed.mixed_check_unit(source, &mixed).unwrap();
    turch::check_source(&unit.source).unwrap();
}

#[test]
fn mixed_mode_ambiguous_segment_is_reported() {
    let source = "// @turch\nfoo bar baz\n// @endturch\n";
    let parsed = process(source, &js()).unwrap();
    let errors = turch::polyglot::analyze_mixed(&parsed, source, &js()).unwrap_err();
    assert_eq!(errors[0].code, "E0508");
}

#[test]
fn mixed_mode_explicit_host_annotation() {
    let source = "// @turch\n// @host\nprint(x)\n// @endturch\n";
    let parsed = process(source, &js()).unwrap();
    let mixed = turch::polyglot::analyze_mixed(&parsed, source, &js()).unwrap();
    assert_eq!(mixed[0].nodes[0].language, turch::polyglot::Ownership::Host);
    let unit = parsed.mixed_check_unit(source, &mixed).unwrap();
    turch::check_source(&unit.source).unwrap();
}

#[test]
fn mixed_mode_does_not_hide_turch_errors() {
    let source = "// @turch\nlet x = nope + 1\n// @endturch\n";
    let parsed = process(source, &js()).unwrap();
    let mixed = turch::polyglot::analyze_mixed(&parsed, source, &js()).unwrap();
    let unit = parsed.mixed_check_unit(source, &mixed).unwrap();
    let errors = turch::check_source(&unit.source).unwrap_err();
    assert_eq!(errors[0].code, "E0201");
}

#[test]
fn mixed_mode_duplicate_turch_declarations_are_rejected() {
    let source = "// @turch\nlet x = 1\nlet x = 2\n// @endturch\n";
    let parsed = process(source, &js()).unwrap();
    let mixed = turch::polyglot::analyze_mixed(&parsed, source, &js()).unwrap();
    let unit = parsed.mixed_check_unit(source, &mixed).unwrap();
    let errors = turch::check_source(&unit.source).unwrap_err();
    assert!(errors.iter().any(|error| error.code == "E0208"));
}

#[test]
fn cli_mixed_scan_and_check() {
    let workspace = Workspace::new();
    let file = workspace.write(
        "mixed.js",
        "// @turch\nlet x = 10;\nconst y = 20;\nprint(x)\n// @endturch\n",
    );
    let path = file.to_string_lossy().to_string();

    let (code, stdout, _) = cli(&workspace.root, &["polyglot", "scan", &path, "--mixed"]);
    assert_eq!(code, 0);
    assert!(stdout.contains("node 1: TURCH"));
    assert!(stdout.contains("node 2: HOST"));

    let (code, stdout, _) = cli(&workspace.root, &["polyglot", "check", &path, "--mixed"]);
    assert_eq!(code, 0);
    assert!(stdout.contains("no issues found"));
}

fn bridge(input: &str) -> Vec<turch::polyglot::json::Json> {
    use std::io::Write as _;
    use std::process::Stdio;
    let mut child = Command::new(exe())
        .arg("bridge")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("bridge should start");
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert_eq!(output.status.code(), Some(0));
    String::from_utf8(output.stdout)
        .unwrap()
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| turch::polyglot::json::parse(line).expect("bridge output is JSON"))
        .collect()
}

#[test]
fn bridge_executes_and_keeps_state() {
    let responses = bridge(
        "{\"id\":1,\"code\":\"let x = 10\\nprint(x)\"}\n{\"id\":2,\"code\":\"let y = x + 5\"}\n",
    );
    assert_eq!(responses.len(), 2);
    assert_eq!(
        responses[0].get("output"),
        Some(&turch::polyglot::json::Json::String("10\n".to_owned()))
    );
    assert_eq!(
        responses[1].get("bindings").and_then(|b| b.get("y")),
        Some(&turch::polyglot::json::Json::Int(15))
    );
}

#[test]
fn bridge_injects_host_values() {
    let responses = bridge("{\"id\":1,\"code\":\"let b = a * 3\",\"host\":{\"a\":2}}\n");
    assert_eq!(
        responses[0].get("bindings").and_then(|b| b.get("b")),
        Some(&turch::polyglot::json::Json::Int(6))
    );
}

#[test]
fn bridge_calls_turch_functions() {
    let responses = bridge(
        "{\"id\":1,\"code\":\"fn double(n: Int) -> Int { return n * 2 }\"}\n{\"id\":2,\"call\":\"double\",\"args\":[21]}\n",
    );
    assert_eq!(
        responses[1].get("value"),
        Some(&turch::polyglot::json::Json::Int(42))
    );
}

#[test]
fn bridge_reports_errors_with_location() {
    let responses = bridge("{\"id\":1,\"code\":\"let bad = missing + 1\"}\n");
    assert_eq!(
        responses[0].get("ok"),
        Some(&turch::polyglot::json::Json::Bool(false))
    );
    let error = responses[0].get("errors").unwrap();
    let turch::polyglot::json::Json::Array(errors) = error else {
        panic!("errors should be an array");
    };
    assert_eq!(
        errors[0].get("line"),
        Some(&turch::polyglot::json::Json::Int(1))
    );
    assert_eq!(
        errors[0].get("column"),
        Some(&turch::polyglot::json::Json::Int(11))
    );
}

#[test]
fn bridge_reports_unconvertible_values() {
    let responses = bridge("{\"id\":1,\"code\":\"let f = fn(x: Int) -> Int { return x }\"}\n");
    let turch::polyglot::json::Json::Array(items) = responses[0].get("unconvertible").unwrap()
    else {
        panic!("unconvertible should be an array");
    };
    assert_eq!(
        items[0].get("name"),
        Some(&turch::polyglot::json::Json::String("f".to_owned()))
    );
}

#[test]
fn bridge_rejects_null_host_values_and_bad_json() {
    let responses = bridge(
        "{\"id\":1,\"code\":\"let x = 1\",\"host\":{\"n\":null}}\nnot json\n{\"id\":3,\"code\":\"let z = 2\"}\n",
    );
    assert_eq!(
        responses[0].get("ok"),
        Some(&turch::polyglot::json::Json::Bool(false))
    );
    assert_eq!(
        responses[1].get("ok"),
        Some(&turch::polyglot::json::Json::Bool(false))
    );
    // The session survives malformed requests.
    assert_eq!(
        responses[2].get("ok"),
        Some(&turch::polyglot::json::Json::Bool(true))
    );
}

fn node_available() -> bool {
    Command::new("node")
        .arg("--version")
        .output()
        .map(|output| output.status.success())
        .unwrap_or(false)
}

/// Run `turch polyglot run|build` on a source file and return its result.
fn polyglot_cli(workspace: &Workspace, mode: &str, path: &Path) -> (i32, String, String) {
    let path = path.to_string_lossy().to_string();
    cli(&workspace.root, &["polyglot", mode, &path])
}

#[test]
fn js_shared_scope_both_directions() {
    if !node_available() {
        eprintln!("skipping: node is not installed");
        return;
    }
    let workspace = Workspace::new();
    let file = workspace.write(
        "shared.js",
        "const hostValue = 20;\n\n// @turch\nlet turchValue = 10;\nlet result = hostValue + turchValue;\n// @endturch\n\nconst only = 7;\n\n// @turch\nlet doubled = only * 2;\n// @endturch\n\nconsole.log(result, doubled);\n",
    );
    let (code, stdout, stderr) = polyglot_cli(&workspace, "run", &file);
    assert_eq!(code, 0, "stderr: {stderr}");
    assert_eq!(stdout.trim(), "30 14");
}

#[test]
fn js_turch_declaration_visible_in_host_code() {
    if !node_available() {
        return;
    }
    let workspace = Workspace::new();
    let file = workspace.write(
        "reverse.js",
        "// @turch\nlet result = 42;\n// @endturch\n\nconsole.log(result);\n",
    );
    let (code, stdout, stderr) = polyglot_cli(&workspace, "run", &file);
    assert_eq!(code, 0, "stderr: {stderr}");
    assert_eq!(stdout.trim(), "42");
}

#[test]
fn js_host_objects_and_arrays_cross_into_turch() {
    if !node_available() {
        return;
    }
    let workspace = Workspace::new();
    let file = workspace.write(
        "objects.js",
        "const user = { name: \"Enes\", age: 17, address: { city: \"Istanbul\" } };\nconst numbers = [3, 4, 5];\n\n// @turch\nlet greeting = \"Hello \" + user.name;\nlet nextAge = user.age + 1;\nlet city = user.address.city;\nlet first = numbers[0];\n// @endturch\n\nconsole.log(greeting, nextAge, city, first);\n",
    );
    let (code, stdout, stderr) = polyglot_cli(&workspace, "run", &file);
    assert_eq!(code, 0, "stderr: {stderr}");
    assert_eq!(stdout.trim(), "Hello Enes 18 Istanbul 3");
}

#[test]
fn js_turch_function_called_from_host() {
    if !node_available() {
        return;
    }
    let workspace = Workspace::new();
    let file = workspace.write(
        "functions.js",
        "// @turch\nfn double(x: Int) -> Int {\n    return x * 2\n}\n// @endturch\n\nconsole.log(double(21));\n",
    );
    let (code, stdout, stderr) = polyglot_cli(&workspace, "run", &file);
    assert_eq!(code, 0, "stderr: {stderr}");
    assert_eq!(stdout.trim(), "42");
}

#[test]
fn js_multiple_blocks_share_state() {
    if !node_available() {
        return;
    }
    let workspace = Workspace::new();
    let file = workspace.write(
        "blocks.js",
        "// @turch\nlet total = 1;\n// @endturch\n// @turch\ntotal = total + 1;\n// @endturch\n// @turch\nlet final = total * 10;\n// @endturch\nconsole.log(final);\n",
    );
    let (code, stdout, stderr) = polyglot_cli(&workspace, "run", &file);
    assert_eq!(code, 0, "stderr: {stderr}");
    assert_eq!(stdout.trim(), "20");
}

#[test]
fn js_empty_block_is_allowed() {
    if !node_available() {
        return;
    }
    let workspace = Workspace::new();
    let file = workspace.write("empty.js", "// @turch\n// @endturch\nconsole.log(1);\n");
    let (code, stdout, stderr) = polyglot_cli(&workspace, "run", &file);
    assert_eq!(code, 0, "stderr: {stderr}");
    assert_eq!(stdout.trim(), "1");
}

#[test]
fn js_turch_error_reports_host_line() {
    if !node_available() {
        return;
    }
    let workspace = Workspace::new();
    let file = workspace.write(
        "terr.js",
        "const a = 1;\n// @turch\nlet ok = 1;\nlet bad = missing_name;\n// @endturch\n",
    );
    let (code, _, stderr) = polyglot_cli(&workspace, "run", &file);
    assert_eq!(code, 1);
    assert!(
        stderr.contains("terr.js:4"),
        "expected the host line in: {stderr}"
    );
    assert!(stderr.contains("TURCH error"));
}

#[test]
fn js_error_keeps_original_location() {
    if !node_available() {
        return;
    }
    let workspace = Workspace::new();
    let file = workspace.write(
        "jerr.js",
        "const a = 1;\n// @turch\nlet ok = 1;\n// @endturch\nconsole.log(doesNotExist);\n",
    );
    let (code, _, stderr) = polyglot_cli(&workspace, "run", &file);
    assert_eq!(code, 1);
    assert!(
        stderr.contains("jerr.js:5"),
        "expected the original line in: {stderr}"
    );
    assert!(stderr.contains("doesNotExist is not defined"));
}

#[test]
fn js_host_turch_collision_is_e0509() {
    let workspace = Workspace::new();
    let file = workspace.write(
        "collide.js",
        "const value = 1;\n// @turch\nlet value = 2;\n// @endturch\n",
    );
    let (code, _, stderr) = polyglot_cli(&workspace, "build", &file);
    assert_eq!(code, 1);
    assert!(stderr.contains("E0509"));
}

#[test]
fn js_bom_crlf_and_marker_like_strings() {
    if !node_available() {
        return;
    }
    let workspace = Workspace::new();
    let file = workspace.write(
        "edge.js",
        "\u{feff}const s = \"// @turch\";\r\nconst t = `template @turch here`;\r\n// @turch\r\nlet value = 7;\r\n// @endturch\r\nconsole.log(s, t, value);\r\n",
    );
    let (code, stdout, stderr) = polyglot_cli(&workspace, "run", &file);
    assert_eq!(code, 0, "stderr: {stderr}");
    assert_eq!(stdout.trim(), "// @turch template @turch here 7");
}

#[test]
fn js_build_writes_the_module_and_source_map() {
    let workspace = Workspace::new();
    let file = workspace.write(
        "artifact.js",
        "// @turch\nlet x = 1;\n// @endturch\nconsole.log(x);\n",
    );
    let (code, stdout, stderr) = polyglot_cli(&workspace, "build", &file);
    assert_eq!(code, 0, "stderr: {stderr}");
    assert!(stdout.contains("Built"));
    let module = workspace.root.join("artifact.polyglot.mjs");
    let map = workspace.root.join("artifact.polyglot.mjs.map");
    assert!(module.exists());
    assert!(map.exists());
    let source = fs::read_to_string(module).unwrap();
    assert!(source.contains("sourceMappingURL"));
}

#[test]
fn ts_types_are_stripped_and_host_code_runs() {
    if !node_available() || !tsc_available() {
        assert!(
            std::env::var("TURCH_REQUIRE_TOOLCHAINS").is_err(),
            "node/tsc required but missing (TURCH_REQUIRE_TOOLCHAINS is set)"
        );
        eprintln!("skipping: node or tsc is not installed");
        return;
    }
    let workspace = Workspace::new();
    let file = workspace.write(
        "typed.ts",
        "interface User { name: string; age: number }\nconst user: User = { name: \"Enes\", age: 17 };\n\n// @turch\nlet greeting = \"Hello \" + user.name;\nlet nextAge = user.age + 1;\n// @endturch\n\nconst label: string = greeting;\nconsole.log(label, nextAge);\n",
    );
    let (code, stdout, stderr) = polyglot_cli(&workspace, "run", &file);
    assert_eq!(code, 0, "stderr: {stderr}");
    assert_eq!(stdout.trim(), "Hello Enes 18");
}

#[test]
fn ts_type_error_is_reported_at_the_host_line() {
    if !tsc_available() {
        assert!(
            std::env::var("TURCH_REQUIRE_TOOLCHAINS").is_err(),
            "tsc required but missing (TURCH_REQUIRE_TOOLCHAINS is set)"
        );
        eprintln!("skipping: tsc is not installed");
        return;
    }
    let workspace = Workspace::new();
    let file = workspace.write(
        "typeerr.ts",
        "const fine: number = 1;\nconst broken: number = \"nope\";\nconsole.log(broken);\n",
    );
    let (code, _, stderr) = polyglot_cli(&workspace, "run", &file);
    assert_eq!(code, 1);
    assert!(
        stderr.contains("typeerr.ts:2"),
        "expected the host line in: {stderr}"
    );
    assert!(stderr.contains("TS2322"));
}

#[test]
fn tsx_is_rejected_with_a_clear_message() {
    let workspace = Workspace::new();
    let file = workspace.write("view.tsx", "const view = <div />;\n");
    let (code, _, stderr) = polyglot_cli(&workspace, "build", &file);
    assert_eq!(code, 2);
    assert!(stderr.contains("TSX"));
}

fn python_bin() -> Option<String> {
    if let Ok(path) = std::env::var("PYTHON") {
        return Some(path);
    }
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        let candidate = format!("{local}\\Programs\\Python\\Python312\\python.exe");
        if Path::new(&candidate).exists() {
            return Some(candidate);
        }
    }
    for candidate in ["python", "python3"] {
        if Command::new(candidate).arg("--version").output().is_ok() {
            return Some(candidate.to_owned());
        }
    }
    None
}

fn polyglot_python(
    workspace: &Workspace,
    mode: &str,
    path: &Path,
    python: &str,
) -> (i32, String, String) {
    let path = path.to_string_lossy().to_string();
    cli_with_env(
        &workspace.root,
        &["polyglot", mode, &path],
        // The host program's own stdout encoding is not polyglot's concern;
        // force UTF-8 so unicode assertions are about the bridge, not cp1254.
        &[("PYTHON", python), ("PYTHONIOENCODING", "utf-8")],
    )
}

#[test]
fn py_shared_scope_both_directions() {
    let Some(python) = python_bin() else {
        eprintln!("skipping: python is not installed");
        return;
    };
    let workspace = Workspace::new();
    let file = workspace.write(
        "shared.py",
        "host_value = 20\nuser = {\"name\": \"Enes\", \"age\": 17}\n\n# @turch\nlet turch_value = 10\nlet result = host_value + turch_value\nlet greeting = \"Hello \" + user.name\n# @endturch\n\nprint(result)\nprint(greeting)\n",
    );
    let (code, stdout, stderr) = polyglot_python(&workspace, "run", &file, &python);
    assert_eq!(code, 0, "stderr: {stderr}");
    assert_eq!(stdout.replace("\r\n", "\n"), "30\nHello Enes\n");
}

#[test]
fn py_turch_declaration_visible_in_host_code() {
    let Some(python) = python_bin() else {
        return;
    };
    let workspace = Workspace::new();
    let file = workspace.write(
        "reverse.py",
        "# @turch\nlet result = 42\n# @endturch\n\nprint(result)\n",
    );
    let (code, stdout, stderr) = polyglot_python(&workspace, "run", &file, &python);
    assert_eq!(code, 0, "stderr: {stderr}");
    assert_eq!(stdout.trim(), "42");
}

#[test]
fn py_turch_function_called_from_host() {
    let Some(python) = python_bin() else {
        return;
    };
    let workspace = Workspace::new();
    let file = workspace.write(
        "functions.py",
        "# @turch\nfn double(x: Int) -> Int {\n    return x * 2\n}\n# @endturch\n\nprint(double(21))\n",
    );
    let (code, stdout, stderr) = polyglot_python(&workspace, "run", &file, &python);
    assert_eq!(code, 0, "stderr: {stderr}");
    assert_eq!(stdout.trim(), "42");
}

#[test]
fn py_multiple_blocks_share_state() {
    let Some(python) = python_bin() else {
        return;
    };
    let workspace = Workspace::new();
    let file = workspace.write(
        "blocks.py",
        "# @turch\nlet total = 1\n# @endturch\n# @turch\ntotal = total + 1\n# @endturch\n# @turch\nlet final = total * 10\n# @endturch\nprint(final)\n",
    );
    let (code, stdout, stderr) = polyglot_python(&workspace, "run", &file, &python);
    assert_eq!(code, 0, "stderr: {stderr}");
    assert_eq!(stdout.trim(), "20");
}

#[test]
fn py_turch_error_reports_host_line() {
    let Some(python) = python_bin() else {
        return;
    };
    let workspace = Workspace::new();
    let file = workspace.write(
        "terr.py",
        "a = 1\n# @turch\nlet ok = 1\nlet bad = missing_name\n# @endturch\n",
    );
    let (code, _, stderr) = polyglot_python(&workspace, "run", &file, &python);
    assert_eq!(code, 1);
    assert!(
        stderr.contains("terr.py:4"),
        "expected the host line in: {stderr}"
    );
}

#[test]
fn py_build_writes_the_module() {
    let workspace = Workspace::new();
    let file = workspace.write(
        "artifact.py",
        "# @turch\nlet x = 1\n# @endturch\nprint(x)\n",
    );
    let (code, stdout, stderr) = polyglot_cli(&workspace, "build", &file);
    assert_eq!(code, 0, "stderr: {stderr}");
    assert!(stdout.contains("Built"));
    let module = workspace.root.join("artifact.polyglot.py");
    assert!(module.exists());
    let generated = fs::read_to_string(module).unwrap();
    assert!(generated.contains("__turch_exec("));
    assert!(generated.contains("print(x)"));
}

#[test]
fn js_cyclic_host_value_is_a_clear_error() {
    if !node_available() {
        return;
    }
    let workspace = Workspace::new();
    let file = workspace.write(
        "cyclic.js",
        "const cyc = {};\ncyc.self = cyc;\n// @turch\nlet x = cyc\n// @endturch\nconsole.log(x);\n",
    );
    let (code, _, stderr) = polyglot_cli(&workspace, "run", &file);
    assert_eq!(code, 1);
    assert!(
        stderr.contains("circular reference"),
        "expected a clear message in: {stderr}"
    );
    assert!(
        stderr.contains("cyclic.js:4"),
        "expected the host line in: {stderr}"
    );
}

#[test]
fn js_call_error_maps_to_the_function_body_line() {
    if !node_available() {
        return;
    }
    let workspace = Workspace::new();
    let file = workspace.write(
        "multifn.js",
        "// @turch\nfn first() -> Int {\n    return 1\n}\n\nfn second() -> Int {\n    return \"x\" * 2\n}\n// @endturch\nconsole.log(second());\n",
    );
    let (code, _, stderr) = polyglot_cli(&workspace, "run", &file);
    assert_eq!(code, 1);
    assert!(
        stderr.contains("multifn.js:7"),
        "expected the body line of the second function in: {stderr}"
    );
}

#[test]
fn js_closure_export_is_rejected_explicitly() {
    if !node_available() {
        return;
    }
    let workspace = Workspace::new();
    let file = workspace.write(
        "closure.js",
        "// @turch\nfn makeAdder(base: Int) -> fn(Int) -> Int {\n    return fn(x: Int) -> Int { return base + x }\n}\n// @endturch\ntry {\n    makeAdder(1);\n} catch (error) {\n    console.log(String(error).includes(\"cannot cross the bridge\"));\n}\n",
    );
    let (code, stdout, stderr) = polyglot_cli(&workspace, "run", &file);
    assert_eq!(code, 0, "stderr: {stderr}");
    assert_eq!(stdout.trim(), "true");
}

#[test]
fn py_host_function_is_invoked_as_callback() {
    let Some(python) = python_bin() else {
        return;
    };
    let workspace = Workspace::new();
    let file = workspace.write(
        "pyfunc.py",
        "def helper(n):\n    return n * 2\n\ndef greet(name):\n    return \"Hi \" + name\n\n# @turch\nlet x = helper(2)\nlet y = helper(helper(5))\nlet z = greet(\"dünya ✓\")\n# @endturch\nprint(x, y, z)\n",
    );
    let (code, stdout, stderr) = polyglot_python(&workspace, "run", &file, &python);
    assert_eq!(code, 0, "stderr: {stderr}");
    assert_eq!(stdout.trim(), "4 20 Hi dünya ✓");
}

#[test]
fn py_closure_export_is_rejected_explicitly() {
    let Some(python) = python_bin() else {
        return;
    };
    let workspace = Workspace::new();
    let file = workspace.write(
        "pyclosure.py",
        "# @turch\nfn makeAdder(base: Int) -> fn(Int) -> Int {\n    return fn(x: Int) -> Int { return base + x }\n}\n# @endturch\nadder = makeAdder(10)\nprint(adder)\n",
    );
    let (code, _, stderr) = polyglot_python(&workspace, "run", &file, &python);
    assert_eq!(code, 1);
    assert!(
        stderr.contains("cannot cross the bridge"),
        "expected a clear message in: {stderr}"
    );
}

fn tsc_available() -> bool {
    let output = if cfg!(windows) {
        Command::new("cmd")
            .args(["/C", "tsc", "--version"])
            .output()
    } else {
        Command::new("tsc").arg("--version").output()
    };
    output
        .map(|output| output.status.success())
        .unwrap_or(false)
}

#[test]
fn ts_turch_variables_have_inferred_types() {
    if !node_available() || !tsc_available() {
        eprintln!("skipping: node or tsc is not installed");
        return;
    }
    let workspace = Workspace::new();
    let good = workspace.write(
        "good.ts",
        "// @turch\nlet count = 1\n// @endturch\n\nconst doubled: number = count * 2;\nconsole.log(doubled);\n",
    );
    let (code, stdout, stderr) = polyglot_cli(&workspace, "run", &good);
    assert_eq!(code, 0, "stderr: {stderr}");
    assert_eq!(stdout.trim(), "2");

    let bad = workspace.write(
        "bad.ts",
        "// @turch\nlet count = 1\n// @endturch\n\nconst text: string = count;\nconsole.log(text);\n",
    );
    let (code, _, stderr) = polyglot_cli(&workspace, "run", &bad);
    assert_eq!(code, 1, "a TS type error must fail the run");
    assert!(stderr.contains("TS2322"), "{stderr}");
    assert!(stderr.contains("bad.ts:5"), "{stderr}");
}

#[test]
fn js_bridge_start_failure_is_clear() {
    if !node_available() {
        return;
    }
    let workspace = Workspace::new();
    let file = workspace.write(
        "simple.js",
        "// @turch\nlet x = 1\n// @endturch\nconsole.log(x);\n",
    );
    let (code, _, stderr) = polyglot_cli(&workspace, "build", &file);
    assert_eq!(code, 0, "stderr: {stderr}");
    let module = workspace.root.join("simple.polyglot.mjs");
    let output = Command::new("node")
        .arg(&module)
        .env("TURCH_BIN", "C:\\nonexistent\\turch.exe")
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("cannot start the TURCH bridge"),
        "expected a clear message in: {stderr}"
    );
}

#[test]
fn py_bridge_start_failure_is_clear() {
    let Some(python) = python_bin() else {
        return;
    };
    let workspace = Workspace::new();
    let file = workspace.write("simple.py", "# @turch\nlet x = 1\n# @endturch\nprint(x)\n");
    let (code, _, stderr) = polyglot_cli(&workspace, "build", &file);
    assert_eq!(code, 0, "stderr: {stderr}");
    let module = workspace.root.join("simple.polyglot.py");
    let output = Command::new(&python)
        .arg(&module)
        .env(
            "TURCH_BIN",
            if cfg!(windows) {
                "C:\\nonexistent\\turch.exe"
            } else {
                "/nonexistent/turch"
            },
        )
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("cannot start the TURCH bridge"),
        "expected a clear message in: {stderr}"
    );
}

#[test]
fn bridge_serves_host_callbacks_reentrantly() {
    use std::io::{BufRead, BufReader, Write};
    use std::process::Stdio;

    let mut child = Command::new(exe())
        .arg("bridge")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("bridge should start");
    let mut stdin = child.stdin.take().unwrap();
    let mut reader = BufReader::new(child.stdout.take().unwrap());

    let request = "{\"id\":1,\"code\":\"let a = host_cb(21)\\nlet b = host_cb(a + 1)\\nprint(b)\",\"host\":{\"host_cb\":{\"__callback\":7,\"name\":\"host_cb\"}}}";
    writeln!(stdin, "{request}").unwrap();
    stdin.flush().unwrap();

    let mut calls = Vec::new();
    loop {
        let mut line = String::new();
        reader.read_line(&mut line).unwrap();
        let response = turch::polyglot::json::parse(line.trim()).unwrap();
        let is_callback = response.get("type")
            == Some(&turch::polyglot::json::Json::String("callback".to_owned()));
        if is_callback {
            let token = response.get("token").cloned().unwrap();
            let turch::polyglot::json::Json::Array(args) = response.get("args").unwrap() else {
                panic!("args should be an array");
            };
            let turch::polyglot::json::Json::Int(number) = args[0] else {
                panic!("argument should be an Int");
            };
            calls.push(number);
            let reply = turch::polyglot::json::Json::Object(vec![
                ("token".to_owned(), token),
                ("ok".to_owned(), turch::polyglot::json::Json::Bool(true)),
                (
                    "value".to_owned(),
                    turch::polyglot::json::Json::Int(number * 2),
                ),
            ]);
            writeln!(stdin, "{}", reply.render()).unwrap();
            stdin.flush().unwrap();
            continue;
        }
        assert_eq!(
            response.get("ok"),
            Some(&turch::polyglot::json::Json::Bool(true))
        );
        assert_eq!(
            response.get("output"),
            Some(&turch::polyglot::json::Json::String("86\n".to_owned()))
        );
        break;
    }

    writeln!(stdin, "{{\"id\":2,\"shutdown\":true}}").unwrap();
    stdin.flush().unwrap();
    drop(stdin);
    let status = child.wait().unwrap();
    assert!(status.success());
    assert_eq!(calls, vec![21, 43]);
}

#[test]
fn bridge_callback_failure_becomes_a_turch_error() {
    use std::io::{BufRead, BufReader, Write};
    use std::process::Stdio;

    let mut child = Command::new(exe())
        .arg("bridge")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("bridge should start");
    let mut stdin = child.stdin.take().unwrap();
    let mut reader = BufReader::new(child.stdout.take().unwrap());

    let request =
        "{\"id\":1,\"code\":\"let a = host_cb(1)\",\"host\":{\"host_cb\":{\"__callback\":3}}}";
    writeln!(stdin, "{request}").unwrap();
    stdin.flush().unwrap();

    loop {
        let mut line = String::new();
        reader.read_line(&mut line).unwrap();
        let response = turch::polyglot::json::parse(line.trim()).unwrap();
        if response.get("type") == Some(&turch::polyglot::json::Json::String("callback".to_owned()))
        {
            let token = response.get("token").cloned().unwrap();
            let reply = turch::polyglot::json::Json::Object(vec![
                ("token".to_owned(), token),
                ("ok".to_owned(), turch::polyglot::json::Json::Bool(false)),
                (
                    "error".to_owned(),
                    turch::polyglot::json::Json::String("host exploded".to_owned()),
                ),
            ]);
            writeln!(stdin, "{}", reply.render()).unwrap();
            stdin.flush().unwrap();
            continue;
        }
        assert_eq!(
            response.get("ok"),
            Some(&turch::polyglot::json::Json::Bool(false))
        );
        let turch::polyglot::json::Json::Array(errors) = response.get("errors").unwrap() else {
            panic!("errors should be an array");
        };
        assert_eq!(
            errors[0].get("code"),
            Some(&turch::polyglot::json::Json::String("E0336".to_owned()))
        );
        let turch::polyglot::json::Json::String(message) = errors[0].get("message").unwrap() else {
            panic!("message should be a string");
        };
        assert!(message.contains("host exploded"));
        break;
    }

    drop(stdin);
    let _ = child.wait();
}

#[test]
fn bridge_hello_reports_protocol_and_capabilities() {
    let responses = bridge("{\"id\":1,\"hello\":true}\n");
    assert_eq!(
        responses[0].get("protocol"),
        Some(&turch::polyglot::json::Json::Int(1))
    );
    let turch::polyglot::json::Json::Array(capabilities) =
        responses[0].get("capabilities").unwrap()
    else {
        panic!("capabilities should be an array");
    };
    assert!(capabilities.contains(&turch::polyglot::json::Json::String("callbacks".to_owned())));
}

fn spawn_bridge() -> (
    std::process::Child,
    std::process::ChildStdin,
    std::io::BufReader<std::process::ChildStdout>,
) {
    use std::process::Stdio;
    let mut child = Command::new(exe())
        .arg("bridge")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("bridge should start");
    let stdin = child.stdin.take().unwrap();
    let stdout = std::io::BufReader::new(child.stdout.take().unwrap());
    (child, stdin, stdout)
}

fn read_json(reader: &mut impl std::io::BufRead) -> turch::polyglot::json::Json {
    let mut line = String::new();
    reader.read_line(&mut line).unwrap();
    turch::polyglot::json::parse(line.trim()).unwrap()
}

#[test]
fn bridge_malformed_callback_reply_is_e0336_and_session_survives() {
    use std::io::Write;

    let (mut child, mut stdin, mut reader) = spawn_bridge();
    let request =
        "{\"id\":1,\"code\":\"let a = host_cb(1)\",\"host\":{\"host_cb\":{\"__callback\":3}}}";
    writeln!(stdin, "{request}").unwrap();
    stdin.flush().unwrap();
    let callback = read_json(&mut reader);
    assert_eq!(
        callback.get("type"),
        Some(&turch::polyglot::json::Json::String("callback".to_owned()))
    );
    writeln!(stdin, "this is not json").unwrap();
    stdin.flush().unwrap();
    let response = read_json(&mut reader);
    assert_eq!(
        response.get("ok"),
        Some(&turch::polyglot::json::Json::Bool(false))
    );
    let turch::polyglot::json::Json::Array(errors) = response.get("errors").unwrap() else {
        panic!("errors should be an array");
    };
    assert_eq!(
        errors[0].get("code"),
        Some(&turch::polyglot::json::Json::String("E0336".to_owned()))
    );

    // The session survives the malformed reply.
    writeln!(stdin, "{{\"id\":2,\"code\":\"let y = 1\"}}").unwrap();
    stdin.flush().unwrap();
    let response = read_json(&mut reader);
    assert_eq!(
        response.get("ok"),
        Some(&turch::polyglot::json::Json::Bool(true))
    );
    drop(stdin);
    let _ = child.wait();
}

#[test]
fn bridge_callback_token_mismatch_is_e0336() {
    use std::io::Write;

    let (mut child, mut stdin, mut reader) = spawn_bridge();
    let request =
        "{\"id\":1,\"code\":\"let a = host_cb(1)\",\"host\":{\"host_cb\":{\"__callback\":3}}}";
    writeln!(stdin, "{request}").unwrap();
    stdin.flush().unwrap();
    let _callback = read_json(&mut reader);
    writeln!(stdin, "{{\"token\":999,\"ok\":true,\"value\":1}}").unwrap();
    stdin.flush().unwrap();
    let response = read_json(&mut reader);
    assert_eq!(
        response.get("ok"),
        Some(&turch::polyglot::json::Json::Bool(false))
    );
    let turch::polyglot::json::Json::Array(errors) = response.get("errors").unwrap() else {
        panic!("errors should be an array");
    };
    assert_eq!(
        errors[0].get("code"),
        Some(&turch::polyglot::json::Json::String("E0336".to_owned()))
    );
    drop(stdin);
    let _ = child.wait();
}

#[test]
fn bridge_echoes_request_ids_on_every_path() {
    let responses = bridge(
        "{\"id\":5,\"code\":\"let x = 1\"}\n{\"id\":\"abc\",\"code\":\"print(1)\"}\n{\"id\":7,\"code\":\"let y = 1\",\"host\":{\"bad\":null}}\nthis is not json\n{\"id\":9,\"call\":\"missing\"}\n{\"id\":10,\"shutdown\":true}\n",
    );
    assert_eq!(responses.len(), 6);
    let id = |index: usize| responses[index].get("id").cloned();
    assert_eq!(id(0), Some(turch::polyglot::json::Json::Int(5)));
    assert_eq!(
        id(1),
        Some(turch::polyglot::json::Json::String("abc".to_owned()))
    );
    assert_eq!(id(2), Some(turch::polyglot::json::Json::Int(7)));
    // Malformed JSON has no id to echo.
    assert_eq!(id(3), Some(turch::polyglot::json::Json::Null));
    assert_eq!(id(4), Some(turch::polyglot::json::Json::Int(9)));
    assert_eq!(id(5), Some(turch::polyglot::json::Json::Int(10)));
    // The error paths really failed.
    for index in [2, 3, 4] {
        assert_eq!(
            responses[index].get("ok"),
            Some(&turch::polyglot::json::Json::Bool(false)),
            "response {index}"
        );
    }
}

#[test]
fn bridge_shutdown_request_exits_cleanly() {
    let responses = bridge(
        "{\"id\":1,\"code\":\"let x = 1\"}\n{\"id\":2,\"shutdown\":true}\n{\"id\":3,\"code\":\"let y = 2\"}\n",
    );
    // The shutdown response ends the process; the third request is never read.
    assert_eq!(responses.len(), 2);
    assert_eq!(
        responses[1].get("shutdown"),
        Some(&turch::polyglot::json::Json::Bool(true))
    );
}

#[test]
fn persistent_bridge_recovers_after_a_failed_segment() {
    if !node_available() {
        return;
    }
    let workspace = Workspace::new();
    let file = workspace.write(
        "recover.js",
        "// @turch\nlet keep = 1\n// @endturch\ntry {\n// @turch\nlet bad = missing_name\n// @endturch\n} catch (error) {\n    console.log(\"caught\");\n}\n// @turch\nlet after = keep + 1\n// @endturch\nconsole.log(after);\n",
    );
    let (code, stdout, stderr) = polyglot_cli(&workspace, "run", &file);
    assert_eq!(code, 0, "stderr: {stderr}");
    assert_eq!(stdout.replace("\r\n", "\n").trim(), "caught\n2");
}

#[test]
fn independent_programs_do_not_share_turch_state() {
    if !node_available() {
        return;
    }
    let workspace = Workspace::new();
    let first = workspace.write(
        "first.js",
        "// @turch\nlet secret = 7\n// @endturch\nconsole.log(secret);\n",
    );
    let second = workspace.write(
        "second.js",
        "// @turch\nlet other = secret + 1\n// @endturch\nconsole.log(other);\n",
    );
    let (code, stdout, _) = polyglot_cli(&workspace, "run", &first);
    assert_eq!(code, 0);
    assert_eq!(stdout.trim(), "7");
    let (code, _, stderr) = polyglot_cli(&workspace, "run", &second);
    assert_eq!(
        code, 1,
        "second program must not inherit the first one's session"
    );
    assert!(stderr.contains("secret"), "stderr: {stderr}");
}

#[test]
fn oneshot_bridge_fallback_still_works() {
    if !node_available() {
        return;
    }
    let workspace = Workspace::new();
    let file = workspace.write(
        "fallback.js",
        "const hostValue = 1;\n// @turch\nlet result = hostValue + 41;\n// @endturch\nconsole.log(result);\n",
    );
    let path = file.to_string_lossy().to_string();
    let (code, stdout, stderr) = cli(
        &workspace.root,
        &["polyglot", "run", &path, "--bridge", "oneshot"],
    );
    assert_eq!(code, 0, "stderr: {stderr}");
    assert_eq!(stdout.trim(), "42");
}

#[test]
fn js_host_callback_is_invoked() {
    if !node_available() {
        return;
    }
    let workspace = Workspace::new();
    let file = workspace.write(
        "jscb.js",
        "function double(n) { return n * 2 }\nfunction greet(name) { return \"Hello \" + name }\nconst factor = 3;\n\n// @turch\nlet a = double(21)\nlet b = double(double(5))\nlet c = greet(\"dünya ✓\")\nlet d = factor\n// @endturch\n\nconsole.log(a, b, c, d);\n",
    );
    let (code, stdout, stderr) = polyglot_cli(&workspace, "run", &file);
    assert_eq!(code, 0, "stderr: {stderr}");
    assert_eq!(stdout.trim(), "42 20 Hello dünya ✓ 3");
}

#[test]
fn js_callback_closure_captures_host_state() {
    if !node_available() {
        return;
    }
    let workspace = Workspace::new();
    let file = workspace.write(
        "jsclosure.js",
        "let base = 10;\nconst add = (n) => base + n;\n// @turch\nlet result = add(5)\n// @endturch\nbase = 100;\nconsole.log(result);\n",
    );
    let (code, stdout, stderr) = polyglot_cli(&workspace, "run", &file);
    assert_eq!(code, 0, "stderr: {stderr}");
    assert_eq!(stdout.trim(), "15");
}

#[test]
fn js_callback_exception_propagates() {
    if !node_available() {
        return;
    }
    let workspace = Workspace::new();
    let file = workspace.write(
        "jserr.js",
        "function boom() { throw new Error(\"kaboom\") }\ntry {\n// @turch\nlet x = boom()\n// @endturch\n} catch (error) {\n    console.log(\"caught:\", error.message.includes(\"kaboom\"));\n}\n",
    );
    let (code, stdout, stderr) = polyglot_cli(&workspace, "run", &file);
    assert_eq!(code, 0, "stderr: {stderr}");
    assert_eq!(stdout.trim(), "caught: true");
}

#[test]
fn js_async_callback_is_rejected() {
    if !node_available() {
        return;
    }
    let workspace = Workspace::new();
    let file = workspace.write(
        "jsasync.js",
        "async function later() { return 1 }\n// @turch\nlet x = later()\n// @endturch\nconsole.log(x);\n",
    );
    let (code, _, stderr) = polyglot_cli(&workspace, "run", &file);
    assert_eq!(code, 1);
    assert!(
        stderr.contains("Async host callback"),
        "expected a clear message in: {stderr}"
    );
}

#[test]
fn js_reentrant_callback_is_rejected() {
    if !node_available() {
        return;
    }
    let workspace = Workspace::new();
    let file = workspace.write(
        "jsreentrant.js",
        "function nested() { return double(5) }\n// @turch\nfn double(x: Int) -> Int {\n    return x * 2\n}\n// @endturch\ntry {\n// @turch\nlet z = nested()\n// @endturch\n} catch (error) {\n    console.log(error.message.includes(\"reentrant\"));\n}\n",
    );
    let (code, stdout, stderr) = polyglot_cli(&workspace, "run", &file);
    assert_eq!(code, 0, "stderr: {stderr}");
    assert_eq!(stdout.trim(), "true");
}

#[test]
fn py_callback_exception_propagates() {
    let Some(python) = python_bin() else {
        return;
    };
    let workspace = Workspace::new();
    let file = workspace.write(
        "pyerr.py",
        "def boom():\n    raise ValueError(\"kaboom\")\n\n# @turch\nlet x = boom()\n# @endturch\nprint(x)\n",
    );
    let (code, _, stderr) = polyglot_python(&workspace, "run", &file, &python);
    assert_eq!(code, 1);
    assert!(
        stderr.contains("kaboom"),
        "expected the host exception in: {stderr}"
    );
}

#[test]
fn js_callback_handles_large_payloads() {
    if !node_available() {
        return;
    }
    let workspace = Workspace::new();
    let file = workspace.write(
        "largecb.js",
        "const big = \"x\".repeat(20000);\nfunction size(text) { return text.length }\nfunction make() { const out = []; for (let i = 0; i < 1000; i++) out.push(i); return out }\n// @turch\nlet n = size(big)\nlet values = make()\nlet total = 0\nfor v in values {\n    total = total + v\n}\n// @endturch\nconsole.log(n, total);\n",
    );
    let (code, stdout, stderr) = polyglot_cli(&workspace, "run", &file);
    assert_eq!(code, 0, "stderr: {stderr}");
    assert_eq!(stdout.trim(), "20000 499500");
}

#[test]
fn py_callback_handles_a_large_string() {
    let Some(python) = python_bin() else {
        return;
    };
    let workspace = Workspace::new();
    let file = workspace.write(
        "largecb.py",
        "big = \"x\" * 20000\n\ndef size(text):\n    return len(text)\n\n# @turch\nlet n = size(big)\n# @endturch\nprint(n)\n",
    );
    let (code, stdout, stderr) = polyglot_python(&workspace, "run", &file, &python);
    assert_eq!(code, 0, "stderr: {stderr}");
    assert_eq!(stdout.trim(), "20000");
}

#[test]
fn py_turch_errors_are_catchable_exceptions() {
    let Some(python) = python_bin() else {
        return;
    };
    let workspace = Workspace::new();
    let file = workspace.write(
        "errors.py",
        "try:\n    # @turch\n    let x = missing_name\n    # @endturch\nexcept RuntimeError as error:\n    print(isinstance(error, RuntimeError))\n    print(\"missing_name\" in str(error))\n",
    );
    let (code, stdout, stderr) = polyglot_python(&workspace, "run", &file, &python);
    assert_eq!(code, 0, "stderr: {stderr}");
    assert_eq!(stdout.replace("\r\n", "\n").trim(), "True\nTrue");
}

#[test]
fn py_async_callback_is_rejected() {
    let Some(python) = python_bin() else {
        return;
    };
    let workspace = Workspace::new();
    let file = workspace.write(
        "pyasync.py",
        "async def later():\n    return 1\n\n# @turch\nlet x = later()\n# @endturch\nprint(x)\n",
    );
    let (code, _, stderr) = polyglot_python(&workspace, "run", &file, &python);
    assert_eq!(code, 1);
    assert!(
        stderr.contains("Async host callback"),
        "expected a clear message in: {stderr}"
    );
}

#[test]
fn js_shared_references_preserve_identity_and_mutation() {
    if !node_available() {
        return;
    }
    let workspace = Workspace::new();
    let file = workspace.write(
        "refs.js",
        "const user = { name: \"Enes\", age: 17, address: { city: \"Istanbul\" }, tags: [\"a\", \"b\"] };\nconst userRef = turchRef(user);\n\n// @turch\nlet name = userRef.name\nuserRef.age = 18\nlet city = userRef.address.city\nuserRef.address.city = \"Ankara\"\nuserRef.tags[0] = \"z\"\nlet first = userRef.tags[0]\nlet same = userRef.address == userRef.address\nlet exported = userRef\n// @endturch\n\nconsole.log(\"host sees:\", user.age, user.address.city, user.tags[0]);\nconsole.log(\"turch saw:\", name, city, first, \"identity:\", same);\nconsole.log(\"export identity:\", exported === user);\n",
    );
    let (code, stdout, stderr) = polyglot_cli(&workspace, "run", &file);
    assert_eq!(code, 0, "stderr: {stderr}");
    assert_eq!(
        stdout.replace("\r\n", "\n").trim(),
        "host sees: 18 Ankara z\nturch saw: Enes Istanbul z identity: true\nexport identity: true"
    );
}

#[test]
fn js_unknown_reference_is_reported() {
    if !node_available() {
        return;
    }
    let workspace = Workspace::new();
    let file = workspace.write(
        "badref.js",
        "const bogus = { __ref: 999, label: \"ghost\" };\ntry {\n// @turch\nlet x = bogus.name\n// @endturch\n} catch (error) {\n    console.log(error.message.includes(\"unknown reference\"));\n}\n",
    );
    let (code, stdout, stderr) = polyglot_cli(&workspace, "run", &file);
    assert_eq!(code, 0, "stderr: {stderr}");
    assert_eq!(stdout.trim(), "true");
}

#[test]
fn py_shared_references_preserve_identity_and_mutation() {
    let Some(python) = python_bin() else {
        return;
    };
    let workspace = Workspace::new();
    let file = workspace.write(
        "refs.py",
        "user = {\"name\": \"Enes\", \"age\": 17, \"address\": {\"city\": \"Istanbul\"}, \"tags\": [\"a\", \"b\"]}\nuser_ref = turch_ref(user)\n\n# @turch\nlet name = user_ref.name\nuser_ref.age = 18\nlet city = user_ref.address.city\nuser_ref.address.city = \"Ankara\"\nuser_ref.tags[0] = \"z\"\nlet first = user_ref.tags[0]\nlet same = user_ref.address == user_ref.address\nlet exported = user_ref\n# @endturch\n\nprint(\"host sees:\", user[\"age\"], user[\"address\"][\"city\"], user[\"tags\"][0])\nprint(\"turch saw:\", name, city, first, \"identity:\", same)\nprint(\"export identity:\", exported is user)\n",
    );
    let (code, stdout, stderr) = polyglot_python(&workspace, "run", &file, &python);
    assert_eq!(code, 0, "stderr: {stderr}");
    assert_eq!(
        stdout.replace("\r\n", "\n").trim(),
        "host sees: 18 Ankara z\nturch saw: Enes Istanbul z identity: True\nexport identity: True"
    );
}

#[test]
fn js_reference_sees_host_mutation_and_cycles() {
    if !node_available() {
        return;
    }
    let workspace = Workspace::new();
    let file = workspace.write(
        "refsync.js",
        "const user = { age: 1 };\nconst userRef = turchRef(user);\n// @turch\nlet before = userRef.age\n// @endturch\nuser.age = 2;\n// @turch\nlet after = userRef.age\n// @endturch\nconsole.log(before, after);\n\nconst a = { name: \"a\" };\na.parent = a;\nconst aRef = turchRef(a);\n// @turch\nlet parentName = aRef.parent.name\nlet same = aRef.parent == aRef\n// @endturch\nconsole.log(parentName, same);\n",
    );
    let (code, stdout, stderr) = polyglot_cli(&workspace, "run", &file);
    assert_eq!(code, 0, "stderr: {stderr}");
    assert_eq!(stdout.replace("\r\n", "\n").trim(), "1 2\na true");
}

#[test]
fn py_reference_sees_host_mutation() {
    let Some(python) = python_bin() else {
        return;
    };
    let workspace = Workspace::new();
    let file = workspace.write(
        "refsync.py",
        "user = {\"age\": 1}\nuser_ref = turch_ref(user)\n# @turch\nlet before = user_ref.age\n# @endturch\nuser[\"age\"] = 2\n# @turch\nlet after = user_ref.age\n# @endturch\nprint(before, after)\n",
    );
    let (code, stdout, stderr) = polyglot_python(&workspace, "run", &file, &python);
    assert_eq!(code, 0, "stderr: {stderr}");
    assert_eq!(stdout.trim(), "1 2");
}

#[test]
fn py_unknown_reference_is_reported() {
    let Some(python) = python_bin() else {
        return;
    };
    let workspace = Workspace::new();
    let file = workspace.write(
        "badref.py",
        "bogus = {\"__ref\": 999, \"label\": \"ghost\"}\n# @turch\nlet x = bogus.name\n# @endturch\nprint(x)\n",
    );
    let (code, _, stderr) = polyglot_python(&workspace, "run", &file, &python);
    assert_eq!(code, 1);
    assert!(
        stderr.contains("unknown reference"),
        "expected an explicit error in: {stderr}"
    );
}

#[test]
fn cyclic_turch_values_are_reported_not_overflowed() {
    // `Option[Node]` gives a base case, so a real cycle can be built. Exporting
    // it must hit the depth limit with an explicit reason, never the stack.
    let responses = bridge(
        "{\"id\":1,\"code\":\"struct Node {\\n    next: Option[Node],\\n}\\nlet a = Node { next: None }\\na.next = Some(a)\\nlet keep = a\"}\n",
    );
    let turch::polyglot::json::Json::Array(items) = responses[0].get("unconvertible").unwrap()
    else {
        panic!("unconvertible should be an array");
    };
    assert!(!items.is_empty());
    let reason = items[0].get("reason").unwrap();
    assert_eq!(
        reason,
        &turch::polyglot::json::Json::String(
            "value is nested too deeply (a reference cycle?)".to_owned()
        )
    );
}

#[test]
fn repeated_bridge_requests_do_not_accumulate_state() {
    // 30 increments in one session: the binding set must stay stable (one
    // variable), not grow per request.
    let mut input = String::from("{\"id\":1,\"code\":\"let counter = 0\"}\n");
    for id in 2..=31 {
        input.push_str(&format!(
            "{{\"id\":{id},\"code\":\"counter = counter + 1\"}}\n"
        ));
    }
    let responses = bridge(&input);
    assert_eq!(responses.len(), 31);
    let last = &responses[30];
    let turch::polyglot::json::Json::Object(bindings) = last.get("bindings").unwrap() else {
        panic!("bindings should be an object");
    };
    assert_eq!(
        bindings.len(),
        1,
        "bindings should not accumulate: {bindings:?}"
    );
    assert_eq!(bindings[0].0, "counter");
    assert_eq!(bindings[0].1, turch::polyglot::json::Json::Int(30));
    let turch::polyglot::json::Json::Array(unconvertible) = last.get("unconvertible").unwrap()
    else {
        panic!("unconvertible should be an array");
    };
    assert!(unconvertible.is_empty());
}

#[test]
fn js_reference_stress_is_bounded_and_deduplicates_identity() {
    if !node_available() {
        return;
    }
    let workspace = Workspace::new();
    let file = workspace.write(
        "stress.js",
        "const items = [];\nfor (let i = 0; i < 200; i++) items.push({ value: i });\nconst refs = items.map((item) => turchRef(item));\nconst again = turchRef(items[7]);\n// @turch\nlet total = 0\nfor i in 0..200 {\n    total = total + hostItems[i].value\n    hostItems[i].value = hostItems[i].value + 1\n}\nlet dedupe = hostItems[7] == hostSeventh\n// @endturch\nconsole.log(total, dedupe, items[0].value, items[199].value);\n",
    );
    // The generated host object is named after the JS variable, so the
    // program above would need `hostItems`; write the real one instead.
    let _ = file;
    let file = workspace.write(
        "stress.js",
        "const items = [];\nfor (let i = 0; i < 200; i++) items.push({ value: i });\nconst refs = items.map((item) => turchRef(item));\nconst seventhAgain = turchRef(items[7]);\n// @turch\nlet total = 0\nfor i in 0..200 {\n    total = total + refs[i].value\n    refs[i].value = refs[i].value + 1\n}\nlet dedupe = refs[7] == seventhAgain\n// @endturch\nconsole.log(total, dedupe, items[0].value, items[199].value);\n",
    );
    let (code, stdout, stderr) = polyglot_cli(&workspace, "run", &file);
    assert_eq!(code, 0, "stderr: {stderr}");
    // 0 + 1 + ... + 199 = 19900; identity holds; every value incremented.
    assert_eq!(stdout.trim(), "19900 true 1 200");
}

#[test]
fn js_reference_interacts_with_callbacks() {
    if !node_available() {
        return;
    }
    let workspace = Workspace::new();
    let file = workspace.write(
        "refcallback.js",
        "const state = { count: 0 };\nconst stateRef = turchRef(state);\nfunction bump(by) { state.count = state.count + by; return state.count }\n// @turch\nlet first = bump(2)\nlet seen = stateRef.count\nstateRef.count = 10\nlet second = bump(1)\n// @endturch\nconsole.log(first, seen, second, state.count);\n",
    );
    let (code, stdout, stderr) = polyglot_cli(&workspace, "run", &file);
    assert_eq!(code, 0, "stderr: {stderr}");
    assert_eq!(stdout.trim(), "2 2 11 11");
}

#[test]
fn js_reference_mutation_exception_is_reported() {
    if !node_available() {
        return;
    }
    let workspace = Workspace::new();
    let file = workspace.write(
        "frozen.js",
        "const frozen = Object.freeze({ value: 1 });\nconst frozenRef = turchRef(frozen);\ntry {\n// @turch\nfrozenRef.value = 2\n// @endturch\n} catch (error) {\n    console.log(String(error.message).includes(\"Host reference operation failed\"));\n}\n",
    );
    let (code, stdout, stderr) = polyglot_cli(&workspace, "run", &file);
    assert_eq!(code, 0, "stderr: {stderr}");
    assert_eq!(stdout.trim(), "true");
}

#[test]
fn js_reference_ids_do_not_cross_programs() {
    if !node_available() {
        return;
    }
    let workspace = Workspace::new();
    let first = workspace.write(
        "first.js",
        "const object = { value: 1 };\nconst objectRef = turchRef(object);\n// @turch\nlet seen = objectRef.value\n// @endturch\nconsole.log(seen);\n",
    );
    let (code, stdout, _) = polyglot_cli(&workspace, "run", &first);
    assert_eq!(code, 0);
    assert_eq!(stdout.trim(), "1");

    // A second program starts with an empty registry: a fabricated handle
    // cannot reach the first program's object.
    let second = workspace.write(
        "second.js",
        "const forged = { __ref: 1, label: \"forged\" };\ntry {\n// @turch\nlet x = forged.value\n// @endturch\n} catch (error) {\n    console.log(String(error.message).includes(\"unknown reference\"));\n}\n",
    );
    let (code, stdout, stderr) = polyglot_cli(&workspace, "run", &second);
    assert_eq!(code, 0, "stderr: {stderr}");
    assert_eq!(stdout.trim(), "true");
}

#[test]
fn py_reference_nested_identity_and_exception() {
    let Some(python) = python_bin() else {
        return;
    };
    let workspace = Workspace::new();
    let file = workspace.write(
        "stress.py",
        "data = {\"rows\": [{\"n\": 1}, {\"n\": 2}], \"tags\": [\"a\"]}\ndata_ref = turch_ref(data)\n# @turch\nlet first = data_ref.rows[0]\nlet same = data_ref.rows[0] == data_ref.rows[0]\ndata_ref.rows[1].n = 20\ndata_ref.tags[0] = \"z\"\n# @endturch\nprint(first[\"n\"], same, data[\"rows\"][1][\"n\"], data[\"tags\"][0])\ntry:\n    # @turch\n    let missing = data_ref.rows[9]\n    # @endturch\nexcept Exception as error:\n    print(\"IndexError\" in str(error))\n",
    );
    let (code, stdout, stderr) = polyglot_python(&workspace, "run", &file, &python);
    assert_eq!(code, 0, "stderr: {stderr}");
    assert_eq!(stdout.replace("\r\n", "\n").trim(), "1 True 20 z\nTrue");
}

#[test]
fn js_multiple_callbacks_and_repeated_calls() {
    if !node_available() {
        return;
    }
    let workspace = Workspace::new();
    let file = workspace.write(
        "multicb.js",
        "let calls = 0;\nfunction add(a, b) { calls += 1; return a + b }\nfunction scale(n) { calls += 1; return n * 10 }\n// @turch\nlet first = add(1, 2)\nlet second = scale(first)\nlet third = add(second, scale(0))\n// @endturch\nconsole.log(first, second, third, calls);\n",
    );
    let (code, stdout, stderr) = polyglot_cli(&workspace, "run", &file);
    assert_eq!(code, 0, "stderr: {stderr}");
    assert_eq!(stdout.trim(), "3 30 30 4");
}

#[test]
fn js_callback_handles_large_and_structured_arguments() {
    if !node_available() {
        return;
    }
    let workspace = Workspace::new();
    let file = workspace.write(
        "largecb.js",
        "const numbers = [];\nfor (let i = 0; i < 10000; i++) numbers.push(i);\nfunction sum(values) { let total = 0; for (const value of values) total += value; return total }\nfunction describe(user) { return user.name + \"/\" + user.age }\n// @turch\nlet total = sum(numbers)\nlet text = describe(userInfo)\n// @endturch\nconsole.log(total, text);\n",
    );
    // `userInfo` must exist: declare it in the host part.
    let file2 = workspace.write(
        "largecb2.js",
        "const numbers = [];\nfor (let i = 0; i < 10000; i++) numbers.push(i);\nconst userInfo = { name: \"Enes\", age: 17 };\nfunction sum(values) { let total = 0; for (const value of values) total += value; return total }\nfunction describe(user) { return user.name + \"/\" + user.age }\n// @turch\nlet total = sum(numbers)\nlet text = describe(userInfo)\n// @endturch\nconsole.log(total, text);\n",
    );
    let _ = file;
    let (code, stdout, stderr) = polyglot_cli(&workspace, "run", &file2);
    assert_eq!(code, 0, "stderr: {stderr}");
    assert_eq!(stdout.trim(), "49995000 Enes/17");
}

#[test]
fn js_callback_unsupported_return_is_rejected() {
    if !node_available() {
        return;
    }
    let workspace = Workspace::new();
    let file = workspace.write(
        "badret.js",
        "function returnsFunction() { return () => 1 }\nfunction returnsNothing() { }\ntry {\n// @turch\nlet a = returnsFunction()\n// @endturch\n} catch (error) {\n    console.log(String(error.message).includes(\"returned a function\"));\n}\ntry {\n// @turch\nlet b = returnsNothing()\n// @endturch\n} catch (error) {\n    console.log(String(error.message).includes(\"returned no value\"));\n}\n",
    );
    let (code, stdout, stderr) = polyglot_cli(&workspace, "run", &file);
    assert_eq!(code, 0, "stderr: {stderr}");
    assert_eq!(stdout.replace("\r\n", "\n").trim(), "true\ntrue");
}

#[test]
fn js_unknown_callback_id_is_reported() {
    if !node_available() {
        return;
    }
    let workspace = Workspace::new();
    let file = workspace.write(
        "ghostcb.js",
        "const ghost = { __callback: 99, name: \"ghost\" };\ntry {\n// @turch\nlet x = ghost(1)\n// @endturch\n} catch (error) {\n    console.log(String(error.message).includes(\"unknown callback\"));\n}\n",
    );
    let (code, stdout, stderr) = polyglot_cli(&workspace, "run", &file);
    assert_eq!(code, 0, "stderr: {stderr}");
    assert_eq!(stdout.trim(), "true");
}

#[test]
fn py_multiple_callbacks_and_repeated_calls() {
    let Some(python) = python_bin() else {
        return;
    };
    let workspace = Workspace::new();
    let file = workspace.write(
        "multicb.py",
        "calls = 0\n\ndef add(a, b):\n    global calls\n    calls += 1\n    return a + b\n\ndef scale(n):\n    global calls\n    calls += 1\n    return n * 10\n\n# @turch\nlet first = add(1, 2)\nlet second = scale(first)\nlet third = add(second, scale(0))\n# @endturch\nprint(first, second, third, calls)\n",
    );
    let (code, stdout, stderr) = polyglot_python(&workspace, "run", &file, &python);
    assert_eq!(code, 0, "stderr: {stderr}");
    assert_eq!(stdout.trim(), "3 30 30 4");
}

#[test]
fn py_callback_unicode_and_structures() {
    let Some(python) = python_bin() else {
        return;
    };
    let workspace = Workspace::new();
    let file = workspace.write(
        "unicodecb.py",
        "def greet(name):\n    return \"Merhaba \" + name\n\ndef total(values):\n    return sum(values)\n\n# @turch\nlet text = greet(\"dünya ✓\")\nlet numbers = [1, 2, 3, 4]\nlet sum = total(numbers)\n# @endturch\nprint(text)\nprint(sum)\n",
    );
    let (code, stdout, stderr) = polyglot_python(&workspace, "run", &file, &python);
    assert_eq!(code, 0, "stderr: {stderr}");
    assert_eq!(stdout.replace("\r\n", "\n").trim(), "Merhaba dünya ✓\n10");
}

#[test]
fn js_released_reference_becomes_a_stale_handle() {
    if !node_available() {
        return;
    }
    let workspace = Workspace::new();
    let file = workspace.write(
        "release.js",
        "const object = { value: 1 };\nconst objectRef = turchRef(object);\n// @turch\nlet before = objectRef.value\n// @endturch\nconsole.log(before);\nconsole.log(turchRelease(object));\nconsole.log(turchRelease(object));\ntry {\n// @turch\nlet after = objectRef.value\n// @endturch\n} catch (error) {\n    console.log(String(error.message).includes(\"unknown reference\"));\n}\n",
    );
    let (code, stdout, stderr) = polyglot_cli(&workspace, "run", &file);
    assert_eq!(code, 0, "stderr: {stderr}");
    assert_eq!(stdout.replace("\r\n", "\n").trim(), "1\ntrue\nfalse\ntrue");
}

#[test]
fn js_released_callback_becomes_a_stale_handle() {
    if !node_available() {
        return;
    }
    let workspace = Workspace::new();
    let file = workspace.write(
        "cbrelease.js",
        "function once(n) { return n + 1 }\n// @turch\nlet saved = once\nlet first = saved(1)\n// @endturch\nconsole.log(first);\nconsole.log(turchRelease(once));\nconsole.log(turchRelease(once));\ntry {\n// @turch\nlet second = saved(1)\n// @endturch\n} catch (error) {\n    console.log(String(error.message).includes(\"unknown callback\"));\n}\n",
    );
    let (code, stdout, stderr) = polyglot_cli(&workspace, "run", &file);
    assert_eq!(code, 0, "stderr: {stderr}");
    assert_eq!(stdout.replace("\r\n", "\n").trim(), "2\ntrue\nfalse\ntrue");
}

#[test]
fn py_released_reference_becomes_a_stale_handle() {
    let Some(python) = python_bin() else {
        return;
    };
    let workspace = Workspace::new();
    let file = workspace.write(
        "release.py",
        "object_value = {\"value\": 1}\nobject_ref = turch_ref(object_value)\n# @turch\nlet before = object_ref.value\n# @endturch\nprint(before)\nprint(turch_release(object_value))\nprint(turch_release(object_value))\ntry:\n    # @turch\n    let after = object_ref.value\n    # @endturch\nexcept Exception as error:\n    print(\"unknown reference\" in str(error))\n",
    );
    let (code, stdout, stderr) = polyglot_python(&workspace, "run", &file, &python);
    assert_eq!(code, 0, "stderr: {stderr}");
    assert_eq!(stdout.replace("\r\n", "\n").trim(), "1\nTrue\nFalse\nTrue");
}

#[test]
fn successful_runs_clean_their_artifacts() {
    if !node_available() {
        return;
    }
    let workspace = Workspace::new();
    let file = workspace.write(
        "cleanup.js",
        "// @turch\nlet x = 1\n// @endturch\nconsole.log(x);\n",
    );
    let path = file.to_string_lossy().to_string();
    let (code, _, stderr) = cli(&workspace.root, &["polyglot", "run", &path]);
    assert_eq!(code, 0, "stderr: {stderr}");
    assert!(!workspace.root.join("cleanup.polyglot.mjs").exists());

    let (code, _, stderr) = cli(&workspace.root, &["polyglot", "run", &path, "--keep"]);
    assert_eq!(code, 0, "stderr: {stderr}");
    assert!(workspace.root.join("cleanup.polyglot.mjs").exists());

    let (code, _, stderr) = cli(&workspace.root, &["polyglot", "build", &path]);
    assert_eq!(code, 0, "stderr: {stderr}");
    assert!(workspace.root.join("cleanup.polyglot.mjs").exists());
}

#[test]
fn failed_runs_keep_their_artifacts() {
    if !node_available() {
        return;
    }
    let workspace = Workspace::new();
    let file = workspace.write(
        "broken.js",
        "// @turch\nlet x = missing_name\n// @endturch\nconsole.log(x);\n",
    );
    let path = file.to_string_lossy().to_string();
    let (code, _, _) = cli(&workspace.root, &["polyglot", "run", &path]);
    assert_eq!(code, 1);
    assert!(workspace.root.join("broken.polyglot.mjs").exists());
}

#[test]
fn js_reference_identity_release_and_ownership_boundary() {
    if !node_available() {
        return;
    }
    let workspace = Workspace::new();
    let file = workspace.write(
        "consistency.js",
        "const object = { value: 1 };\nconst alias = object;\nconst refA = turchRef(object);\nconst refB = turchRef(alias);\n// @turch\nlet same = refA == refB\nlet before = refA.value\nrefA.value = 2\n// @endturch\nconsole.log(same, before, object.value);\nconsole.log(turchRelease(object));\n// Releasing the handle does not destroy the host object.\nconsole.log(object.value);\ntry {\n// @turch\nlet after = refA.value\n// @endturch\n} catch (error) {\n    console.log(String(error.message).includes(\"unknown reference\"));\n}\n",
    );
    let (code, stdout, stderr) = polyglot_cli(&workspace, "run", &file);
    assert_eq!(code, 0, "stderr: {stderr}");
    assert_eq!(
        stdout.replace("\r\n", "\n").trim(),
        "true 1 2\ntrue\n2\ntrue"
    );
}

#[test]
fn py_reference_identity_release_and_ownership_boundary() {
    let Some(python) = python_bin() else {
        return;
    };
    let workspace = Workspace::new();
    let file = workspace.write(
        "consistency.py",
        "object_value = {\"value\": 1}\nalias = object_value\nref_a = turch_ref(object_value)\nref_b = turch_ref(alias)\n# @turch\nlet same = ref_a == ref_b\nlet before = ref_a.value\nref_a.value = 2\n# @endturch\nprint(same, before, object_value[\"value\"])\nprint(turch_release(object_value))\n# Releasing the handle does not destroy the host object.\nprint(object_value[\"value\"])\ntry:\n    # @turch\n    let after = ref_a.value\n    # @endturch\nexcept Exception as error:\n    print(\"unknown reference\" in str(error))\n",
    );
    let (code, stdout, stderr) = polyglot_python(&workspace, "run", &file, &python);
    assert_eq!(code, 0, "stderr: {stderr}");
    assert_eq!(
        stdout.replace("\r\n", "\n").trim(),
        "True 1 2\nTrue\n2\nTrue"
    );
}

#[test]
fn log_analyzer_app_runs() {
    if !node_available() {
        return;
    }
    let apps = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("polyglot/apps");
    let workspace = Workspace::new();
    let log = workspace.write(
        "sample.log",
        "2026-12-15 10:00:00 INFO server started\n2026-12-15 10:00:01 WARN slow request\n2026-12-15 10:00:02 ERROR timeout\n2026-12-15 10:00:03 INFO request ok\n2026-12-15 10:00:04 DEBUG trace\n",
    );
    let app = apps.join("log_analyzer.js");
    let output = Command::new(exe())
        .args(["polyglot", "run", &app.to_string_lossy()])
        .env("LOG_FILE", &log)
        .current_dir(&workspace.root)
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{stderr}");
    assert!(stdout.contains("INFO: 2"), "{stdout}");
    assert!(stdout.contains("WARN: 1"), "{stdout}");
    assert!(stdout.contains("ERROR: 1"), "{stdout}");
    assert!(stdout.contains("other: 1"), "{stdout}");
    assert!(stdout.contains("total: 5"), "{stdout}");
    assert!(workspace.root.join("sample.log.report.txt").exists());
}

#[test]
fn showcase_examples_run() {
    if !node_available() {
        return;
    }
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("polyglot/examples/showcase");
    let cases = [
        ("inventory.js", "in stock value: 520"),
        ("report.py", "EU: 160 US: 80"),
        ("pipeline.ts", "temps: first=18 average=21.333333333333332"),
    ];
    for (file, expected) in cases {
        if file.ends_with(".py") && python_bin().is_none() {
            continue;
        }
        if file.ends_with(".ts") && !tsc_available() {
            continue;
        }
        let path = root.join(file).to_string_lossy().to_string();
        let mut command = Command::new(exe());
        command.args(["polyglot", "run", &path]).current_dir(&root);
        if let Some(python) = python_bin() {
            command.env("PYTHON", python);
        }
        let output = command.output().unwrap();
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(0), "{file}: {stderr}");
        assert_eq!(stdout.trim(), expected, "{file}");
    }
}

#[test]
fn cli_scan_check_extract_and_languages() {
    let workspace = Workspace::new();
    let file = workspace.write(
        "demo.js",
        "// @turch\nlet x = 41\n// @endturch\nconsole.log(x);\n",
    );
    let path = file.to_string_lossy().to_string();

    let (code, stdout, _) = cli(&workspace.root, &["polyglot", "scan", &path]);
    assert_eq!(code, 0);
    assert!(stdout.contains("polyglot-scan v1"));
    assert!(stdout.contains("language javascript"));
    assert!(stdout.contains("blocks 1"));
    assert!(stdout.contains("block 1: host lines 1-3"));

    let (code, stdout, _) = cli(&workspace.root, &["polyglot", "check", &path]);
    assert_eq!(code, 0);
    assert!(stdout.contains("no issues found"));

    let (code, stdout, _) = cli(&workspace.root, &["polyglot", "extract", &path]);
    assert_eq!(code, 0);
    assert_eq!(stdout, "let x = 41\n");

    let (code, stdout, _) = cli(&workspace.root, &["polyglot", "languages"]);
    assert_eq!(code, 0);
    assert!(stdout.contains("javascript"));
    assert!(stdout.contains("python"));
    assert!(stdout.contains("html"));
}

#[test]
fn cli_reports_errors_with_exit_code_one() {
    let workspace = Workspace::new();
    let file = workspace.write("bad.js", "// @turch\nlet x = nope\n// @endturch\n");
    let path = file.to_string_lossy().to_string();
    let (code, _, stderr) = cli(&workspace.root, &["polyglot", "check", &path]);
    assert_eq!(code, 1);
    assert!(stderr.contains("E0201"));
    assert!(stderr.contains("bad.js:2"));
}

#[test]
fn cli_usage_errors_exit_two() {
    let workspace = Workspace::new();
    let file = workspace.write("demo.js", "// @turch\nlet x = 1\n// @endturch\n");
    let path = file.to_string_lossy().to_string();

    let (code, _, stderr) = cli(&workspace.root, &["polyglot"]);
    assert_eq!(code, 2);
    assert!(stderr.contains("requires a subcommand"));

    let (code, _, stderr) = cli(
        &workspace.root,
        &["polyglot", "check", &path, "--lang", "klingon"],
    );
    assert_eq!(code, 2);
    assert!(stderr.contains("Unknown host language"));

    let (code, _, _) = cli(&workspace.root, &["polyglot", "check", "missing.js"]);
    assert_eq!(code, 2);
}

#[test]
fn cli_language_can_be_forced_for_unknown_extensions() {
    let workspace = Workspace::new();
    let file = workspace.write("script.template", "# @turch\nlet x = 1\n# @endturch\n");
    let path = file.to_string_lossy().to_string();
    let (code, _, stderr) = cli(&workspace.root, &["polyglot", "check", &path]);
    assert_eq!(code, 2);
    assert!(stderr.contains("Cannot infer a host language"));

    let (code, stdout, _) = cli(
        &workspace.root,
        &["polyglot", "check", &path, "--lang", "python"],
    );
    assert_eq!(code, 0);
    assert!(stdout.contains("no issues found"));
}
