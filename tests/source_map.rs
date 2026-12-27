//! Source-mapping tests: generated TURCH offsets map back to exact host
//! locations, and the JavaScript adapter emits a structured source map.

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use turch::polyglot::{process, source_map::line_column, Language};

#[test]
fn turch_error_offsets_map_to_the_host_line_and_column() {
    let source = "const a = 1;\n// @turch\nlet x = missing_name + 1\n// @endturch\n";
    let language = Language::preset("javascript").unwrap();
    let processed = process(source, &language).unwrap();
    let unit = processed.check_unit(source).unwrap();
    let errors = turch::check_source(&unit.source).unwrap_err();
    let span = errors[0].span.expect("checker errors carry a span");
    let mapped = unit
        .source_map
        .map_span(span)
        .expect("the span must map back to the host");

    let (line, column) = line_column(source, mapped.start);
    assert_eq!(line, 3);
    // `missing_name` starts at column 9 of the host line.
    assert_eq!(column, 9);
    assert_eq!(
        &source[mapped.start..mapped.start + "missing_name".len()],
        "missing_name"
    );
}

#[test]
fn second_block_errors_map_to_the_second_block() {
    let source =
        "// @turch\nlet ok = 1\n// @endturch\nhost line\n// @turch\nlet bad = nope\n// @endturch\n";
    let language = Language::preset("javascript").unwrap();
    let processed = process(source, &language).unwrap();
    let unit = processed.check_unit(source).unwrap();
    let errors = turch::check_source(&unit.source).unwrap_err();
    let mapped = unit.source_map.map_span(errors[0].span.unwrap()).unwrap();
    let (line, _) = line_column(source, mapped.start);
    assert_eq!(line, 6);
}

#[test]
fn mapping_clamps_offsets_beyond_a_segment() {
    let mut map = turch::polyglot::SourceMap::default();
    map.push(0..4, 10..14);
    assert_eq!(map.map_offset(0), Some(10));
    assert_eq!(map.map_offset(3), Some(13));
    // Clamped to the host segment end instead of crossing into unrelated text.
    assert_eq!(map.map_offset(4), Some(14));
    assert_eq!(map.map_offset(5), None);
}

#[test]
fn unicode_columns_are_characters_not_bytes() {
    let source = "let café = 1\n";
    let offset = source.find("café").unwrap();
    let (line, column) = line_column(source, offset);
    assert_eq!((line, column), (1, 5));
}

static NEXT_ID: AtomicU64 = AtomicU64::new(0);

#[test]
fn javascript_adapter_writes_a_parseable_source_map() {
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    let root = std::env::temp_dir().join(format!("turch_srcmap_{}_{}", std::process::id(), id));
    fs::create_dir_all(&root).unwrap();
    let path: PathBuf = root.join("demo.js");
    fs::write(
        &path,
        "const a = 1;\n// @turch\nlet x = a + 1\n// @endturch\nconsole.log(x);\n",
    )
    .unwrap();
    let language = Language::preset("javascript").unwrap();
    let build = turch::polyglot::javascript::build(
        &fs::read_to_string(&path).unwrap(),
        "demo.js",
        &language,
        "demo.polyglot.mjs",
        turch::polyglot::javascript::BridgeMode::Persistent,
    )
    .unwrap();
    let map = turch::polyglot::json::parse(&build.source_map).expect("map must be valid JSON");
    assert_eq!(
        map.get("version"),
        Some(&turch::polyglot::json::Json::Int(3))
    );
    let turch::polyglot::json::Json::Array(sources) = map.get("sources").unwrap() else {
        panic!("sources should be an array");
    };
    assert_eq!(
        sources[0],
        turch::polyglot::json::Json::String("demo.js".to_owned())
    );
    let turch::polyglot::json::Json::String(mappings) = map.get("mappings").unwrap() else {
        panic!("mappings should be a string");
    };
    assert!(mappings.contains("AA"));
    let _ = fs::remove_dir_all(&root);
}
