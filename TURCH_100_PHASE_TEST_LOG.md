# TURCH 100-Phase Test Log

Chronological record of validation runs for the 100-phase mission.
Format: phase, command, result.

## Baseline (before Phase 01)

```text
cargo fmt --check      -> 0
cargo check            -> 0 (no warnings)
cargo test             -> 437 passed, 0 failed, 0 ignored
cargo build --release  -> 0
node website/build.mjs -> 0
node website/test-demo.mjs -> all checks passed
```

## Phases 01-03

```text
cargo fmt --check      -> 0
cargo check            -> 0 (no warnings)
cargo test             -> 437 passed, 0 failed, 0 ignored
cargo build --release  -> 0
node website/build.mjs -> 0
node website/test-demo.mjs -> all checks passed
```

Phases 01-03 are documentation/audit phases: no source code was changed, so
the baseline suite remains the evidence.
## Phase 04

```text
cargo test --test lexer -> 12 passed
cargo test             -> 449 passed, 0 failed, 0 ignored
cargo build --release  -> 0
```

## Phase 05

```text
cargo test --test parser -> 15 passed
cargo test              -> 464 passed, 0 failed, 0 ignored
```

## Phase 06

```text
cargo test --test ast_invariants -> 3 passed
cargo test                        -> 467 passed, 0 failed, 0 ignored
```

## Phase 07

```text
cargo test --test source_map -> 5 passed
cargo test                    -> 472 passed, 0 failed, 0 ignored
```

## Phase 08

```text
cargo test -> 474 passed, 0 failed, 0 ignored
```

## Phase 09

```text
cargo test --test frontend -> 22 passed
cargo test                -> 479 passed, 0 failed, 0 ignored
```

## Phase 10

```text
cargo test --test conformance -> 1 passed (68 spec cases)
cargo test                     -> 480 passed, 0 failed, 0 ignored
```

## Phase 11

```text
cargo test --test types -> 30 passed
cargo test             -> 486 passed, 0 failed, 0 ignored
```

## Phase 12

```text
cargo test -> 487 passed, 0 failed, 0 ignored
```

## Phase 13

```text
cargo test --test generics -> 16 passed
cargo test                 -> 492 passed, 0 failed, 0 ignored
```

## Phase 14

```text
cargo test --test generic_structs -> 13 passed
cargo test                       -> 505 passed, 0 failed, 0 ignored
```

## Phase 15

```text
cargo test --test generic_bounds -> 8 passed
cargo test                      -> 513 passed, 0 failed, 0 ignored
```

## Phase 16

```text
cargo test -> 517 passed, 0 failed, 0 ignored
```

## Phase 17

```text
cargo test -> 520 passed, 0 failed, 0 ignored
```

## Phase 18

```text
cargo test -> 524 passed, 0 failed, 0 ignored
```

## Phases 19-20

```text
cargo test --test type_aliases -> 8 passed
cargo test                       -> 533 passed, 0 failed, 0 ignored
cargo build --release            -> 0
```

## Phase 21

```text
cargo test --test match -> 20 passed
cargo test                -> 539 passed, 0 failed, 0 ignored
```

## Phase 22

```text
cargo test --test match -> 26 passed
cargo test                -> 545 passed, 0 failed, 0 ignored
```

## Phase 23

```text
cargo test --test option -> 6 passed
cargo test               -> 551 passed, 0 failed, 0 ignored
```

## Phase 24

```text
cargo test -> 552 passed, 0 failed, 0 ignored
```

## Phase 25

```text
cargo test -> 553 passed, 0 failed, 0 ignored
```

## Phase 26

```text
cargo test -> 556 passed, 0 failed, 0 ignored
```

## Phase 27

```text
cargo test --test closures -> 19 passed
cargo test                  -> 561 passed, 0 failed, 0 ignored
```

## Phase 28

```text
cargo test -> 562 passed, 0 failed, 0 ignored
```

## Phase 29

```text
cargo test -> 564 passed, 0 failed, 0 ignored
```

## Phase 30

```text
cargo test -> 566 passed, 0 failed, 0 ignored
```

## Phase 31

```text
cargo test -> 566 passed, 0 failed, 0 ignored (documentation-only change)
```

## Phase 32

```text
cargo test -> 566 passed, 0 failed, 0 ignored
```

## Phase 33

```text
cargo test -> 568 passed, 0 failed, 0 ignored
```

## Phase 34

```text
cargo test -> 570 passed, 0 failed, 0 ignored
```

## Phase 35

```text
cargo test -> 571 passed, 0 failed, 0 ignored
```

## Phase 36

```text
cargo test --test cycle_collector -> 6 passed
cargo test                        -> 577 passed, 0 failed, 0 ignored
```

## Phase 38

```text
cargo test -> 578 passed, 0 failed, 0 ignored
cargo build --release -> 0
```

## Phase 39

```text
cargo test --test stress -> 7 passed (0.85 s)
cargo test               -> 585 passed, 0 failed, 0 ignored
```

## Phases 40-41

```text
cargo test -> 588 passed, 0 failed, 0 ignored
```

## Phase 42

```text
cargo test --test vm_validation -> 10 passed
cargo test                       -> 589 passed, 0 failed, 0 ignored
```

## Phase 43

```text
cargo test --test vm_validation -> 13 passed
cargo test                       -> 592 passed, 0 failed, 0 ignored
```

## Phase 44

```text
cargo test --test parity -> 1 passed (44 corpus programs, 0 divergences)
cargo test             -> 592 passed, 0 failed, 0 ignored
```

## Phase 45

```text
cargo test -> 593 passed, 0 failed, 0 ignored
```

## Phase 46

```text
cargo test -> 593 passed, 0 failed, 0 ignored
```

## Phase 47

```text
cargo test -> 595 passed, 0 failed, 0 ignored
```

## Phase 48

```text
cargo test -> 596 passed, 0 failed, 0 ignored
```

## Phase 49

```text
cargo test -> 599 passed, 0 failed, 0 ignored
```

## Phase 50

```text
cargo test -> 601 passed, 0 failed, 0 ignored
```

## Phase 51

```text
cargo test -> 606 passed, 0 failed, 0 ignored
```

## Phase 52

```text
cargo test --test c_backend -> 6 passed (gcc)
cargo test                   -> 612 passed, 0 failed, 0 ignored
```

## Phase 53

```text
turch native hello.turch -> Built hello.exe ; hello.exe -> 10
cargo test -> 614 passed, 0 failed, 0 ignored
```

## Phase 54

```text
cargo test --test c_backend -> 7 passed
cargo test                  -> 615 passed, 0 failed, 0 ignored
```

## Phase 55

```text
turch native hello.turch -> Built hello.exe ; hello.exe -> 10
cargo test -> 616 passed, 0 failed, 0 ignored
```

## Phase 56

```text
cargo test -> 617 passed, 0 failed, 0 ignored
```
