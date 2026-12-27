//! VM/interpreter semantic consistency regressions.
//!
//! The two loop-variable cases were confirmed divergences and are now active
//! regressions after Core's fix (the VM keeps its counter separately).

use turch::{run_source, run_vm_source};

fn outputs(source: &str) -> (String, String) {
    let mut interpreted = Vec::new();
    run_source(source, &mut interpreted).expect("interpreter should accept the program");
    let mut vm = Vec::new();
    run_vm_source(source, &mut vm).expect("VM should accept the scalar program");
    (
        String::from_utf8(interpreted).unwrap(),
        String::from_utf8(vm).unwrap(),
    )
}

#[test]
fn vm_for_loop_variable_assignment_matches_interpreter() {
    let source = "for i in 0..2 {\n    print(i)\n    i = 99\n}\n";
    let (interpreted, vm) = outputs(source);
    assert_eq!(interpreted, "0\n1\n");
    assert_eq!(vm, interpreted);
}

#[test]
fn vm_for_loop_variable_increment_matches_interpreter() {
    let source = "for i in 0..4 {\n    print(i)\n    i = i + 1\n}\n";
    let (interpreted, vm) = outputs(source);
    assert_eq!(interpreted, "0\n1\n2\n3\n");
    assert_eq!(vm, interpreted);
}

#[test]
fn vm_matches_interpreter_for_ordinary_control_flow() {
    for source in [
        "for i in -3..2 {\n    print(i)\n}\n",
        "let t = 0\nfor i in 0..10 {\n    if i % 2 == 0 { continue }\n    t = t + i\n}\nprint(t)\n",
        "let i = 0\nwhile i < 5 {\n    i = i + 1\n    if i == 3 { break }\n}\nprint(i)\n",
        "fn f(n: Int) -> Int {\n    for i in 0..n {\n        if i == 2 { return i }\n    }\n    return -1\n}\nprint(f(5))\n",
    ] {
        let (interpreted, vm) = outputs(source);
        assert_eq!(vm, interpreted, "source: {source}");
    }
}
