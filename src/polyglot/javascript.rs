//! JavaScript host adapter: turns a mixed TURCH/JS file into executable JS.
//!
//! TURCH segments run through the `turch bridge` process (Phase 4). Every
//! bridge request is a fresh process, so the generated code re-injects the
//! current TURCH bindings as host values and re-declares TURCH functions.
//! Values cross as JSON: scalars, strings, arrays, maps, and plain objects are
//! copied, not shared. A TURCH `let` becomes a `var` at module scope, so
//! JavaScript sees it after the block.
//!
//! The generated file is an ES module. Host code is preserved line for line,
//! and a line-level source map lets Node map JavaScript stack traces back to
//! the original file.

use crate::diagnostics::Diagnostic;
use crate::token::Span;

use super::common::{
    collect_declarations, host_identifiers, line_of, strip_trailing_semicolons, TurchDeclarations,
};

pub use super::common::BridgeMode;
use super::extractor::PolyglotSource;
use super::markers::{CommentSyntax, Language};
use super::mixed::{self, MixedBlock, Ownership};

/// Generated JavaScript and its source map.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JsBuild {
    pub source: String,
    pub source_map: String,
    /// Generated line index (0-based) -> one-based host line, when mapped.
    pub line_map: Vec<Option<usize>>,
    /// Worker module `(file name, source)` for the persistent bridge.
    pub worker: Option<(String, String)>,
}

struct Generator {
    lines: Vec<GeneratedLine>,
}

struct GeneratedLine {
    text: String,
    /// One-based host line this generated line came from, when any.
    host_line: Option<usize>,
}

impl Generator {
    fn emit(&mut self, text: impl Into<String>, host_line: Option<usize>) {
        self.lines.push(GeneratedLine {
            text: text.into(),
            host_line,
        });
    }

    fn source(&self) -> String {
        let mut source = String::new();
        for line in &self.lines {
            source.push_str(&line.text);
            source.push('\n');
        }
        source
    }

    /// Line-level source map (generated line -> host line, column 0).
    fn source_map(&self, generated_name: &str, host_name: &str) -> String {
        let mut mappings = String::new();
        let mut previous_host_line = 0i64;
        for (index, line) in self.lines.iter().enumerate() {
            if index > 0 {
                mappings.push(';');
            }
            if let Some(host_line) = line.host_line {
                let delta = host_line as i64 - 1 - previous_host_line;
                previous_host_line = host_line as i64 - 1;
                // [generated column 0, source 0, original line delta, column 0]
                mappings.push_str("AA");
                mappings.push_str(&base64_vlq(delta));
                mappings.push('A');
            }
        }
        format!(
            "{{\"version\":3,\"file\":{},\"sources\":[{}],\"names\":[],\"mappings\":{}}}",
            json_string(generated_name),
            json_string(host_name),
            json_string(&mappings)
        )
    }
}

fn json_string(value: &str) -> String {
    crate::polyglot::json::Json::String(value.to_owned()).render()
}

const BASE64: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Worker module that owns the persistent bridge process. The main thread
/// blocks in `Atomics.wait`; this worker performs the asynchronous pipe I/O and
/// wakes it with the response.
pub const BRIDGE_WORKER: &str = r#"// Generated TURCH bridge worker. Do not edit.
import { parentPort, workerData } from "node:worker_threads";
import { spawn } from "node:child_process";

const control = new Int32Array(workerData.control);
const requestBytes = new Uint8Array(workerData.request);
const responseBytes = new Uint8Array(workerData.response);

const child = spawn(workerData.bin, ["bridge"], { stdio: ["pipe", "pipe", "inherit"] });
child.unref();
if (child.stdin.unref) child.stdin.unref();
if (child.stdout.unref) child.stdout.unref();

let pending = "";
const waiters = [];
let failed = null;

function failureLine(error) {
  return JSON.stringify({
    ok: false,
    errors: [{
      code: "E0400",
      message: "cannot start the TURCH bridge (" + workerData.bin + "): " + error.message,
    }],
  });
}

function deliver(line, kind) {
  const bytes = Buffer.from(line, "utf8");
  if (bytes.length > responseBytes.length) {
    Atomics.store(control, 2, -1);
  } else {
    responseBytes.set(bytes);
    Atomics.store(control, 2, bytes.length);
  }
  Atomics.store(control, 3, kind);
  Atomics.store(control, 0, 1);
  Atomics.notify(control, 0);
}

child.on("error", (error) => {
  failed = error;
  const resolve = waiters.shift();
  if (resolve) resolve(failureLine(error));
});

child.stdout.on("data", (chunk) => {
  pending += chunk.toString("utf8");
  let index;
  while ((index = pending.indexOf("\n")) >= 0) {
    const line = pending.slice(0, index);
    pending = pending.slice(index + 1);
    const resolve = waiters.shift();
    if (resolve) resolve(line);
  }
});

parentPort.on("message", () => {
  if (failed) {
    deliver(failureLine(failed), 0);
    return;
  }
  const length = Atomics.load(control, 1);
  const text = Buffer.from(requestBytes.subarray(0, length)).toString("utf8");
  waiters.push((line) => {
    let kind = 0;
    try {
      const type = JSON.parse(line).type;
      if (type === "callback" || type === "ref_get" || type === "ref_set") kind = 1;
    } catch (error) {}
    deliver(line, kind);
  });
  try {
    child.stdin.write(text + "\n");
  } catch (error) {
    failed = error;
    const resolve = waiters.shift();
    if (resolve) resolve(failureLine(error));
  }
});
"#;

fn base64_vlq(value: i64) -> String {
    let mut value = if value < 0 {
        ((-value) << 1) | 1
    } else {
        value << 1
    };
    let mut output = String::new();
    loop {
        let mut digit = (value & 0b11111) as usize;
        value >>= 5;
        if value > 0 {
            digit |= 0b100000;
        }
        output.push(BASE64[digit] as char);
        if value == 0 {
            break;
        }
    }
    output
}

fn host_declarations(
    host_source: &str,
    processed: &PolyglotSource,
    language: &Language,
) -> Vec<(String, usize)> {
    let block_lines: Vec<&std::ops::Range<usize>> = processed
        .blocks
        .iter()
        .flat_map(|block| block.lines.iter())
        .collect();
    let mut found = Vec::new();
    let mut state = super::scanner::ScanState::default();
    let mut brace_depth = 0i32;
    let mut offset = 0usize;
    for line in host_source.split_inclusive('\n') {
        let range = offset..offset + line.len();
        offset += line.len();
        if block_lines.contains(&&range) {
            state.scan_line(line, language.dialect);
            continue;
        }
        if state.is_normal() {
            let visible = match &language.config.comment {
                CommentSyntax::Line { prefix } => {
                    line.split(prefix.as_str()).next().unwrap_or(line)
                }
                CommentSyntax::Block { open, .. } => {
                    line.split(open.as_str()).next().unwrap_or(line)
                }
                CommentSyntax::Bare => line,
            };
            let visible = strip_quoted(visible);
            // Track brace depth so declarations inside function bodies are not
            // mistaken for module-level bindings.
            let mut words: Vec<(&str, i32)> = Vec::new();
            let mut depth = brace_depth;
            let mut start: Option<usize> = None;
            for (index, ch) in visible.char_indices() {
                if ch == '{' {
                    if let Some(s) = start.take() {
                        words.push((&visible[s..index], depth));
                    }
                    depth += 1;
                } else if ch == '}' {
                    if let Some(s) = start.take() {
                        words.push((&visible[s..index], depth));
                    }
                    depth -= 1;
                } else if ch.is_ascii_alphanumeric() || ch == '_' || ch == '$' {
                    start.get_or_insert(index);
                } else if let Some(s) = start.take() {
                    words.push((&visible[s..index], depth));
                }
            }
            if let Some(s) = start {
                words.push((&visible[s..], depth));
            }
            brace_depth = depth.max(0);
            for (index, (word, word_depth)) in words.iter().enumerate() {
                if *word_depth != 0 {
                    continue;
                }
                if matches!(*word, "const" | "let" | "var" | "function" | "class") {
                    if let Some((name, _)) = words.get(index + 1) {
                        found.push(((*name).to_owned(), line_of(host_source, range.start)));
                    }
                }
                if *word == "import" {
                    for (name, _) in &words[index + 1..] {
                        if *name == "from" {
                            break;
                        }
                        if matches!(*name, "import" | "as" | "default") {
                            continue;
                        }
                        found.push(((*name).to_owned(), line_of(host_source, range.start)));
                    }
                }
            }
        }
        state.scan_line(line, language.dialect);
    }
    found
}

/// Replace quoted text with spaces so string contents are not mistaken for
/// declarations.
fn strip_quoted(line: &str) -> String {
    let mut output = String::with_capacity(line.len());
    let mut quote: Option<char> = None;
    for ch in line.chars() {
        match quote {
            Some(current) => {
                if ch == current {
                    quote = None;
                }
                output.push(' ');
            }
            None => {
                if ch == '"' || ch == '\'' || ch == '`' {
                    quote = Some(ch);
                    output.push(' ');
                } else {
                    output.push(ch);
                }
            }
        }
    }
    output
}

/// Build the executable JavaScript module for a host file.
pub fn build(
    host_source: &str,
    file_name: &str,
    language: &Language,
    output_name: &str,
    bridge_mode: BridgeMode,
) -> Result<JsBuild, Vec<Diagnostic>> {
    let processed = super::process(host_source, language)?;
    let mixed_blocks = mixed::analyze(&processed, host_source, language)?;
    let declarations = collect_declarations(&mixed_blocks, host_source);

    let mut diagnostics = Vec::new();
    for (name, line) in host_declarations(host_source, &processed, language) {
        if declarations.known.contains(&name) {
            let offset: usize = host_source
                .split_inclusive('\n')
                .take(line.saturating_sub(1))
                .map(str::len)
                .sum();
            let end = (offset + name.len()).min(host_source.len());
            diagnostics.push(
                Diagnostic::new(
                    "E0509",
                    format!("Host declaration `{name}` collides with a TURCH declaration"),
                    Some(Span::new(offset.min(end), end)),
                )
                .with_help(
                    "Rename one of them; the adapter never overwrites an existing host variable.",
                ),
            );
        }
    }
    if !diagnostics.is_empty() {
        return Err(diagnostics);
    }

    let mut generator = Generator { lines: Vec::new() };
    let typescript = output_name.ends_with(".mts") || output_name.ends_with(".ts");
    let worker_name = bridge_worker_name(output_name);
    emit_preamble(
        &mut generator,
        &declarations,
        file_name,
        typescript,
        bridge_mode,
        &worker_name,
    );

    let source_lines: Vec<&str> = host_source.split_inclusive('\n').collect();
    let mut line_index = 0usize;
    for (index, block) in processed.blocks.iter().enumerate() {
        // Host lines before the opening marker.
        while line_index + 1 < block.open_line {
            let text = source_lines.get(line_index).copied().unwrap_or("");
            generator.emit(text.trim_end_matches(['\r', '\n']), Some(line_index + 1));
            line_index += 1;
        }
        // Marker lines and block content are replaced.
        line_index = block.close_line;
        emit_block(
            &mut generator,
            index + 1,
            &mixed_blocks[index],
            host_source,
            &declarations,
        );
    }
    while line_index < source_lines.len() {
        let text = source_lines[line_index];
        generator.emit(text.trim_end_matches(['\r', '\n']), Some(line_index + 1));
        line_index += 1;
    }

    let mut source = generator.source();
    source.push_str(&format!("//# sourceMappingURL={output_name}.map\n"));
    Ok(JsBuild {
        source,
        source_map: generator.source_map(output_name, file_name),
        line_map: generator.lines.iter().map(|line| line.host_line).collect(),
        worker: match bridge_mode {
            BridgeMode::Persistent => Some((worker_name, BRIDGE_WORKER.to_owned())),
            BridgeMode::OneShot => None,
        },
    })
}

/// Worker module name for a generated module (`demo.polyglot.mjs` ->
/// `demo.polyglot.bridge.mjs`).
fn bridge_worker_name(output_name: &str) -> String {
    let stem = output_name
        .strip_suffix(".mjs")
        .or_else(|| output_name.strip_suffix(".mts"))
        .unwrap_or(output_name);
    format!("{stem}.bridge.mjs")
}

fn emit_preamble(
    generator: &mut Generator,
    declarations: &TurchDeclarations,
    file_name: &str,
    typescript: bool,
    bridge_mode: BridgeMode,
    worker_name: &str,
) {
    generator.emit(
        format!("// Generated by `turch polyglot build` from {file_name}. Do not edit."),
        None,
    );
    generator.emit(
        "// TURCH segments run through `turch bridge`; host code is preserved.",
        None,
    );
    if typescript {
        // The project ships no @types/node, so tsc cannot resolve Node types.
        generator.emit("// @ts-ignore -- no @types/node in this project", None);
        match bridge_mode {
            BridgeMode::Persistent => {
                generator.emit("import { Worker } from \"node:worker_threads\";", None)
            }
            BridgeMode::OneShot => {
                generator.emit("import { execFileSync } from \"node:child_process\";", None)
            }
        }
        generator.emit(
            "declare const process: { stdout: { write(text: string): void }; env: Record<string, string | undefined> };",
            None,
        );
        generator.emit(
            "declare const Buffer: { from(data: string | Uint8Array, encoding?: string): any };",
            None,
        );
    } else {
        match bridge_mode {
            BridgeMode::Persistent => {
                generator.emit("import { Worker } from \"node:worker_threads\";", None)
            }
            BridgeMode::OneShot => {
                generator.emit("import { execFileSync } from \"node:child_process\";", None)
            }
        }
    }
    generator.emit("", None);
    generator.emit("const __turchState = {};", None);
    generator.emit("let __turchId = 0;", None);
    generator.emit(
        format!(
            "const __turchHoisted = {};",
            json_string(&declarations.hoisted.join("\n"))
        ),
        None,
    );
    generator.emit(
        format!(
            "const __turchHoistedLines = [{}];",
            declarations
                .hoisted_line_map
                .iter()
                .map(|line| line.to_string())
                .collect::<Vec<_>>()
                .join(", ")
        ),
        None,
    );
    generator.emit("", None);
    if bridge_mode == BridgeMode::Persistent {
        generator.emit(
            "const __bridgeControl = new Int32Array(new SharedArrayBuffer(16));",
            None,
        );
        generator.emit(
            "const __bridgeRequest = new SharedArrayBuffer(16 * 1024 * 1024);",
            None,
        );
        generator.emit(
            "const __bridgeResponse = new SharedArrayBuffer(64 * 1024 * 1024);",
            None,
        );
        generator.emit(
            "const __bridgeRequestBytes = new Uint8Array(__bridgeRequest);",
            None,
        );
        generator.emit(
            "const __bridgeResponseBytes = new Uint8Array(__bridgeResponse);",
            None,
        );
        generator.emit(
            format!(
                "const __bridgeWorker = new Worker(new URL(\"./{worker_name}\", import.meta.url), {{"
            ),
            None,
        );
        generator.emit("  workerData: {", None);
        generator.emit("    bin: process.env.TURCH_BIN ?? \"turch\",", None);
        generator.emit("    control: __bridgeControl.buffer,", None);
        generator.emit("    request: __bridgeRequest,", None);
        generator.emit("    response: __bridgeResponse,", None);
        generator.emit("  },", None);
        generator.emit("});", None);
        generator.emit("__bridgeWorker.unref();", None);
        generator.emit("", None);
        generator.emit("const __callbacks = new Map();", None);
        generator.emit("const __callbackIds = new Map();", None);
        generator.emit("let __callbackNext = 0;", None);
        generator.emit("let __bridgeBusy = false;", None);
        generator.emit("", None);
        generator.emit("function __invokeCallback(message) {", None);
        generator.emit(
            "  const callback = __callbacks.get(message.callback);",
            None,
        );
        generator.emit(
            if typescript {
                "  const reply: Record<string, any> = { token: message.token };"
            } else {
                "  const reply = { token: message.token };"
            },
            None,
        );
        generator.emit("  if (!callback) {", None);
        generator.emit("    reply.ok = false;", None);
        generator.emit(
            "    reply.error = \"unknown callback \" + message.callback;",
            None,
        );
        generator.emit("    return JSON.stringify(reply);", None);
        generator.emit("  }", None);
        generator.emit("  try {", None);
        generator.emit("    reply.value = callback(...(message.args ?? []));", None);
        generator.emit("    reply.ok = true;", None);
        generator.emit("    if (reply.value === undefined) {", None);
        generator.emit("      reply.ok = false;", None);
        generator.emit("      reply.error = \"callback returned no value\";", None);
        generator.emit(
            "    } else if (typeof reply.value === \"function\") {",
            None,
        );
        generator.emit("      reply.ok = false;", None);
        generator.emit(
            "      reply.error = \"callback returned a function\";",
            None,
        );
        generator.emit("    }", None);
        generator.emit("  } catch (error) {", None);
        generator.emit("    reply.ok = false;", None);
        generator.emit(
            "    reply.error = String((error && error.message) || error);",
            None,
        );
        generator.emit("  }", None);
        generator.emit("  try {", None);
        generator.emit("    return JSON.stringify(reply);", None);
        generator.emit("  } catch (error) {", None);
        generator.emit(
            "    return JSON.stringify({ token: message.token, ok: false, error: \"callback returned an unsupported value\" });",
            None,
        );
        generator.emit("  }", None);
        generator.emit("}", None);
        generator.emit("", None);
        generator.emit("", None);
        generator.emit("const __refs = new Map();", None);
        generator.emit("const __refIds = new Map();", None);
        generator.emit("let __refNext = 0;", None);
        generator.emit("", None);
        generator.emit("function turchRef(value) {", None);
        generator.emit("  if (!__refIds.has(value)) {", None);
        generator.emit("    __refNext += 1;", None);
        generator.emit("    __refIds.set(value, __refNext);", None);
        generator.emit("    __refs.set(__refNext, value);", None);
        generator.emit("  }", None);
        generator.emit(
            "  return { __ref: __refIds.get(value), label: typeof value };",
            None,
        );
        generator.emit("}", None);
        generator.emit("", None);
        generator.emit(
            "// Drop a registered reference so the host can collect the object.",
            None,
        );
        generator.emit(
            "// Existing TURCH handles become stale: accessing them is an error.",
            None,
        );
        generator.emit("function turchRelease(value) {", None);
        generator.emit(
            "  // Releasing a callback makes existing TURCH handles stale.",
            None,
        );
        generator.emit("  if (typeof value === \"function\") {", None);
        generator.emit("    const callback = __callbackIds.get(value);", None);
        generator.emit("    if (callback === undefined) return false;", None);
        generator.emit("    __callbackIds.delete(value);", None);
        generator.emit("    __callbacks.delete(callback);", None);
        generator.emit("    return true;", None);
        generator.emit("  }", None);
        generator.emit("  const id = __refIds.get(value);", None);
        generator.emit("  if (id === undefined) return false;", None);
        generator.emit("  __refIds.delete(value);", None);
        generator.emit("  __refs.delete(id);", None);
        generator.emit("  return true;", None);
        generator.emit("}", None);
        generator.emit("", None);
        generator.emit("function __wrapRef(value) {", None);
        generator.emit("  if (typeof value === \"function\") {", None);
        generator.emit("    if (!__callbackIds.has(value)) {", None);
        generator.emit("      __callbackNext += 1;", None);
        generator.emit("      __callbackIds.set(value, __callbackNext);", None);
        generator.emit("      __callbacks.set(__callbackNext, value);", None);
        generator.emit("    }", None);
        generator.emit(
            "    return { __callback: __callbackIds.get(value), name: \"host method\" };",
            None,
        );
        generator.emit("  }", None);
        generator.emit(
            "  if (typeof value === \"object\" && value !== null) {",
            None,
        );
        generator.emit("    return turchRef(value);", None);
        generator.emit("  }", None);
        generator.emit("  return value;", None);
        generator.emit("}", None);
        generator.emit("", None);
        generator.emit("function __unwrapRef(value) {", None);
        generator.emit(
            "  if (value && typeof value === \"object\" && \"__ref\" in value) {",
            None,
        );
        generator.emit("    return __refs.get(value.__ref);", None);
        generator.emit("  }", None);
        generator.emit("  return value;", None);
        generator.emit("}", None);
        generator.emit("", None);
        generator.emit("function __invokeRef(message) {", None);
        generator.emit("  const target = __refs.get(message.ref);", None);
        generator.emit(
            if typescript {
                "  const reply: Record<string, any> = { token: message.token };"
            } else {
                "  const reply = { token: message.token };"
            },
            None,
        );
        generator.emit("  if (target === undefined) {", None);
        generator.emit("    reply.ok = false;", None);
        generator.emit(
            "    reply.error = \"unknown reference \" + message.ref;",
            None,
        );
        generator.emit("    return JSON.stringify(reply);", None);
        generator.emit("  }", None);
        generator.emit(
            "  const key = message.key && \"field\" in message.key ? message.key.field : message.key.index;",
            None,
        );
        generator.emit("  try {", None);
        generator.emit("    if (message.type === \"ref_get\") {", None);
        generator.emit("      reply.value = __wrapRef(target[key]);", None);
        generator.emit("      reply.ok = true;", None);
        generator.emit("    } else {", None);
        generator.emit("      target[key] = message.value;", None);
        generator.emit("      reply.value = __wrapRef(target[key]);", None);
        generator.emit("      reply.ok = true;", None);
        generator.emit("    }", None);
        generator.emit("  } catch (error) {", None);
        generator.emit("    reply.ok = false;", None);
        generator.emit(
            "    reply.error = String((error && error.message) || error);",
            None,
        );
        generator.emit("  }", None);
        generator.emit("  try {", None);
        generator.emit("    return JSON.stringify(reply);", None);
        generator.emit("  } catch (error) {", None);
        generator.emit(
            "    return JSON.stringify({ token: message.token, ok: false, error: \"reference returned an unsupported value\" });",
            None,
        );
        generator.emit("  }", None);
        generator.emit("}", None);
        generator.emit("", None);
        generator.emit("function __turchSend(request, hostLine) {", None);
        generator.emit("  if (__bridgeBusy) {", None);
        generator.emit(
            format!(
                "    throw new Error({} + \":\" + hostLine + \": reentrant TURCH call from a host callback is not supported\");",
                json_string(file_name)
            ),
            None,
        );
        generator.emit("  }", None);
        generator.emit("  __bridgeBusy = true;", None);
        generator.emit("  try {", None);
        generator.emit("    return __turchSendInner(request, hostLine);", None);
        generator.emit("  } finally {", None);
        generator.emit("    __bridgeBusy = false;", None);
        generator.emit("  }", None);
        generator.emit("}", None);
        generator.emit("", None);
    }
    generator.emit(
        if bridge_mode == BridgeMode::Persistent {
            "function __turchSendInner(request, hostLine) {"
        } else {
            "function __turchSend(request, hostLine) {"
        },
        None,
    );
    generator.emit("  let payload;", None);
    generator.emit("  try {", None);
    generator.emit("    payload = JSON.stringify(request);", None);
    generator.emit("  } catch (error) {", None);
    generator.emit(
        format!(
            "    const failure = new Error({} + \":\" + hostLine + \": host value cannot be serialized as JSON (circular reference?)\");",
            json_string(file_name)
        ),
        None,
    );
    generator.emit("    failure.stack = failure.message;", None);
    generator.emit("    throw failure;", None);
    generator.emit("  }", None);
    match bridge_mode {
        BridgeMode::Persistent => {
            generator.emit("  const bytes = Buffer.from(payload, \"utf8\");", None);
            generator.emit("  if (bytes.length > __bridgeRequestBytes.length) {", None);
            generator.emit(
                format!(
                    "    throw new Error({} + \":\" + hostLine + \": bridge request exceeds \" + __bridgeRequestBytes.length + \" bytes\");",
                    json_string(file_name)
                ),
                None,
            );
            generator.emit("  }", None);
            generator.emit("  __bridgeRequestBytes.set(bytes);", None);
            generator.emit("  Atomics.store(__bridgeControl, 1, bytes.length);", None);
            generator.emit("  let action = 1;", None);
            generator.emit("  for (;;) {", None);
            generator.emit("    Atomics.store(__bridgeControl, 0, 0);", None);
            generator.emit("    __bridgeWorker.postMessage(action);", None);
            generator.emit(
                "    const status = Atomics.wait(__bridgeControl, 0, 0, 30000);",
                None,
            );
            generator.emit("    if (Atomics.load(__bridgeControl, 0) !== 1) {", None);
            generator.emit(
                format!(
                    "      throw new Error({} + \":\" + hostLine + \": the TURCH bridge did not respond (\" + status + \")\");",
                    json_string(file_name)
                ),
                None,
            );
            generator.emit("    }", None);
            generator.emit("    const length = Atomics.load(__bridgeControl, 2);", None);
            generator.emit("    if (length < 0) {", None);
            generator.emit(
                format!(
                    "      throw new Error({} + \":\" + hostLine + \": bridge response exceeds \" + __bridgeResponseBytes.length + \" bytes\");",
                    json_string(file_name)
                ),
                None,
            );
            generator.emit("    }", None);
            generator.emit(
                "    const line = Buffer.from(__bridgeResponseBytes.subarray(0, length)).toString(\"utf8\");",
                None,
            );
            generator.emit("    if (Atomics.load(__bridgeControl, 3) !== 1) {", None);
            generator.emit("      return JSON.parse(line);", None);
            generator.emit("    }", None);
            generator.emit("    const message = JSON.parse(line);", None);
            generator.emit(
                "    const reply = message.type === \"callback\" ? __invokeCallback(message) : __invokeRef(message);",
                None,
            );
            generator.emit("    const replyBytes = Buffer.from(reply, \"utf8\");", None);
            generator.emit(
                "    if (replyBytes.length > __bridgeRequestBytes.length) {",
                None,
            );
            generator.emit(
                format!(
                    "      throw new Error({} + \":\" + hostLine + \": callback reply exceeds \" + __bridgeRequestBytes.length + \" bytes\");",
                    json_string(file_name)
                ),
                None,
            );
            generator.emit("    }", None);
            generator.emit("    __bridgeRequestBytes.set(replyBytes);", None);
            generator.emit(
                "    Atomics.store(__bridgeControl, 1, replyBytes.length);",
                None,
            );
            generator.emit("    action = 2;", None);
            generator.emit("  }", None);
        }
        BridgeMode::OneShot => {
            generator.emit("  let result;", None);
            generator.emit("  try {", None);
            generator.emit(
                "    result = execFileSync(process.env.TURCH_BIN ?? \"turch\", [\"bridge\"], {",
                None,
            );
            generator.emit("      input: payload + \"\\n\",", None);
            generator.emit("      encoding: \"utf8\",", None);
            generator.emit("      maxBuffer: 64 * 1024 * 1024,", None);
            generator.emit("    });", None);
            generator.emit("  } catch (error) {", None);
            generator.emit("    if (error && error.code === \"ENOENT\") {", None);
            generator.emit(
                format!(
                    "      const failure = new Error({} + \":\" + hostLine + \": cannot start the TURCH bridge (`\" + (process.env.TURCH_BIN ?? \"turch\") + \"`); set TURCH_BIN to the turch executable\");",
                    json_string(file_name)
                ),
                None,
            );
            generator.emit("      failure.stack = failure.message;", None);
            generator.emit("      throw failure;", None);
            generator.emit("    }", None);
            generator.emit("    throw error;", None);
            generator.emit("  }", None);
            generator.emit("  const lines = result.trim().split(/\\r?\\n/);", None);
            generator.emit("  return JSON.parse(lines[lines.length - 1]);", None);
        }
    }
    generator.emit("}", None);
    generator.emit("", None);
    generator.emit(
        "// Protocol negotiation: the bridge reports its version once.",
        None,
    );
    generator.emit(
        "const __handshake = __turchSend({ id: 0, hello: true }, 1);",
        None,
    );
    generator.emit("if (!__handshake.ok) {", None);
    generator.emit(
        "  const __entry = (__handshake.errors && __handshake.errors[0]) || {};",
        None,
    );
    generator.emit(
        format!(
            "  throw new Error({} + \": \" + (__entry.message || \"the TURCH bridge did not respond\"));",
            json_string(file_name)
        ),
        None,
    );
    generator.emit("}", None);
    generator.emit("if (__handshake.protocol !== 1) {", None);
    generator.emit(
        format!(
            "  throw new Error({} + \": the TURCH bridge protocol is incompatible (expected 1, got \" + __handshake.protocol + \"); rebuild or update turch\");",
            json_string(file_name)
        ),
        None,
    );
    generator.emit("}", None);
    generator.emit(
        "const __bridgeCapabilities = __handshake.capabilities || [];",
        None,
    );
    generator.emit("", None);
    generator.emit("function __hostValue(host, name, read) {", None);
    generator.emit("  let value;", None);
    generator.emit("  try { value = read(); } catch (error) { return; }", None);
    generator.emit("  if (typeof value === \"function\") {", None);
    match bridge_mode {
        BridgeMode::Persistent => {
            generator.emit(
                "    if (value.constructor && value.constructor.name === \"AsyncFunction\") {",
                None,
            );
            generator.emit(
                "      throw new Error(\"Async host callback `\" + name + \"` is not supported\");",
                None,
            );
            generator.emit("    }", None);
            generator.emit("    if (!__callbackIds.has(value)) {", None);
            generator.emit("      __callbackNext += 1;", None);
            generator.emit("      __callbackIds.set(value, __callbackNext);", None);
            generator.emit("      __callbacks.set(__callbackNext, value);", None);
            generator.emit("    }", None);
            generator.emit(
                "    host[name] = { __callback: __callbackIds.get(value), name: name };",
                None,
            );
            generator.emit("    return;", None);
        }
        BridgeMode::OneShot => {
            generator.emit(
                "    throw new Error(\"Host function `\" + name + \"` cannot be passed into TURCH in one-shot mode\");",
                None,
            );
        }
    }
    generator.emit("  }", None);
    if bridge_mode == BridgeMode::Persistent {
        generator.emit(
            "  if (value !== null && typeof value === \"object\" && __refIds.has(value)) {",
            None,
        );
        generator.emit("    host[name] = turchRef(value);", None);
        generator.emit("    return;", None);
        generator.emit("  }", None);
    }
    generator.emit("  host[name] = value;", None);
    generator.emit("}", None);
    generator.emit("", None);
    generator.emit(
        "function __turchFailure(response, hostLine, hoistedLines) {",
        None,
    );
    generator.emit(
        "  const error = (response.errors && response.errors[0]) || { code: \"E0400\", message: \"unknown bridge error\" };",
        None,
    );
    generator.emit(
        "  const line = error.line ? (error.line <= hoistedLines ? (__turchHoistedLines[error.line - 1] ?? hostLine) : hostLine + error.line - hoistedLines - 1) : hostLine;",
        None,
    );
    generator.emit(
        format!(
            "  const failure = new Error({} + \":\" + line + \":\" + (error.column ?? 1) + \": TURCH error[\" + error.code + \"]: \" + error.message);",
            json_string(file_name)
        ),
        None,
    );
    generator.emit("  failure.stack = failure.message;", None);
    generator.emit("  return failure;", None);
    generator.emit("}", None);
    generator.emit("", None);
    generator.emit(
        "function __turchExec(code, host, hostLine, hoistedLines) {",
        None,
    );
    generator.emit(
        "  const request = { id: ++__turchId, code: __turchHoisted ? __turchHoisted + \"\\n\" + code : code, host: Object.assign({}, __turchState, host) };",
        None,
    );
    generator.emit("  const response = __turchSend(request, hostLine);", None);
    generator.emit(
        "  if (response.output) process.stdout.write(response.output);",
        None,
    );
    generator.emit(
        "  if (!response.ok) throw __turchFailure(response, hostLine, hoistedLines);",
        None,
    );
    generator.emit("  Object.assign(__turchState, response.bindings);", None);
    generator.emit("  __turchAssign(response.bindings);", None);
    generator.emit("}", None);
    generator.emit("", None);
    generator.emit("function __turchCall(name, args, hostLine) {", None);
    generator.emit("  const host = {};", None);
    generator.emit(
        "  args.forEach((value, index) => { host[\"__arg\" + index] = value; });",
        None,
    );
    generator.emit(
        "  const params = args.map((_, index) => \"__arg\" + index).join(\", \");",
        None,
    );
    generator.emit(
        "  const request = { id: ++__turchId, code: (__turchHoisted ? __turchHoisted + \"\\n\" : \"\") + \"let __ret = \" + name + \"(\" + params + \")\", host: Object.assign({}, __turchState, host) };",
        None,
    );
    generator.emit("  const response = __turchSend(request, hostLine);", None);
    generator.emit(
        "  if (response.output) process.stdout.write(response.output);",
        None,
    );
    generator.emit(
        "  if (!response.ok) throw __turchFailure(response, hostLine, __turchHoistedLines.length);",
        None,
    );
    generator.emit("  Object.assign(__turchState, response.bindings);", None);
    generator.emit("  __turchAssign(response.bindings);", None);
    generator.emit("  if (!(\"__ret\" in response.bindings)) {", None);
    generator.emit(
        "    const entry = (response.unconvertible || []).find((item) => item.name === \"__ret\");",
        None,
    );
    generator.emit(
        format!(
            "    if (entry) throw new Error({} + \":\" + hostLine + \": TURCH function `\" + name + \"` returned a value that cannot cross the bridge: \" + entry.reason);",
            json_string(file_name)
        ),
        None,
    );
    generator.emit("  }", None);
    generator.emit("  return response.bindings.__ret;", None);
    generator.emit("}", None);
    generator.emit("", None);
    generator.emit("function __turchAssign(bindings) {", None);
    let mut names: Vec<(&String, &Option<String>)> = declarations.variables.iter().collect();
    names.sort_by(|left, right| left.0.cmp(right.0));
    for (name, _) in names {
        let assignment = if bridge_mode == BridgeMode::Persistent {
            format!(
                "  if ({0} in bindings) {1} = __unwrapRef(bindings[{0}]);",
                json_string(name),
                name
            )
        } else {
            format!(
                "  if ({0} in bindings) {1} = bindings[{0}];",
                json_string(name),
                name
            )
        };
        generator.emit(assignment, None);
    }
    generator.emit("}", None);
    generator.emit("", None);

    for (name, line) in &declarations.functions {
        generator.emit(
            format!(
                "function {name}(...args) {{ return __turchCall({}, args, {line}); }}",
                json_string(name)
            ),
            None,
        );
    }

    let mut names: Vec<(&String, &Option<String>)> = declarations.variables.iter().collect();
    names.sort_by(|left, right| left.0.cmp(right.0));
    if !names.is_empty() {
        // In TypeScript mode a TURCH-declared variable gets the inferred type
        // of its initializer when it is a scalar, so host code is checked
        // against it instead of `any`.
        let rendered: Vec<String> = names
            .iter()
            .map(|(name, ty)| match (typescript, ty) {
                (true, Some(ty)) => format!("{name}: {ty}"),
                _ => name.to_string(),
            })
            .collect();
        generator.emit(format!("var {};", rendered.join(", ")), None);
    }
    generator.emit("", None);
}

fn emit_block(
    generator: &mut Generator,
    block_index: usize,
    mixed: &MixedBlock,
    host_source: &str,
    declarations: &TurchDeclarations,
) {
    let hoisted_lines = declarations.hoisted_lines();
    for node in &mixed.nodes {
        match node.language {
            Ownership::Turch => {
                let host_line = line_of(host_source, node.host_range().start);
                let raw: String = node
                    .lines
                    .iter()
                    .map(|line| &host_source[line.clone()])
                    .collect();
                let code = strip_trailing_semicolons(&raw);
                generator.emit(
                    format!("// @turch block {block_index}, host line {host_line}"),
                    Some(host_line),
                );
                generator.emit("{", None);
                generator.emit("  const __host = {};", None);
                for name in host_identifiers(&code, &declarations.known) {
                    generator.emit(
                        format!(
                            "  __hostValue(__host, {}, () => {});",
                            json_string(&name),
                            name
                        ),
                        None,
                    );
                }
                generator.emit(
                    format!(
                        "  __turchExec({}, __host, {}, {});",
                        json_string(&code),
                        host_line,
                        hoisted_lines
                    ),
                    None,
                );
                generator.emit("}", None);
            }
            Ownership::Host => {
                for line in &node.lines {
                    generator.emit(
                        host_source[line.clone()].trim_end_matches(['\r', '\n']),
                        Some(line_of(host_source, line.start)),
                    );
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn vlq_encodes_known_values() {
        assert_eq!(base64_vlq(0), "A");
        assert_eq!(base64_vlq(1), "C");
        assert_eq!(base64_vlq(-1), "D");
        assert_eq!(base64_vlq(16), "gB");
    }

    #[test]
    fn builds_a_shared_scope_program() {
        let source = "const hostValue = 20;\n\n// @turch\nlet turchValue = 10;\nlet result = hostValue + turchValue;\n// @endturch\n\nconsole.log(result);\n";
        let language = Language::preset("javascript").unwrap();
        let build = build(
            source,
            "input.js",
            &language,
            "input.polyglot.mjs",
            BridgeMode::Persistent,
        )
        .unwrap();
        assert!(build.source.contains("var result, turchValue;"));
        assert!(build
            .source
            .contains("__hostValue(__host, \"hostValue\", () => hostValue);"));
        assert!(build.source.contains("console.log(result);"));
        assert!(build.source_map.contains("\"version\":3"));
    }

    #[test]
    fn typescript_annotates_turch_variables() {
        let source = "// @turch\nlet count = 1\nlet label = \"x\"\n// @endturch\n";
        let language = Language::preset("javascript").unwrap();
        let build = build(
            source,
            "input.ts",
            &language,
            "input.polyglot.mts",
            BridgeMode::Persistent,
        )
        .unwrap();
        assert!(
            build.source.contains("var count: number, label: string;"),
            "{}",
            build.source
        );
    }

    #[test]
    fn collision_with_host_declaration_is_reported() {
        let source = "const value = 1;\n// @turch\nlet value = 2\n// @endturch\n";
        let language = Language::preset("javascript").unwrap();
        let errors = build(
            source,
            "input.js",
            &language,
            "out.mjs",
            BridgeMode::OneShot,
        )
        .unwrap_err();
        assert_eq!(errors[0].code, "E0509");
    }

    #[test]
    fn turch_function_becomes_a_host_wrapper() {
        let source = "// @turch\nfn double(x: Int) -> Int {\n    return x * 2\n}\n// @endturch\nconsole.log(double(21));\n";
        let language = Language::preset("javascript").unwrap();
        let build = build(
            source,
            "input.js",
            &language,
            "out.mjs",
            BridgeMode::OneShot,
        )
        .unwrap();
        assert!(build.source.contains("function double(...args)"));
        assert!(build.source.contains("fn double"));
    }

    #[test]
    fn member_and_field_names_are_not_host_bindings() {
        let names = host_identifiers("let a = user.name\nlet b = Point { x: 1 }", &HashSet::new());
        assert_eq!(names, vec!["user".to_owned(), "Point".to_owned()]);
    }
}
