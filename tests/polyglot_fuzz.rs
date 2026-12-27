//! Deterministic, bounded fuzz-style tests for the polyglot subsystem.
//!
//! They use a fixed-seed LCG, short inputs, and a bounded iteration count, so
//! a failure is reproducible and the suite can never loop forever.

use turch::polyglot::json::{self, Json};
use turch::polyglot::{mixed, process, Language};

fn next(seed: &mut u64) -> usize {
    *seed = seed
        .wrapping_mul(6364136223846793005)
        .wrapping_add(1442695040888963407);
    (*seed >> 33) as usize
}

const HOST_FRAGMENTS: &[&str] = &[
    "// @turch",
    "// @endturch",
    "# @turch",
    "# @endturch",
    "<!-- @turch -->",
    "<!-- @endturch -->",
    "/* @turch */",
    "-- @turch",
    "\"",
    "'",
    "`",
    "\\",
    "{",
    "}",
    "(",
    ")",
    "[",
    "]",
    "let x = 1",
    "const y = 2;",
    "fn f() -> Int { return 1 }",
    "// @host",
    "// @turch-code",
    "/*",
    "*/",
    "\u{1f600}",
    "if true {",
    "print(x)",
    "import math",
    "@",
    "=",
    "=>",
    "\r",
];

#[test]
fn random_host_source_never_panics() {
    for preset in Language::NAMES {
        let language = Language::preset(preset).unwrap();
        let mut seed = 0x5eed_1234;
        for _ in 0..40 {
            let mut source = String::new();
            let lines = 3 + next(&mut seed) % 25;
            for _ in 0..lines {
                source.push_str(HOST_FRAGMENTS[next(&mut seed) % HOST_FRAGMENTS.len()]);
                source.push('\n');
            }
            // Both Ok and Err are legal outcomes; a panic is not.
            if let Ok(processed) = process(&source, &language) {
                let _ = processed.extract(&source);
                let _ = processed.check_unit(&source);
                let _ = mixed::analyze(&processed, &source, &language);
            }
        }
    }
}

const TEXT_ALPHABET: &[char] = &[
    '{',
    '}',
    '[',
    ']',
    '"',
    '\\',
    ':',
    ',',
    '1',
    '-',
    'e',
    '.',
    'a',
    ' ',
    '\n',
    '\u{1f600}',
    'n',
    'u',
    '@',
    '#',
    '/',
    '*',
];

#[test]
fn random_text_never_panics_in_json_parser() {
    let mut seed = 0xdead_beef;
    for _ in 0..500 {
        let length = next(&mut seed) % 40;
        let text: String = (0..length)
            .map(|_| TEXT_ALPHABET[next(&mut seed) % TEXT_ALPHABET.len()])
            .collect();
        // Ok or Err, never a panic.
        let _ = json::parse(&text);
    }
}

fn random_string(seed: &mut u64) -> String {
    const ALPHABET: &[char] = &[
        'a',
        'Z',
        '1',
        ' ',
        '"',
        '\\',
        '\n',
        '\t',
        '\u{e7}',
        '\u{1f600}',
        '\u{0}',
    ];
    let length = next(seed) % 12;
    (0..length)
        .map(|_| ALPHABET[next(seed) % ALPHABET.len()])
        .collect()
}

fn random_json(seed: &mut u64, depth: usize) -> Json {
    let choice = if depth >= 3 {
        next(seed) % 5
    } else {
        next(seed) % 7
    };
    match choice {
        0 => Json::Null,
        1 => Json::Bool(next(seed) % 2 == 0),
        2 => Json::Int(i64::from(next(seed) as u32) - 1000),
        3 => Json::Float((next(seed) % 1000) as f64 / 8.0),
        4 => Json::String(random_string(seed)),
        5 => {
            let length = next(seed) % 4;
            Json::Array((0..length).map(|_| random_json(seed, depth + 1)).collect())
        }
        _ => {
            let length = next(seed) % 4;
            Json::Object(
                (0..length)
                    .map(|index| {
                        (
                            format!("k{index}{}", random_string(seed)),
                            random_json(seed, depth + 1),
                        )
                    })
                    .collect(),
            )
        }
    }
}

#[test]
fn random_json_values_round_trip() {
    let mut seed = 0xabcd_1234;
    for _ in 0..300 {
        let value = random_json(&mut seed, 0);
        let rendered = value.render();
        let parsed = json::parse(&rendered).expect("rendered JSON must parse");
        assert_eq!(parsed, value, "round trip failed for {rendered}");
    }
}

#[test]
fn marker_configs_are_distinct_per_preset() {
    for name in Language::NAMES {
        let language = Language::preset(name).unwrap();
        assert!(!language.config.open.is_empty());
        assert!(!language.config.close.is_empty());
        assert_ne!(language.config.open, language.config.close);
    }
}
