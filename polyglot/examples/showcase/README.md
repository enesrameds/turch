# Polyglot showcase

Realistic cross-language examples. Each file mixes host code with TURCH
blocks (see `POLYGLOT_COMPATIBILITY_MATRIX.md` for the supported subset).

Run from the repository root (the Python interpreter is taken from `PYTHON`
when set, otherwise `python`):

```sh
turch polyglot run polyglot/examples/showcase/inventory.js
turch polyglot run polyglot/examples/showcase/report.py
turch polyglot run polyglot/examples/showcase/pipeline.ts
```

Expected output:

```text
in stock value: 520
EU: 160 US: 80
temps: first=18 average=21.333333333333332
```

What each example demonstrates:

| File | Features |
| --- | --- |
| `inventory.js` | JS objects and an array flowing into TURCH, a host callback (`inStock`) called from TURCH, TURCH accumulation and a TURCH string exported back to JS |
| `report.py` | Python list of dicts into TURCH, nested `for`/`if`, and an opt-in shared reference (`turch_ref`) mutated by TURCH and observed by Python |
| `pipeline.ts` | TypeScript interfaces, a TURCH scalar annotated as `number` in the generated TS, host arithmetic with TURCH values |

These examples are executed by `tests/polyglot.rs::showcase_examples_run` when
Node, Python, and `tsc` are available.