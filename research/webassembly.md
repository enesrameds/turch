# WebAssembly research notes

Status: **RESEARCH**. TURCH emits no WebAssembly today.

## Requirements for a future implementation

- Valid WASM module output with a documented ABI.
- Defined behavior for integers, floats, strings, and collections in linear
  memory.
- Memory safety: no out-of-bounds access and no host memory exposure.
- Host interaction model for `io`, `time`, `system`, and `print`.
- Browser compatibility without nonstandard imports.
- Reproducible builds: same source and compiler version produce the same bytes.

## Likely path

Reuse the checked IR intended for the bytecode and native backends. Lower it to
WASM after object layout and string representation are fixed. The browser
playground on the documentation site is a separate JavaScript interpreter; it
is not WASM and must not be presented as such.

## Risks

- File I/O and system APIs need capability-based host functions.
- Closures and shared collections need an explicit heap layout.
- Recursion depth limits must be enforced independently of the host stack.
- Debugging and source maps are unsolved.

No implementation claim should be made until a `.wasm` artifact is produced and
executed by an independent runtime.
