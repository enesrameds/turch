//! Frontend regression tests: lexer and parser diagnostics, Unicode, large
//! inputs, and depth limits. Every case must produce a diagnostic, never a
//! panic or a crash.

use turch::{check_source, run_source};

fn codes(source: &str) -> Vec<&'static str> {
    check_source(source)
        .err()
        .map(|diagnostics| diagnostics.iter().map(|d| d.code).collect())
        .unwrap_or_default()
}

fn run_output(source: &str) -> String {
    let mut output = Vec::new();
    run_source(source, &mut output).expect("program should run");
    String::from_utf8(output).unwrap()
}

#[test]
fn invalid_character_reports_e0001() {
    assert_eq!(codes("let x = @\n"), vec!["E0001"]);
}

#[test]
fn unterminated_string_reports_e0002() {
    assert_eq!(codes("let x = \"abc\n"), vec!["E0002"]);
}

#[test]
fn invalid_escape_reports_e0003() {
    assert_eq!(codes("print(\"\\q\")\n"), vec!["E0003"]);
}

#[test]
fn unterminated_block_comment_reports_e0005() {
    assert_eq!(codes("/* start\nstill\n"), vec!["E0005"]);
}

#[test]
fn unexpected_eof_reports_e0102() {
    assert_eq!(codes("let x = (1 + 2\n"), vec!["E0102"]);
}

#[test]
fn missing_variable_name_reports_e0101() {
    assert_eq!(codes("let = 5\n"), vec!["E0101"]);
}

#[test]
fn missing_return_type_reports_e0101() {
    assert_eq!(codes("fn f() {\n\n}\n"), vec!["E0101"]);
}

#[test]
fn semicolons_are_rejected() {
    assert_eq!(codes("let x = 1;\n"), vec!["E0105"]);
}

#[test]
fn unicode_identifiers_are_supported() {
    let source = "let sayı = 5\nlet café = 2\nprint(sayı + café)\n";
    assert!(check_source(source).is_ok());
    assert_eq!(run_output(source), "7\n");
}

#[test]
fn nested_block_comments_are_supported() {
    assert!(check_source("/* a /* b */ c */\nprint(1)\n").is_ok());
}

#[test]
fn statements_do_not_require_line_breaks() {
    let source = "let x = 1 let y = 2\nprint(x + y)\n";
    assert!(check_source(source).is_ok());
    assert_eq!(run_output(source), "3\n");
}

#[test]
fn crlf_and_bom_are_accepted() {
    let crlf = "let x = 1\r\nprint(x)\r\n";
    assert!(check_source(crlf).is_ok());
    let bom = "\u{feff}let x = 1\nprint(x)\n";
    assert!(check_source(bom).is_ok());
}

#[test]
fn large_source_file_is_accepted() {
    let mut source = String::new();
    for index in 0..5000 {
        source.push_str(&format!("let v{index} = {index}\n"));
    }
    assert!(check_source(&source).is_ok());
}

#[test]
fn deep_nesting_is_a_diagnostic_not_a_crash() {
    // Recursive descent to the depth limits needs more than the default
    // 2 MiB test-thread stack in a debug build.
    let handle = std::thread::Builder::new()
        .stack_size(16 * 1024 * 1024)
        .spawn(|| {
            let parens = format!("print({}1{})\n", "(".repeat(400), ")".repeat(400));
            let errors = check_source(&parens).unwrap_err();
            assert!(errors
                .iter()
                .any(|error| matches!(error.code, "E0106" | "E0239")));

            let chain = format!("print({}1)\n", "1 + ".repeat(5000));
            let errors = check_source(&chain).unwrap_err();
            assert!(errors
                .iter()
                .any(|error| matches!(error.code, "E0106" | "E0239")));
        })
        .unwrap();
    handle.join().unwrap();
}

#[test]
fn only_the_first_syntax_error_is_reported() {
    // Fail-fast parsing is documented behavior: recovery is not implemented.
    let errors = check_source("let a = @\nlet b = #\n").unwrap_err();
    assert_eq!(errors.len(), 1);
}

#[test]
fn empty_program_is_valid() {
    assert!(check_source("").is_ok());
    assert!(check_source("// only a comment\n").is_ok());
}

#[test]
fn several_independent_syntax_errors_are_reported() {
    let source = "print(1 +)\nlet x = 2\nprint(2 +)\n";
    let errors = check_source(source).unwrap_err();
    assert_eq!(errors.len(), 2, "{:?}", errors);
    assert!(errors.iter().all(|error| error.code.starts_with("E0")));
}

#[test]
fn lexer_errors_remain_fail_fast() {
    // Only parser errors are recovered; a lexical error stops lexing.
    let errors = check_source("let a = @\nlet b = )\n").unwrap_err();
    assert_eq!(errors.len(), 1);
    assert_eq!(errors[0].code, "E0001");
}

#[test]
fn a_single_syntax_error_still_reports_one_diagnostic() {
    let errors = check_source("let x = \n").unwrap_err();
    assert_eq!(errors.len(), 1);
}

#[test]
fn recovery_is_capped() {
    let mut source = String::new();
    for _ in 0..40 {
        source.push_str("let x = )\n");
    }
    let errors = check_source(&source).unwrap_err();
    assert!(errors.len() <= turch::parser::MAX_RECOVERED_ERRORS);
}

#[test]
fn recovered_programs_are_never_executed() {
    let source = "let ok = 1\nlet broken = )\nprint(ok)\n";
    let mut output = Vec::new();
    let result = run_source(source, &mut output);
    assert!(result.is_err());
    assert!(output.is_empty());
}

#[test]
fn trailing_garbage_reports_a_diagnostic() {
    assert!(!codes("let x = 1 )\n").is_empty());
}
