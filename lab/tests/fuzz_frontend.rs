//! Frontend fuzzing and malformed-source handling (lab phases 11-16).
//!
//! Deterministic, bounded, and panic-safe: every input is either accepted or
//! rejected with a diagnostic. A panic is a failure and is reported with the
//! exact input.

use turch_lab::{check, lex, parse, Rng};

const ALPHABET: &[char] = &[
    'a',
    'Z',
    '0',
    '1',
    '9',
    '_',
    ' ',
    '\n',
    '\r',
    '\t',
    '{',
    '}',
    '(',
    ')',
    '[',
    ']',
    '<',
    '>',
    '"',
    '\'',
    '\\',
    '/',
    '*',
    '+',
    '-',
    '%',
    '=',
    '!',
    '&',
    '|',
    '.',
    ',',
    ':',
    ';',
    '@',
    '#',
    '$',
    '\u{0}',
    '\u{7f}',
    '\u{e7}',
    '\u{131}',
    '\u{1f600}',
    '\u{0301}',
    '\u{feff}',
];

fn random_text(rng: &mut Rng, max_len: usize) -> String {
    let len = rng.range(0, max_len + 1);
    (0..len).map(|_| *rng.pick(ALPHABET)).collect()
}

fn assert_no_panic(kind: &str, source: &str, outcome: turch_lab::Outcome) {
    if let turch_lab::Outcome::Panic(message) = outcome {
        panic!("{kind} panicked on input {source:?}: {message}");
    }
}

#[test]
fn random_unicode_source_never_panics_the_frontend() {
    let mut rng = Rng::new(0xf0_0d_2026);
    for case in 0..1500 {
        let source = random_text(&mut rng, 80);
        assert_no_panic(&format!("lex case {case}"), &source, lex(&source));
        assert_no_panic(&format!("parse case {case}"), &source, parse(&source));
        assert_no_panic(&format!("check case {case}"), &source, check(&source));
    }
}

const SEEDS: &[&str] = &[
    "let x = 1\nprint(x)\n",
    "fn f(a: Int) -> Int {\n    return a + 1\n}\nprint(f(2))\n",
    "struct P {\n    x: Int,\n}\nlet p = P { x: 1 }\nprint(p.x)\n",
    "enum C {\n    A,\n    B(Int),\n}\nmatch C.A {\n    A => print(1),\n    B(n) => print(n),\n}\n",
    "trait T {\n    fn m(self) -> Int\n}\nstruct S {\n    n: Int,\n}\nimpl T for S {\n    fn m(self) -> Int { return self.n }\n}\nprint(S { n: 1 }.m())\n",
    "import math\nprint(math.abs(-1))\n",
    "let a = [1, 2, 3]\nfor v in a {\n    print(v)\n}\n",
];

#[test]
fn mutated_valid_programs_never_panic() {
    let mut rng = Rng::new(0xdead_2026);
    for case in 0..1000 {
        let seed = SEEDS[rng.next() % SEEDS.len()];
        let mut chars: Vec<char> = seed.chars().collect();
        let mutations = rng.range(1, 5);
        for _ in 0..mutations {
            if chars.is_empty() {
                break;
            }
            let position = rng.next() % chars.len();
            match rng.next() % 3 {
                0 => {
                    chars.remove(position);
                }
                1 => chars.insert(position, *rng.pick(ALPHABET)),
                _ => chars[position] = *rng.pick(ALPHABET),
            }
        }
        let source: String = chars.into_iter().collect();
        assert_no_panic(
            &format!("mutated parse case {case}"),
            &source,
            parse(&source),
        );
        assert_no_panic(
            &format!("mutated check case {case}"),
            &source,
            check(&source),
        );
    }
}

#[test]
fn malformed_sources_are_rejected_with_diagnostics() {
    let malformed = [
        "",
        "let",
        "let x =",
        "fn f(",
        "if true {",
        "match x {",
        "struct S { x: }",
        "enum E { A( }",
        "\"unterminated",
        "/* unterminated",
        "let x = 1;",
        "print((((((((((((((((((((((((((((((((((1))))))))))))))))))))))))))))))))))",
        "let x = 1\n\x00",
    ];
    for source in malformed {
        let outcome = parse(source);
        if let turch_lab::Outcome::Ok(_) = outcome {
            // Empty input is a valid empty program; everything else here is
            // expected to be rejected.
            assert!(source.is_empty(), "expected a parse error for {source:?}");
        }
        assert_no_panic("malformed parse", source, outcome);
    }
}

#[test]
fn recovery_reports_multiple_independent_errors_without_panicking() {
    let source = "let a = \nlet b = 2\nfn f( {\n}\nlet c = 3\n";
    let result = std::panic::catch_unwind(|| {
        let tokens = turch::lexer::lex(source)?;
        Ok::<_, Vec<turch::diagnostics::Diagnostic>>(turch::parser::parse_recovering(&tokens))
    });
    let diagnostics = match result {
        Ok(Ok((_program, diagnostics))) => diagnostics,
        Ok(Err(errors)) => errors,
        Err(_) => panic!("recovering parser panicked"),
    };
    assert!(
        diagnostics.len() >= 2,
        "expected multiple recovered errors, got {}",
        diagnostics.len()
    );
    assert!(diagnostics
        .iter()
        .all(|diagnostic| diagnostic.span.is_some()));
}
