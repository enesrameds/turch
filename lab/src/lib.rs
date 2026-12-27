//! Shared harness for the TURCH independent validation lab.
//!
//! The lab is a separate crate: nothing here is part of the production build.
//! All helpers are deterministic and bounded so a failure is reproducible and
//! a fuzz case can never hang the suite.

use std::panic::{catch_unwind, AssertUnwindSafe};

/// Deterministic 64-bit LCG (the same constants used by the project's existing
/// fuzz suites, so results are comparable).
#[derive(Clone, Debug)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(seed)
    }

    pub fn next(&mut self) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.0 >> 33) as usize
    }

    pub fn range(&mut self, low: usize, high: usize) -> usize {
        debug_assert!(low < high);
        low + self.next() % (high - low)
    }

    pub fn bool(&mut self) -> bool {
        self.next() % 2 == 0
    }

    pub fn pick<'a, T>(&mut self, values: &'a [T]) -> &'a T {
        &values[self.next() % values.len()]
    }
}

/// Result of running one program through an engine, with panics converted into
/// data so one bad input does not abort the whole fuzz run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Ok(String),
    Err(Vec<&'static str>),
    Panic(String),
}

impl Outcome {
    pub fn is_panic(&self) -> bool {
        matches!(self, Self::Panic(_))
    }

    pub fn codes(&self) -> Option<&[&'static str]> {
        match self {
            Self::Err(codes) => Some(codes),
            _ => None,
        }
    }
}

fn panic_message(payload: Box<dyn std::any::Any + Send>) -> String {
    if let Some(message) = payload.downcast_ref::<&str>() {
        (*message).to_owned()
    } else if let Some(message) = payload.downcast_ref::<String>() {
        message.clone()
    } else {
        "non-string panic payload".to_owned()
    }
}

/// Run a source string through the interpreter, catching panics.
pub fn interpret(source: &str) -> Outcome {
    let result = catch_unwind(AssertUnwindSafe(|| {
        let mut output = Vec::new();
        turch::run_source(source, &mut output).map(|()| {
            String::from_utf8(output).unwrap_or_else(|error| format!("<non-utf8 output: {error}>"))
        })
    }));
    match result {
        Ok(Ok(output)) => Outcome::Ok(output),
        Ok(Err(errors)) => Outcome::Err(errors.iter().map(|error| error.code).collect()),
        Err(payload) => Outcome::Panic(panic_message(payload)),
    }
}

/// Run a source string through the bytecode VM, catching panics.
pub fn run_vm(source: &str) -> Outcome {
    let result = catch_unwind(AssertUnwindSafe(|| {
        let mut output = Vec::new();
        turch::run_vm_source(source, &mut output).map(|()| {
            String::from_utf8(output).unwrap_or_else(|error| format!("<non-utf8 output: {error}>"))
        })
    }));
    match result {
        Ok(Ok(output)) => Outcome::Ok(output),
        Ok(Err(errors)) => Outcome::Err(errors.iter().map(|error| error.code).collect()),
        Err(payload) => Outcome::Panic(panic_message(payload)),
    }
}

/// Check a source string, catching panics.
pub fn check(source: &str) -> Outcome {
    let result = catch_unwind(AssertUnwindSafe(|| {
        turch::check_source(source).map(|()| String::new())
    }));
    match result {
        Ok(Ok(output)) => Outcome::Ok(output),
        Ok(Err(errors)) => Outcome::Err(errors.iter().map(|error| error.code).collect()),
        Err(payload) => Outcome::Panic(panic_message(payload)),
    }
}

/// Lex a source string, catching panics.
pub fn lex(source: &str) -> Outcome {
    let result = catch_unwind(AssertUnwindSafe(|| {
        turch::lexer::lex(source).map(|tokens| format!("{} tokens", tokens.len()))
    }));
    match result {
        Ok(Ok(output)) => Outcome::Ok(output),
        Ok(Err(errors)) => Outcome::Err(errors.iter().map(|error| error.code).collect()),
        Err(payload) => Outcome::Panic(panic_message(payload)),
    }
}

/// Parse a source string, catching panics.
pub fn parse(source: &str) -> Outcome {
    let result = catch_unwind(AssertUnwindSafe(|| {
        let tokens = turch::lexer::lex(source)?;
        turch::parser::parse(&tokens).map(|program| format!("{} items", program.items.len()))
    }));
    match result {
        Ok(Ok(output)) => Outcome::Ok(output),
        Ok(Err(errors)) => Outcome::Err(errors.iter().map(|error| error.code).collect()),
        Err(payload) => Outcome::Panic(panic_message(payload)),
    }
}

/// Run a closure on a thread with a large stack. Debug builds need this for the
/// documented 32-frame recursion limit and for deeply nested parser inputs.
pub fn with_large_stack<T: Send + 'static>(
    stack_size: usize,
    work: impl FnOnce() -> T + Send + 'static,
) -> T {
    std::thread::Builder::new()
        .stack_size(stack_size)
        .spawn(work)
        .expect("spawn large-stack thread")
        .join()
        .expect("large-stack thread panicked")
}
