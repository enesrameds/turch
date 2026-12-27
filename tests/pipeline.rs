//! Pipeline modularity: the stages compose exactly like `compile`, and each
//! stage's failure is propagated with its own diagnostic codes.

use turch::ast::Program;
use turch::{checker, compile, lexer, parser};

const CORPUS: &[&str] = &[
    "",
    "let x = 1\nprint(x)\n",
    "fn add(a: Int, b: Int) -> Int {\n    return a + b\n}\nprint(add(1, 2))\n",
    "struct P {\n    x: Int,\n}\nlet p = P { x: 1 }\nprint(p.x)\n",
    "enum C {\n    A,\n    B(Int),\n}\nlet c = C.B(2)\nmatch c {\n    A => print(0),\n    B(n) => print(n),\n}\n",
    "trait Show {\n    fn show(self) -> String\n}\nstruct S {\n    n: Int,\n}\nimpl Show for S {\n    fn show(self) -> String { return self.n as String }\n}\nlet s = S { n: 3 }\nprint(s.show())\n",
    "fn id[T](value: T) -> T {\n    return value\n}\nprint(id(1))\n",
    "let a = [1, 2]\nfor v in a {\n    print(v)\n}\n",
];

fn manual_pipeline(source: &str) -> Result<Program, Vec<&'static str>> {
    let tokens = lexer::lex(source).map_err(|d| codes(d))?;
    let program = parser::parse(&tokens).map_err(|d| codes(d))?;
    checker::check(&program).map_err(|d| codes(d))?;
    Ok(program)
}

fn codes(diagnostics: Vec<turch::diagnostics::Diagnostic>) -> Vec<&'static str> {
    diagnostics.iter().map(|d| d.code).collect()
}

#[test]
fn stage_composition_matches_compile() {
    for source in CORPUS {
        let compiled = compile(source);
        let manual = manual_pipeline(source);
        match (compiled, manual) {
            (Ok(left), Ok(right)) => assert_eq!(left, right, "AST differs for {source:?}"),
            (Err(left), Err(right)) => {
                let left: Vec<&str> = left.iter().map(|d| d.code).collect();
                assert_eq!(left, right, "diagnostics differ for {source:?}");
            }
            (left, right) => panic!(
                "pipeline disagreement for {source:?}: compile={:?} manual={:?}",
                left.map(|_| ()).map_err(|d| codes(d)),
                right.map(|_| ())
            ),
        }
    }
}

#[test]
fn each_stage_reports_its_own_errors() {
    // Lexer
    let errors = lexer::lex("let x = @\n").unwrap_err();
    assert_eq!(errors[0].code, "E0001");
    // Parser
    let tokens = lexer::lex("let x = \n").unwrap();
    let error = parser::parse(&tokens).unwrap_err();
    assert_eq!(error[0].code, "E0102");
    // Checker
    let tokens = lexer::lex("let x: Int = \"s\"\n").unwrap();
    let program = parser::parse(&tokens).unwrap();
    let errors = checker::check(&program).unwrap_err();
    assert_eq!(errors[0].code, "E0202");
}

#[test]
fn compile_stops_at_the_first_failing_stage() {
    // A lexical error preempts parser and checker errors.
    let errors = compile("let x = @\nlet y: Int = \"s\"\n").unwrap_err();
    assert_eq!(errors[0].code, "E0001");
    // A syntax error preempts type errors.
    let errors = compile("let y: Int = \n").unwrap_err();
    assert_eq!(errors[0].code, "E0102");
}
