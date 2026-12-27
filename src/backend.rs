//! Backend interfaces and capability reporting.
//!
//! The interpreter and the bytecode VM share one execution entry point
//! ([`Engine`] + [`run_engine`]), and every backend declares its capabilities
//! in one table ([`backends`]). The table is the single source of truth for
//! `turch backends`, the documentation, and the tests - so a capability claim
//! cannot drift silently from the implementation.

use std::io::Write;

use crate::diagnostics::Diagnostic;

/// Execution engine that can run a checked TURCH program.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Engine {
    Interpreter,
    Vm,
}

impl Engine {
    pub fn name(self) -> &'static str {
        match self {
            Engine::Interpreter => "interpreter",
            Engine::Vm => "vm",
        }
    }
}

/// Shared execution interface for the engines that can run programs.
pub fn run_engine<W: Write>(
    engine: Engine,
    source: &str,
    output: &mut W,
) -> Result<(), Vec<Diagnostic>> {
    match engine {
        Engine::Interpreter => crate::run_source(source, output),
        Engine::Vm => crate::run_vm_source(source, output),
    }
}

/// Support level of a feature in a backend.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Support {
    Yes,
    Partial,
    No,
}

impl Support {
    pub fn label(self) -> &'static str {
        match self {
            Support::Yes => "yes",
            Support::Partial => "partial",
            Support::No => "no",
        }
    }
}

/// Maturity of a backend.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BackendStatus {
    /// Shipped and validated by the full suite.
    Implemented,
    /// Works for a documented subset.
    Experimental,
    /// Emits an artifact but is not a supported backend.
    Research,
}

impl BackendStatus {
    pub fn label(self) -> &'static str {
        match self {
            BackendStatus::Implemented => "implemented",
            BackendStatus::Experimental => "experimental",
            BackendStatus::Research => "research",
        }
    }
}

/// Capabilities of one backend.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BackendCapabilities {
    pub name: &'static str,
    pub status: BackendStatus,
    /// Whether `turch` can execute a program through this backend.
    pub executable: bool,
    /// `(feature, support)` pairs, in a stable order.
    pub features: Vec<(&'static str, Support)>,
}

impl BackendCapabilities {
    pub fn support(&self, feature: &str) -> Option<Support> {
        self.features
            .iter()
            .find(|(name, _)| *name == feature)
            .map(|(_, support)| *support)
    }
}

/// Features reported for every backend, in display order.
pub const FEATURES: &[&str] = &[
    "scalars",
    "functions",
    "closures",
    "structures",
    "collections",
    "enums_match",
    "result_option",
    "traits",
    "modules_stdlib",
    "host_bridge",
];

fn capabilities(
    name: &'static str,
    status: BackendStatus,
    executable: bool,
    supported: &[&str],
    partial: &[&str],
) -> BackendCapabilities {
    BackendCapabilities {
        name,
        status,
        executable,
        features: FEATURES
            .iter()
            .map(|feature| {
                let support = if supported.contains(feature) {
                    Support::Yes
                } else if partial.contains(feature) {
                    Support::Partial
                } else {
                    Support::No
                };
                (*feature, support)
            })
            .collect(),
    }
}

/// All backends and their declared capabilities.
pub fn backends() -> Vec<BackendCapabilities> {
    vec![
        capabilities(
            "interpreter",
            BackendStatus::Implemented,
            true,
            FEATURES,
            &[],
        ),
        capabilities(
            "vm",
            BackendStatus::Experimental,
            true,
            &["scalars", "functions"],
            &[],
        ),
        capabilities(
            "ir",
            BackendStatus::Experimental,
            false,
            &["scalars", "functions"],
            &[],
        ),
        capabilities("c", BackendStatus::Research, false, &["scalars"], &[]),
        capabilities("wasm", BackendStatus::Research, false, &["scalars"], &[]),
        capabilities(
            "polyglot-js",
            BackendStatus::Implemented,
            true,
            &[
                "scalars",
                "functions",
                "closures",
                "structures",
                "collections",
                "enums_match",
                "result_option",
                "traits",
                "modules_stdlib",
                "host_bridge",
            ],
            &[],
        ),
        capabilities(
            "polyglot-python",
            BackendStatus::Implemented,
            true,
            &[
                "scalars",
                "functions",
                "closures",
                "structures",
                "collections",
                "enums_match",
                "result_option",
                "traits",
                "modules_stdlib",
                "host_bridge",
            ],
            &[],
        ),
    ]
}

/// Render the capability matrix as text.
pub fn render_matrix() -> String {
    let mut out = String::from("backend          status        exec  ");
    for feature in FEATURES {
        out.push_str(&format!("{feature} "));
    }
    out.push('\n');
    for backend in backends() {
        out.push_str(&format!(
            "{:<16} {:<13} {:<5} ",
            backend.name,
            backend.status.label(),
            if backend.executable { "yes" } else { "no" }
        ));
        for (_, support) in &backend.features {
            out.push_str(&format!("{} ", support.label()));
        }
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_backend_reports_every_feature() {
        for backend in backends() {
            for feature in FEATURES {
                assert!(
                    backend.support(feature).is_some(),
                    "{} is missing {feature}",
                    backend.name
                );
            }
        }
    }

    #[test]
    fn only_the_interpreter_claims_full_support() {
        let all = backends();
        for backend in &all {
            // The polyglot runtimes embed the interpreter, so they may claim
            // full language support (plus the host bridge).
            if backend.name == "interpreter" || backend.name.starts_with("polyglot-") {
                assert!(backend.features.iter().all(|(_, s)| *s == Support::Yes));
            } else {
                assert!(
                    backend.features.iter().any(|(_, s)| *s != Support::Yes),
                    "{} must not claim full language support",
                    backend.name
                );
            }
        }
    }

    #[test]
    fn executable_backends_really_run() {
        let source = "let x = 1\nprint(x + 1)\n";
        for backend in backends().into_iter().filter(|b| b.executable) {
            let engine = match backend.name {
                "interpreter" => Some(Engine::Interpreter),
                "vm" => Some(Engine::Vm),
                _ => None,
            };
            if let Some(engine) = engine {
                let mut output = Vec::new();
                run_engine(engine, source, &mut output)
                    .unwrap_or_else(|d| panic!("{} failed: {d:?}", backend.name));
                assert_eq!(String::from_utf8(output).unwrap(), "2\n");
            }
        }
    }

    #[test]
    fn matrix_renders_every_backend() {
        let matrix = render_matrix();
        for backend in backends() {
            assert!(matrix.contains(backend.name));
        }
    }
}
