use std::collections::{HashMap, HashSet};

use crate::ast::{BinaryOp, Block, Expr, Item, Pattern, Program, Stmt, TypeExpr, UnaryOp};
use crate::diagnostics::Diagnostic;
use crate::token::Span;
use crate::types::Type;

#[derive(Clone, Debug)]
struct FunctionSignature {
    type_params: Vec<String>,
    /// Type parameter bounds, e.g. `T` -> [`Show`, `Scale`].
    bounds: HashMap<String, Vec<String>>,
    params: Vec<(String, Type)>,
    return_type: Type,
}

/// A method declared by a trait (parameters after `self`).
#[derive(Clone, Debug)]
struct TraitMethodSignature {
    name: String,
    /// True when the declaration starts with `self` (a method, not an
    /// associated function).
    has_self: bool,
    params: Vec<(String, Type)>,
    return_type: Type,
    /// Default implementation, checked for every implementing structure.
    default_body: Option<crate::ast::Block>,
}

/// Maximum AST expression depth accepted by the checker. Parsing is also
/// depth-limited; this guard protects the checker, VM compiler, interpreter,
/// and recursive AST destruction from native stack exhaustion.
const MAX_EXPR_DEPTH: usize = 32;

pub fn check(program: &Program) -> Result<(), Vec<Diagnostic>> {
    let mut checker = Checker::default();
    // Built-in error value used by the `error` standard-library module.
    checker.structs.insert(
        "ErrorContext".to_owned(),
        HashMap::from([
            ("message".to_owned(), Type::String),
            ("cause".to_owned(), Type::String),
        ]),
    );
    checker.collect_declared_names(program);
    checker.collect_aliases(program);
    checker.collect_enums(program);
    // Traits before structures and functions: fields and signatures may
    // mention `dyn Trait`.
    checker.collect_traits(program);
    checker.collect_structs(program);
    checker.collect_functions(program);
    checker.collect_impls(program);
    // Standard-library aliases are global, including those flattened from
    // imported modules, and must exist before module bodies are checked.
    for import in &program.stdlib {
        checker.register_stdlib(import);
    }
    checker.collect_modules(program);
    checker.check_function_bodies(program);
    checker.check_top_level(program);

    let mut diagnostics = checker.diagnostics;
    diagnostics.sort_by_key(|diagnostic| diagnostic.span.map(|span| span.start).unwrap_or(0));
    diagnostics.dedup_by(|left, right| {
        left.code == right.code && left.span == right.span && left.message == right.message
    });
    if diagnostics.is_empty() {
        Ok(())
    } else {
        Err(diagnostics)
    }
}

#[derive(Default)]
struct Checker {
    functions: HashMap<String, FunctionSignature>,
    structs: HashMap<String, HashMap<String, Type>>,
    /// Enum name -> variant name -> payload types.
    enums: HashMap<String, HashMap<String, Vec<Type>>>,
    /// Structure name -> declared type parameter names.
    struct_params: HashMap<String, Vec<String>>,
    stdlib_aliases: HashMap<String, String>,
    diagnostics: Vec<Diagnostic>,
    scopes: Vec<HashMap<String, Type>>,
    current_return: Option<Type>,
    allow_try: bool,
    loop_depth: usize,
    expr_depth: usize,
    reported_deep_expr: bool,
    /// Type parameters in scope while resolving the current signature/body.
    type_params: Vec<String>,
    /// Bounds of the current function's type parameters (`T` -> [`Show`]).
    type_param_bounds: HashMap<String, Vec<String>>,
    /// Declared traits and their method signatures.
    traits: HashMap<String, Vec<TraitMethodSignature>>,
    /// Trait name -> associated type names.
    trait_associated: HashMap<String, Vec<String>>,
    /// Program-wide type aliases.
    type_aliases: HashMap<String, crate::ast::TypeExpr>,
    /// Structure names pre-registered before traits and enums are resolved
    /// (declaration order must not matter).
    declared_structures: HashSet<String>,
    /// Aliases currently being expanded (cycle detection).
    aliases_in_progress: HashSet<String>,
    /// Implemented `(trait, structure)` pairs.
    impls: HashSet<(String, String)>,
}

impl Checker {
    /// Register structure names before any type resolution so a trait
    /// signature or enum payload can name a structure declared later.
    fn collect_declared_names(&mut self, program: &Program) {
        for item in &program.items {
            if let Item::Struct(declaration) = item {
                self.declared_structures.insert(declaration.name.clone());
            }
        }
    }

    fn collect_aliases(&mut self, program: &Program) {
        for item in &program.items {
            let Item::TypeAlias(alias) = item else {
                continue;
            };
            if self.type_aliases.contains_key(&alias.name)
                || self.structs.contains_key(&alias.name)
                || self.enums.contains_key(&alias.name)
            {
                self.diagnostics.push(
                    Diagnostic::new(
                        "E0262",
                        format!("Duplicate type alias `{}`", alias.name),
                        Some(alias.name_span),
                    )
                    .with_help("Type names must be unique."),
                );
                continue;
            }
            self.type_aliases
                .insert(alias.name.clone(), alias.ty.clone());
        }
    }

    fn collect_structs(&mut self, program: &Program) {
        for item in &program.items {
            let Item::Struct(declaration) = item else {
                continue;
            };
            if self.structs.contains_key(&declaration.name)
                || self.enums.contains_key(&declaration.name)
                || self.traits.contains_key(&declaration.name)
            {
                self.diagnostics.push(
                    Diagnostic::new(
                        "E0220",
                        format!("Duplicate structure `{}`", declaration.name),
                        Some(declaration.name_span),
                    )
                    .with_help("Structure names must be unique."),
                );
                continue;
            }

            let mut fields = HashMap::new();
            let mut valid = true;
            // Duplicate type parameters are rejected here as on functions
            // (Lab finding LAB-LIVE-010).
            let mut type_param_names = HashSet::new();
            for param in &declaration.type_params {
                if !type_param_names.insert(param.name.clone()) {
                    self.diagnostics.push(
                        Diagnostic::new(
                            "E0209",
                            format!("Duplicate type parameter `{}`", param.name),
                            Some(param.span),
                        )
                        .with_help("Each type parameter must have a unique name."),
                    );
                    valid = false;
                }
            }
            self.type_params = declaration
                .type_params
                .iter()
                .map(|param| param.name.clone())
                .collect();
            for field in &declaration.fields {
                if fields.contains_key(&field.name) {
                    self.diagnostics.push(
                        Diagnostic::new(
                            "E0221",
                            format!("Duplicate field `{}`", field.name),
                            Some(field.name_span),
                        )
                        .with_help("Each field in a structure must have a unique name."),
                    );
                    valid = false;
                }
                match self.resolve_type(&field.ty) {
                    Some(Type::Void) => {
                        self.diagnostics.push(
                            Diagnostic::new(
                                "E0205",
                                format!("Field `{}` cannot have type `Void`", field.name),
                                Some(field.ty.span()),
                            )
                            .with_help("Fields must hold values."),
                        );
                        valid = false;
                    }
                    Some(ty) => {
                        fields.insert(field.name.clone(), ty);
                    }
                    None => valid = false,
                }
            }
            self.type_params.clear();
            if valid {
                self.struct_params.insert(
                    declaration.name.clone(),
                    declaration
                        .type_params
                        .iter()
                        .map(|param| param.name.clone())
                        .collect(),
                );
                self.structs.insert(declaration.name.clone(), fields);
            }
        }
    }

    fn collect_enums(&mut self, program: &Program) {
        for item in &program.items {
            let Item::Enum(declaration) = item else {
                continue;
            };
            if self.enums.contains_key(&declaration.name)
                || self.structs.contains_key(&declaration.name)
            {
                self.diagnostics.push(
                    Diagnostic::new(
                        "E0233",
                        format!("Duplicate type `{}`", declaration.name),
                        Some(declaration.name_span),
                    )
                    .with_help("Type names must be unique."),
                );
                continue;
            }
            let mut variants: HashMap<String, Vec<Type>> = HashMap::new();
            let mut valid = true;
            for variant in &declaration.variants {
                if variants.contains_key(&variant.name) {
                    self.diagnostics.push(Diagnostic::new(
                        "E0234",
                        format!("Duplicate enum variant `{}`", variant.name),
                        Some(variant.name_span),
                    ));
                    valid = false;
                    continue;
                }
                let mut payload = Vec::new();
                for ty in &variant.payload {
                    match self.resolve_type(ty) {
                        Some(ty) => payload.push(ty),
                        None => valid = false,
                    }
                }
                variants.insert(variant.name.clone(), payload);
            }
            if valid {
                self.enums.insert(declaration.name.clone(), variants);
            }
        }
    }

    fn register_stdlib(&mut self, import: &crate::ast::StdlibImport) {
        self.stdlib_aliases
            .insert(import.alias.clone(), import.name.clone());
        let prefix = format!("{}.", import.alias);
        let mut add = |name: &str, params: Vec<Type>, return_type: Type| {
            let params = params
                .into_iter()
                .enumerate()
                .map(|(index, ty)| (format!("arg{index}"), ty))
                .collect();
            self.functions.insert(
                format!("{prefix}{name}"),
                FunctionSignature {
                    type_params: Vec::new(),
                    bounds: HashMap::new(),
                    params,
                    return_type,
                },
            );
        };
        match import.name.as_str() {
            "math" => {
                add("abs", vec![Type::Int], Type::Int);
                add("sqrt", vec![Type::Int], Type::Int);
                add("min", vec![Type::Int, Type::Int], Type::Int);
                add("max", vec![Type::Int, Type::Int], Type::Int);
                add("pow", vec![Type::Int, Type::Int], Type::Int);
                add("clamp", vec![Type::Int, Type::Int, Type::Int], Type::Int);
                add("sign", vec![Type::Int], Type::Int);
                add("sqrt_float", vec![Type::Float], Type::Float);
                add("gcd", vec![Type::Int, Type::Int], Type::Int);
                add("lcm", vec![Type::Int, Type::Int], Type::Int);
                add("floor", vec![Type::Float], Type::Int);
                add("ceil", vec![Type::Float], Type::Int);
                add("round", vec![Type::Float], Type::Int);
            }
            "string" => {
                add("length", vec![Type::String], Type::Int);
                add("upper", vec![Type::String], Type::String);
                add("lower", vec![Type::String], Type::String);
                add("contains", vec![Type::String, Type::String], Type::Bool);
                add("trim", vec![Type::String], Type::String);
                add("starts_with", vec![Type::String, Type::String], Type::Bool);
                add("ends_with", vec![Type::String, Type::String], Type::Bool);
                add(
                    "replace",
                    vec![Type::String, Type::String, Type::String],
                    Type::String,
                );
                add(
                    "split",
                    vec![Type::String, Type::String],
                    Type::Array(Box::new(Type::String)),
                );
                add("index_of", vec![Type::String, Type::String], Type::Int);
                add(
                    "chars",
                    vec![Type::String],
                    Type::Array(Box::new(Type::String)),
                );
                add("char_at", vec![Type::String, Type::Int], Type::String);
                add("reverse", vec![Type::String], Type::String);
                add("repeat", vec![Type::String, Type::Int], Type::String);
                add(
                    "keys",
                    vec![Type::String],
                    Type::Result(
                        Box::new(Type::Array(Box::new(Type::String))),
                        Box::new(Type::String),
                    ),
                );
                add(
                    "array_length",
                    vec![Type::String],
                    Type::Result(Box::new(Type::Int), Box::new(Type::String)),
                );
                add(
                    "parse_int",
                    vec![Type::String],
                    Type::Result(Box::new(Type::Int), Box::new(Type::String)),
                );
            }
            "io" => {
                add(
                    "write_file",
                    vec![Type::String, Type::String],
                    Type::Result(Box::new(Type::Int), Box::new(Type::String)),
                );
                add(
                    "read_file",
                    vec![Type::String],
                    Type::Result(Box::new(Type::String), Box::new(Type::String)),
                );
            }
            "time" => {
                add("now", vec![], Type::Int);
                add("sleep", vec![Type::Int], Type::Void);
                add("elapsed_millis", vec![Type::Int], Type::Int);
                add("format_duration", vec![Type::Int], Type::String);
            }
            "system" => {
                add("platform", vec![], Type::String);
                add("args", vec![], Type::Array(Box::new(Type::String)));
            }
            "collections" => {
                // `len`, `contains`, and `reverse` are handled specially in the
                // call checker because they accept collections of any type.
                add(
                    "map_int",
                    vec![
                        Type::Array(Box::new(Type::Int)),
                        Type::Function(vec![Type::Int], Box::new(Type::Int)),
                    ],
                    Type::Array(Box::new(Type::Int)),
                );
                add(
                    "filter_int",
                    vec![
                        Type::Array(Box::new(Type::Int)),
                        Type::Function(vec![Type::Int], Box::new(Type::Bool)),
                    ],
                    Type::Array(Box::new(Type::Int)),
                );
                add(
                    "fold_int",
                    vec![
                        Type::Array(Box::new(Type::Int)),
                        Type::Int,
                        Type::Function(vec![Type::Int, Type::Int], Box::new(Type::Int)),
                    ],
                    Type::Int,
                );
                add("sum", vec![Type::Array(Box::new(Type::Int))], Type::Int);
                add(
                    "sort_int",
                    vec![Type::Array(Box::new(Type::Int))],
                    Type::Array(Box::new(Type::Int)),
                );
                add(
                    "index_of_int",
                    vec![Type::Array(Box::new(Type::Int)), Type::Int],
                    Type::Int,
                );
                add(
                    "join",
                    vec![Type::Array(Box::new(Type::String)), Type::String],
                    Type::String,
                );
            }
            "net" => {
                // Pure parsing helpers; no sockets are exposed.
                add(
                    "parse_url",
                    vec![Type::String],
                    Type::Result(
                        Box::new(Type::Tuple(vec![
                            Type::String,
                            Type::String,
                            Type::Int,
                            Type::String,
                        ])),
                        Box::new(Type::String),
                    ),
                );
                add(
                    "format_url",
                    vec![Type::String, Type::String, Type::Int, Type::String],
                    Type::Result(Box::new(Type::String), Box::new(Type::String)),
                );
            }
            "error" => {
                add(
                    "context",
                    vec![Type::String, Type::String],
                    Type::Struct("ErrorContext".to_owned()),
                );
                add(
                    "message",
                    vec![Type::Struct("ErrorContext".to_owned())],
                    Type::String,
                );
                add(
                    "cause",
                    vec![Type::Struct("ErrorContext".to_owned())],
                    Type::String,
                );
                add(
                    "render",
                    vec![Type::Struct("ErrorContext".to_owned())],
                    Type::String,
                );
            }
            "json" => {
                add("is_valid", vec![Type::String], Type::Bool);
                add(
                    "get",
                    vec![Type::String, Type::String],
                    Type::Result(Box::new(Type::String), Box::new(Type::String)),
                );
                add(
                    "at",
                    vec![Type::String, Type::Int],
                    Type::Result(Box::new(Type::String), Box::new(Type::String)),
                );
                add(
                    "keys",
                    vec![Type::String],
                    Type::Result(
                        Box::new(Type::Array(Box::new(Type::String))),
                        Box::new(Type::String),
                    ),
                );
                add(
                    "array_length",
                    vec![Type::String],
                    Type::Result(Box::new(Type::Int), Box::new(Type::String)),
                );
                add(
                    "parse_int",
                    vec![Type::String],
                    Type::Result(Box::new(Type::Int), Box::new(Type::String)),
                );
                add(
                    "parse_float",
                    vec![Type::String],
                    Type::Result(Box::new(Type::Float), Box::new(Type::String)),
                );
                add(
                    "parse_bool",
                    vec![Type::String],
                    Type::Result(Box::new(Type::Bool), Box::new(Type::String)),
                );
                add(
                    "parse_string",
                    vec![Type::String],
                    Type::Result(Box::new(Type::String), Box::new(Type::String)),
                );
            }
            "testing" => {
                add("assert", vec![Type::Bool], Type::Void);
                add("assert_eq", vec![Type::Int, Type::Int], Type::Void);
                add(
                    "assert_eq_str",
                    vec![Type::String, Type::String],
                    Type::Void,
                );
            }
            "path" => {
                add("join", vec![Type::String, Type::String], Type::String);
                add("file_name", vec![Type::String], Type::String);
                add("parent", vec![Type::String], Type::String);
                add("extension", vec![Type::String], Type::String);
                add("exists", vec![Type::String], Type::Bool);
            }
            _ => {}
        }
    }

    fn collect_traits(&mut self, program: &Program) {
        for item in &program.items {
            let Item::Trait(declaration) = item else {
                continue;
            };
            if self.traits.contains_key(&declaration.name)
                || self.structs.contains_key(&declaration.name)
                || self.enums.contains_key(&declaration.name)
            {
                self.diagnostics.push(
                    Diagnostic::new(
                        "E0252",
                        format!("Duplicate trait `{}`", declaration.name),
                        Some(declaration.name_span),
                    )
                    .with_help("Trait names must be unique."),
                );
                continue;
            }
            // `self` has type `Self` and associated types are in scope
            // inside a trait signature.
            self.type_params = vec!["Self".to_owned()];
            self.type_params
                .extend(declaration.associated.iter().map(|(name, _)| name.clone()));
            self.trait_associated.insert(
                declaration.name.clone(),
                declaration
                    .associated
                    .iter()
                    .map(|(name, _)| name.clone())
                    .collect(),
            );
            let mut methods: Vec<TraitMethodSignature> = Vec::new();
            for method in &declaration.methods {
                if methods.iter().any(|existing| existing.name == method.name) {
                    self.diagnostics.push(Diagnostic::new(
                        "E0252",
                        format!(
                            "Duplicate method `{}` in trait `{}`",
                            method.name, declaration.name
                        ),
                        Some(method.name_span),
                    ));
                    continue;
                }
                let mut params = Vec::new();
                for (index, param) in method.params.iter().enumerate() {
                    if index == 0 {
                        continue; // self
                    }
                    if let Some(ty) = self.resolve_type(&param.ty) {
                        params.push((param.name.clone(), ty));
                    }
                }
                if let Some(return_type) = self.resolve_type(&method.return_type) {
                    methods.push(TraitMethodSignature {
                        name: method.name.clone(),
                        has_self: method
                            .params
                            .first()
                            .map(|param| param.name == "self")
                            .unwrap_or(false),
                        params,
                        return_type,
                        default_body: method.body.clone(),
                    });
                }
            }
            self.type_params.clear();
            self.traits.insert(declaration.name.clone(), methods);
        }
    }

    fn collect_impls(&mut self, program: &Program) {
        for item in &program.items {
            let Item::Impl(declaration) = item else {
                continue;
            };
            // An inherent impl (`impl S { ... }`) has no trait to conform to.
            let inherent = declaration.trait_name.is_empty();
            let trait_methods = if inherent {
                Vec::new()
            } else {
                match self.traits.get(&declaration.trait_name).cloned() {
                    Some(methods) => methods,
                    None => {
                        self.diagnostics.push(
                            Diagnostic::new(
                                "E0246",
                                format!("Unknown trait `{}`", declaration.trait_name),
                                Some(declaration.trait_span),
                            )
                            .with_help("Declare the trait with `trait Name { ... }` first."),
                        );
                        continue;
                    }
                }
            };
            if !self.structs.contains_key(&declaration.struct_name) {
                self.diagnostics.push(
                    Diagnostic::new(
                        "E0247",
                        format!("Unknown structure `{}` in impl", declaration.struct_name),
                        Some(declaration.struct_span),
                    )
                    .with_help("Declare the structure with `struct Name { ... }` first."),
                );
                continue;
            }
            if !inherent
                && !self.impls.insert((
                    declaration.trait_name.clone(),
                    declaration.struct_name.clone(),
                ))
            {
                self.diagnostics.push(
                    Diagnostic::new(
                        "E0248",
                        format!(
                            "Duplicate implementation of `{}` for `{}`",
                            declaration.trait_name, declaration.struct_name
                        ),
                        Some(declaration.span),
                    )
                    .with_help("Each trait can be implemented once per structure."),
                );
                continue;
            }

            // Associated type bindings complete the substitution used to
            // check conformance: `Self` plus every declared associated type.
            let mut substitution = self_param(declaration);
            let associated_names = self
                .trait_associated
                .get(&declaration.trait_name)
                .cloned()
                .unwrap_or_default();
            let mut bound: HashSet<String> = HashSet::new();
            for (name, ty, span) in &declaration.associated {
                if !associated_names.contains(name) {
                    self.diagnostics.push(Diagnostic::new(
                        "E0260",
                        format!(
                            "`{name}` is not an associated type of `{}`",
                            declaration.trait_name
                        ),
                        Some(*span),
                    ));
                    continue;
                }
                if !bound.insert(name.clone()) {
                    self.diagnostics.push(Diagnostic::new(
                        "E0252",
                        format!("Duplicate associated type `{name}`"),
                        Some(*span),
                    ));
                    continue;
                }
                if let Some(resolved) = self.resolve_type(ty) {
                    substitution.insert(name.clone(), resolved);
                }
            }
            for name in &associated_names {
                if !bound.contains(name) {
                    self.diagnostics.push(
                        Diagnostic::new(
                            "E0259",
                            format!(
                                "Implementation of `{}` for `{}` is missing associated type `{name}`",
                                declaration.trait_name, declaration.struct_name
                            ),
                            Some(declaration.span),
                        )
                        .with_help("Bind every associated type, e.g. `type Item = Int`."),
                    );
                }
            }

            // Associated type names are in scope while impl method
            // signatures are resolved (LAB-LIVE-029); they are substituted
            // with their bindings below.
            self.type_params = bound.iter().cloned().collect();
            let mut implemented: Vec<(String, Type, Vec<Type>, Span)> = Vec::new();
            for method in &declaration.methods {
                let key = format!("{}.{}", declaration.struct_name, method.name);
                if !inherent {
                    if let Some(trait_method) = trait_methods
                        .iter()
                        .find(|candidate| candidate.name == method.name)
                    {
                        let impl_has_self = method
                            .params
                            .first()
                            .map(|param| param.name == "self")
                            .unwrap_or(false);
                        if trait_method.has_self && !impl_has_self {
                            self.diagnostics.push(
                                Diagnostic::new(
                                    "E0251",
                                    format!(
                                        "Method `{}` must take `self` as its first parameter",
                                        method.name
                                    ),
                                    Some(method.name_span),
                                )
                                .with_help(
                                    "The trait declares `self`; match it in the implementation.",
                                ),
                            );
                        }
                    }
                }
                if self.functions.contains_key(&key) {
                    self.diagnostics.push(
                        Diagnostic::new(
                            "E0252",
                            format!("Duplicate method `{}`", method.name),
                            Some(method.name_span),
                        )
                        .with_help("Each method can be implemented once per structure."),
                    );
                    continue;
                }
                let mut params = Vec::new();
                let mut valid = true;
                for param in &method.params {
                    match self.resolve_type(&param.ty) {
                        Some(ty) => {
                            params.push((param.name.clone(), substitute_type(&ty, &substitution)))
                        }
                        None => valid = false,
                    }
                }
                let return_type = match self.resolve_type(&method.return_type) {
                    Some(ty) => Some(substitute_type(&ty, &substitution)),
                    None => {
                        valid = false;
                        None
                    }
                };
                if let Some(return_type) = return_type {
                    // `self` is not part of the trait signature; an
                    // associated function has no self to skip.
                    let has_self = params
                        .first()
                        .map(|(name, _)| name == "self")
                        .unwrap_or(false);
                    let parameter_types: Vec<Type> = params
                        .iter()
                        .skip(if has_self { 1 } else { 0 })
                        .map(|(_, ty)| ty.clone())
                        .collect();
                    implemented.push((
                        method.name.clone(),
                        return_type.clone(),
                        parameter_types,
                        method.name_span,
                    ));
                    if valid {
                        self.functions.insert(
                            key,
                            FunctionSignature {
                                type_params: Vec::new(),
                                bounds: HashMap::new(),
                                params,
                                return_type,
                            },
                        );
                    }
                }
            }

            for trait_method in &trait_methods {
                let expected_return = substitute_type(&trait_method.return_type, &substitution);
                let expected_params: Vec<Type> = trait_method
                    .params
                    .iter()
                    .map(|(_, ty)| substitute_type(ty, &substitution))
                    .collect();
                match implemented
                    .iter()
                    .find(|(name, _, _, _)| *name == trait_method.name)
                {
                    None => {
                        if let Some(body) = &trait_method.default_body {
                            // A default method is registered and checked for
                            // this structure, exactly like a written impl.
                            let mut params = vec![(
                                "self".to_owned(),
                                Type::Struct(declaration.struct_name.clone()),
                            )];
                            params.extend(
                                expected_params
                                    .iter()
                                    .enumerate()
                                    .map(|(index, ty)| (format!("arg{index}"), ty.clone())),
                            );
                            let signature = FunctionSignature {
                                type_params: Vec::new(),
                                bounds: HashMap::new(),
                                params: params.clone(),
                                return_type: expected_return.clone(),
                            };
                            self.functions.insert(
                                format!("{}.{}", declaration.struct_name, trait_method.name),
                                signature.clone(),
                            );
                            let placeholder = || crate::ast::TypeExpr::Named {
                                name: "Void".to_owned(),
                                span: Span::new(0, 0),
                            };
                            let function = crate::ast::FunctionDecl {
                                name: trait_method.name.clone(),
                                name_span: Span::new(0, 0),
                                type_params: Vec::new(),
                                params: params
                                    .iter()
                                    .map(|(name, _)| crate::ast::Param {
                                        name: name.clone(),
                                        name_span: Span::new(0, 0),
                                        ty: placeholder(),
                                    })
                                    .collect(),
                                return_type: placeholder(),
                                body: body.clone(),
                                span: Span::new(0, 0),
                            };
                            self.check_one_body(&function, &signature);
                        } else {
                            self.diagnostics.push(
                                Diagnostic::new(
                                    "E0244",
                                    format!(
                                        "Implementation of `{}` for `{}` is missing method `{}`",
                                        declaration.trait_name,
                                        declaration.struct_name,
                                        trait_method.name
                                    ),
                                    Some(declaration.span),
                                )
                                .with_help("Implement every method declared by the trait."),
                            );
                        }
                    }
                    Some((_, return_type, params, span)) => {
                        if *return_type != expected_return || *params != expected_params {
                            self.diagnostics.push(
                                Diagnostic::new(
                                    "E0251",
                                    format!(
                                        "Method `{}` does not match the trait signature",
                                        trait_method.name
                                    ),
                                    Some(*span),
                                )
                                .with_help(format!(
                                    "The trait declares ({}) -> {expected_return}.",
                                    expected_params
                                        .iter()
                                        .map(|ty| ty.name())
                                        .collect::<Vec<_>>()
                                        .join(", ")
                                )),
                            );
                        }
                    }
                }
            }
            for (name, _, _, span) in &implemented {
                if inherent {
                    break;
                }
                if !trait_methods.iter().any(|method| method.name == *name) {
                    self.diagnostics.push(Diagnostic::new(
                        "E0245",
                        format!("Method `{name}` is not declared by the trait"),
                        Some(*span),
                    ));
                }
            }
        }
    }

    fn collect_modules(&mut self, program: &Program) {
        // Pass 1: collect each module's declarations and expose its functions
        // under the module alias. Import aliases are global in a TURCH program,
        // so nested imports are visible everywhere.
        let mut prepared = Vec::new();
        for module in &program.modules {
            let mut nested = Checker::default();
            for import in &module.program.stdlib {
                nested.register_stdlib(import);
            }
            nested.collect_enums(&module.program);
            nested.collect_structs(&module.program);
            nested.collect_functions(&module.program);
            nested.collect_traits(&module.program);
            nested.collect_impls(&module.program);
            for (name, signature) in &nested.functions {
                self.functions
                    .insert(format!("{}.{}", module.alias, name), signature.clone());
            }
            // Module structures are not exported by name, but their fields are
            // registered qualified so field access on a module value is still
            // type-checked.
            for (name, fields) in &nested.structs {
                self.structs
                    .insert(format!("{}.{}", module.alias, name), fields.clone());
            }
            prepared.push((nested, module));
        }

        // Pass 2: check bodies with every module function visible.
        for (mut nested, module) in prepared {
            let own = std::mem::take(&mut nested.functions);
            nested.functions = self.functions.clone();
            nested.functions.extend(own);
            nested.stdlib_aliases = self.stdlib_aliases.clone();
            nested.check_function_bodies(&module.program);
            nested.check_top_level(&module.program);

            for mut diagnostic in nested.diagnostics {
                let help = diagnostic.help.take();
                let notes = std::mem::take(&mut diagnostic.notes);
                // Keep the position: the span is relative to the module
                // source, so render it as line:column in the note instead of
                // dropping it (Lab finding LAB-LIVE-007).
                let location = diagnostic.span.map(|span| {
                    let (line, column) =
                        crate::polyglot::source_map::line_column(&module.source, span.start);
                    format!(":{line}:{column}")
                });
                let mut merged = Diagnostic::new(diagnostic.code, diagnostic.message, None)
                    .with_note(format!(
                        "in module `{}` ({}){}",
                        module.alias,
                        module.path,
                        location.unwrap_or_default()
                    ));
                if let Some(help) = help {
                    merged = merged.with_help(help);
                }
                for note in notes {
                    merged = merged.with_note(note);
                }
                self.diagnostics.push(merged);
            }
        }
    }

    fn collect_functions(&mut self, program: &Program) {
        for item in &program.items {
            let Item::Function(function) = item else {
                continue;
            };

            if function.name == "print" {
                self.diagnostics.push(
                    Diagnostic::new(
                        "E0210",
                        "`print` is a built-in function and cannot be redeclared",
                        Some(function.name_span),
                    )
                    .with_help("Choose another function name."),
                );
                continue;
            }

            let mut parameter_names = HashMap::new();
            let mut params = Vec::new();
            let mut valid = true;

            let mut type_param_names = HashSet::new();
            for param in &function.type_params {
                if !type_param_names.insert(param.name.clone()) {
                    self.diagnostics.push(
                        Diagnostic::new(
                            "E0209",
                            format!("Duplicate type parameter `{}`", param.name),
                            Some(param.span),
                        )
                        .with_help("Each type parameter must have a unique name."),
                    );
                    valid = false;
                }
            }

            // Type parameters are in scope while resolving this signature.
            self.type_params = function
                .type_params
                .iter()
                .map(|param| param.name.clone())
                .collect();
            let type_params = self.type_params.clone();
            let bounds: HashMap<String, Vec<String>> = function
                .type_params
                .iter()
                .filter(|param| !param.bounds.is_empty())
                .map(|param| (param.name.clone(), param.bounds.clone()))
                .collect();

            for param in &function.params {
                if parameter_names.insert(param.name.clone(), ()).is_some() {
                    self.diagnostics.push(
                        Diagnostic::new(
                            "E0209",
                            format!("Duplicate parameter `{}`", param.name),
                            Some(param.name_span),
                        )
                        .with_help("Each parameter must have a unique name."),
                    );
                    valid = false;
                }
                if is_reserved_builtin(&param.name) {
                    self.diagnostics.push(
                        Diagnostic::new(
                            "E0207",
                            format!("`{}` is a reserved built-in name", param.name),
                            Some(param.name_span),
                        )
                        .with_help("Choose another parameter name."),
                    );
                    valid = false;
                }

                match self.resolve_type(&param.ty) {
                    Some(Type::Void) => {
                        self.diagnostics.push(
                            Diagnostic::new(
                                "E0205",
                                "`Void` is not a valid parameter type",
                                Some(param.ty.span()),
                            )
                            .with_help("Parameters must hold a value. Return `Void` only when a function returns nothing."),
                        );
                        valid = false;
                    }
                    Some(ty) => params.push((param.name.clone(), ty)),
                    None => valid = false,
                }
            }

            let return_type = match self.resolve_type(&function.return_type) {
                Some(ty) => Some(ty),
                None => {
                    valid = false;
                    None
                }
            };

            if self.functions.contains_key(&function.name) {
                self.diagnostics.push(
                    Diagnostic::new(
                        "E0207",
                        format!("Duplicate function `{}`", function.name),
                        Some(function.name_span),
                    )
                    .with_help("Function names must be unique in a TURCH program."),
                );
                continue;
            }

            if valid {
                if let Some(return_type) = return_type {
                    self.functions.insert(
                        function.name.clone(),
                        FunctionSignature {
                            type_params,
                            bounds,
                            params,
                            return_type,
                        },
                    );
                }
            }
            self.type_params.clear();
        }
    }

    fn check_function_bodies(&mut self, program: &Program) {
        for item in &program.items {
            match item {
                Item::Function(function) => {
                    if let Some(signature) = self.functions.get(&function.name).cloned() {
                        self.check_one_body(function, &signature);
                    }
                }
                Item::Impl(declaration) => {
                    for method in &declaration.methods {
                        let key = format!("{}.{}", declaration.struct_name, method.name);
                        if let Some(signature) = self.functions.get(&key).cloned() {
                            self.check_one_body(method, &signature);
                        }
                    }
                }
                _ => {}
            }
        }
    }

    fn check_one_body(
        &mut self,
        function: &crate::ast::FunctionDecl,
        signature: &FunctionSignature,
    ) {
        self.scopes = vec![HashMap::new()];
        self.current_return = Some(signature.return_type.clone());
        self.loop_depth = 0;
        self.type_params = signature.type_params.clone();
        self.type_param_bounds = signature.bounds.clone();

        for (name, ty) in &signature.params {
            self.scopes[0].insert(name.clone(), ty.clone());
        }

        for statement in &function.body.statements {
            self.check_stmt(statement);
        }

        if signature.return_type != Type::Void && !block_guarantees_return(&function.body) {
            self.diagnostics.push(
                Diagnostic::new(
                    "E0213",
                    format!(
                        "Function `{}` may finish without returning a `{}` value",
                        function.name, signature.return_type
                    ),
                    Some(function.name_span),
                )
                .with_help(
                    "Make every path end in a `return` with the declared return type. Loops do not guarantee a return.",
                ),
            );
        }

        self.current_return = None;
        self.type_params.clear();
        self.type_param_bounds.clear();
        self.scopes.clear();
    }

    fn check_top_level(&mut self, program: &Program) {
        self.scopes = vec![HashMap::new()];
        self.current_return = None;
        self.loop_depth = 0;
        for item in &program.items {
            if let Item::Statement(statement) = item {
                self.check_stmt(statement);
            }
        }
        self.scopes.clear();
    }

    fn check_stmt(&mut self, statement: &Stmt) {
        match statement {
            Stmt::Let {
                name,
                name_span,
                ty,
                value,
                ..
            } => {
                let annotated = ty.as_ref().and_then(|ty| self.resolve_type(ty));
                let empty_collection = matches!(
                    (value, &annotated),
                    (Expr::Array { elements, .. }, Some(Type::Array(_))) if elements.is_empty()
                ) || matches!(
                    (value, &annotated),
                    (Expr::Map { entries, .. }, Some(Type::Map(..))) if entries.is_empty()
                ) || matches!(
                    (value, &annotated),
                    (Expr::Tuple { elements, .. }, Some(Type::Tuple(_))) if elements.is_empty()
                );
                self.allow_try = matches!(value, Expr::Try { .. });
                let inferred = if empty_collection {
                    annotated.clone()
                } else if let Some(expected) = &annotated {
                    self.check_expr_with_expected(value, expected)
                } else {
                    self.check_expr(value)
                };
                self.allow_try = false;

                let binding_type = match (annotated, inferred) {
                    (Some(expected), Some(found)) => {
                        if !self.types_compatible(&expected, &found) {
                            self.diagnostics.push(
                                Diagnostic::new(
                                    "E0202",
                                    format!(
                                        "Type mismatch for `{name}`: expected `{expected}`, found `{found}`"
                                    ),
                                    Some(value.span()),
                                )
                                .with_help(
                                    "The annotated type must match the initial value exactly. TURCH does not implicitly convert between types.",
                                ),
                            );
                        }
                        Some(expected)
                    }
                    (Some(expected), None) => Some(expected),
                    (None, Some(found)) => Some(found),
                    (None, None) => None,
                };

                if let Some(binding_type) = binding_type {
                    if is_reserved_builtin(name) {
                        self.diagnostics.push(
                            Diagnostic::new(
                                "E0207",
                                format!("`{name}` is a reserved built-in name"),
                                Some(*name_span),
                            )
                            .with_help("Choose another variable name."),
                        );
                        return;
                    }
                    if binding_type == Type::Void {
                        self.diagnostics.push(
                            Diagnostic::new(
                                "E0205",
                                format!("Variable `{name}` cannot hold a `Void` value"),
                                Some(value.span()),
                            )
                            .with_help(
                                "`print` and `Void` functions do not produce a value to store.",
                            ),
                        );
                        return;
                    }
                    if self.scopes.last().unwrap().contains_key(name) {
                        self.diagnostics.push(
                            Diagnostic::new(
                                "E0208",
                                format!("Duplicate variable `{name}` in this scope"),
                                Some(*name_span),
                            )
                            .with_help(
                                "Choose another name, or assign to the existing variable instead.",
                            ),
                        );
                    } else {
                        self.scopes
                            .last_mut()
                            .unwrap()
                            .insert(name.clone(), binding_type);
                    }
                }
            }
            Stmt::Assign {
                name,
                name_span,
                value,
                ..
            } => {
                let Some(existing_type) = self.lookup_variable(name) else {
                    self.diagnostics.push(
                        Diagnostic::new(
                            "E0201",
                            format!("Undefined variable `{name}`"),
                            Some(*name_span),
                        )
                        .with_help("Declare the variable with `let` before assigning to it."),
                    );
                    self.check_expr(value);
                    return;
                };

                self.allow_try = matches!(value, Expr::Try { .. });
                let found = self.check_expr(value);
                self.allow_try = false;
                if let Some(found) = found {
                    if found == Type::Void {
                        self.diagnostics.push(
                            Diagnostic::new(
                                "E0205",
                                "Cannot assign a `Void` value",
                                Some(value.span()),
                            )
                            .with_help("The assignment's right-hand side must produce a value."),
                        );
                    } else if found != existing_type {
                        self.diagnostics.push(
                            Diagnostic::new(
                                "E0206",
                                format!(
                                    "Cannot assign `{found}` to `{name}`, which has type `{existing_type}`"
                                ),
                                Some(value.span()),
                            )
                            .with_help("A variable's type is fixed when it is declared."),
                        );
                    }
                }
            }
            Stmt::If {
                condition,
                then_block,
                else_block,
                ..
            } => {
                self.check_condition(condition, "if condition");
                self.check_block(then_block);
                if let Some(else_block) = else_block {
                    self.check_block(else_block);
                }
            }
            Stmt::While {
                condition, body, ..
            } => {
                self.check_condition(condition, "while condition");
                self.loop_depth += 1;
                self.check_block(body);
                self.loop_depth -= 1;
            }
            Stmt::For {
                variable,
                variable_span: _,
                start,
                end,
                body,
                ..
            } => {
                if let Some(ty) = self.check_expr(start) {
                    if ty != Type::Int {
                        self.diagnostics.push(
                            Diagnostic::new(
                                "E0216",
                                format!("For-loop start bound must be `Int`, found `{ty}`"),
                                Some(start.span()),
                            )
                            .with_help("Ranges in TURCH are integer ranges, such as `1..10`."),
                        );
                    }
                }
                if let Some(ty) = self.check_expr(end) {
                    if ty != Type::Int {
                        self.diagnostics.push(
                            Diagnostic::new(
                                "E0216",
                                format!("For-loop end bound must be `Int`, found `{ty}`"),
                                Some(end.span()),
                            )
                            .with_help("Ranges in TURCH are integer ranges, such as `1..10`."),
                        );
                    }
                }

                self.scopes.push(HashMap::new());
                self.scopes
                    .last_mut()
                    .unwrap()
                    .insert(variable.clone(), Type::Int);
                self.loop_depth += 1;
                for statement in &body.statements {
                    self.check_stmt(statement);
                }
                self.loop_depth -= 1;
                self.scopes.pop();
            }
            Stmt::ForEach {
                variable,
                iterable,
                body,
                span,
                ..
            } => {
                let element_type = match self.check_expr(iterable) {
                    Some(Type::Array(element)) => *element,
                    Some(Type::Map(key, _)) => *key,
                    Some(Type::Tuple(elements)) => {
                        let first = elements.first().cloned().unwrap_or(Type::Void);
                        if elements.iter().any(|element| *element != first) {
                            self.diagnostics.push(
                                Diagnostic::new(
                                    "E0216",
                                    "Cannot iterate over a tuple with mixed element types",
                                    Some(iterable.span()),
                                )
                                .with_help(
                                    "Use an array, a map, or a tuple whose elements share one type.",
                                ),
                            );
                            Type::Void
                        } else {
                            first
                        }
                    }
                    Some(other) => {
                        self.diagnostics.push(
                            Diagnostic::new(
                                "E0216",
                                format!("Cannot iterate over `{other}`"),
                                Some(iterable.span()),
                            )
                            .with_help(
                                "`for name in value` iterates arrays (elements) and maps (keys).",
                            ),
                        );
                        Type::Void
                    }
                    None => Type::Void,
                };
                let _ = span;
                self.scopes.push(HashMap::new());
                self.scopes
                    .last_mut()
                    .unwrap()
                    .insert(variable.clone(), element_type);
                self.loop_depth += 1;
                for statement in &body.statements {
                    self.check_stmt(statement);
                }
                self.loop_depth -= 1;
                self.scopes.pop();
            }
            Stmt::Return { value, span } => {
                let Some(expected) = self.current_return.clone() else {
                    self.diagnostics.push(
                        Diagnostic::new(
                            "E0211",
                            "`return` is only valid inside a function",
                            Some(*span),
                        )
                        .with_help("Move this statement into a function, or remove it."),
                    );
                    if let Some(value) = value {
                        self.check_expr(value);
                    }
                    return;
                };

                match value {
                    Some(expr) => {
                        self.allow_try = matches!(expr, Expr::Try { .. });
                        let found = self.check_expr(expr);
                        self.allow_try = false;
                        if let Some(found) = found {
                            if expected == Type::Void {
                                self.diagnostics.push(
                                    Diagnostic::new(
                                        "E0202",
                                        "A `Void` function cannot return a value",
                                        Some(expr.span()),
                                    )
                                    .with_help("Remove the returned value, or change the function's return type."),
                                );
                            } else if found == Type::Void {
                                self.diagnostics.push(
                                    Diagnostic::new(
                                        "E0205",
                                        "Cannot return a `Void` value",
                                        Some(expr.span()),
                                    )
                                    .with_help("The returned expression must produce a value."),
                                );
                            } else if found != expected {
                                self.diagnostics.push(
                                    Diagnostic::new(
                                        "E0202",
                                        format!(
                                            "Return type mismatch: expected `{expected}`, found `{found}`"
                                        ),
                                        Some(expr.span()),
                                    )
                                    .with_help("The returned value must match the declared return type exactly."),
                                );
                            }
                        }
                    }
                    None => {
                        if expected != Type::Void {
                            self.diagnostics.push(
                                Diagnostic::new(
                                    "E0212",
                                    format!("Function must return a `{expected}` value"),
                                    Some(*span),
                                )
                                .with_help("Add a value after `return`, or change the return type to `Void`."),
                            );
                        }
                    }
                }
            }
            Stmt::Break { span } => {
                if self.loop_depth == 0 {
                    self.diagnostics.push(
                        Diagnostic::new(
                            "E0217",
                            "`break` is only valid inside a loop",
                            Some(*span),
                        )
                        .with_help("Move this statement into a `for` or `while` loop."),
                    );
                }
            }
            Stmt::Continue { span } => {
                if self.loop_depth == 0 {
                    self.diagnostics.push(
                        Diagnostic::new(
                            "E0218",
                            "`continue` is only valid inside a loop",
                            Some(*span),
                        )
                        .with_help("Move this statement into a `for` or `while` loop."),
                    );
                }
            }
            Stmt::Expr { expr, .. } => {
                self.check_expr(expr);
            }
        }
    }

    fn check_block(&mut self, block: &Block) {
        self.scopes.push(HashMap::new());
        for statement in &block.statements {
            self.check_stmt(statement);
        }
        self.scopes.pop();
    }

    fn check_condition(&mut self, condition: &Expr, description: &str) {
        if let Some(ty) = self.check_expr(condition) {
            if ty != Type::Bool {
                self.diagnostics.push(
                    Diagnostic::new(
                        "E0215",
                        format!("{description} must be `Bool`, found `{ty}`"),
                        Some(condition.span()),
                    )
                    .with_help("Use a comparison such as `age >= 18`, or a boolean variable."),
                );
            }
        }
    }

    /// Check a method call on a trait object (`dyn Trait`).
    fn check_trait_object_method(
        &mut self,
        trait_name: &str,
        method: &str,
        span: Span,
        args: &[Expr],
    ) -> Option<Type> {
        let Some(methods) = self.traits.get(trait_name).cloned() else {
            self.diagnostics.push(Diagnostic::new(
                "E0246",
                format!("Unknown trait `{trait_name}`"),
                Some(span),
            ));
            return Some(Type::Void);
        };
        let Some(signature) = methods.iter().find(|candidate| candidate.name == method) else {
            self.diagnostics.push(Diagnostic::new(
                "E0250",
                format!("Trait `{trait_name}` has no method `{method}`"),
                Some(span),
            ));
            return Some(Type::Void);
        };
        if !signature.has_self {
            self.diagnostics.push(Diagnostic::new(
                "E0249",
                format!("`{method}` is an associated function; call it as `Type.{method}()`"),
                Some(span),
            ));
            return Some(Type::Void);
        }
        if type_mentions_self(&signature.return_type) {
            self.diagnostics.push(Diagnostic::new(
                "E0259",
                format!("`{method}` returns `Self`, which a trait object cannot promise"),
                Some(span),
            ));
            return Some(Type::Void);
        }
        if args.len() != signature.params.len() {
            self.diagnostics.push(Diagnostic::new(
                "E0204",
                format!(
                    "`{method}` expects {} argument(s), but {} provided",
                    signature.params.len(),
                    args.len()
                ),
                Some(span),
            ));
        }
        for (index, arg) in args.iter().enumerate() {
            let expected = signature.params.get(index).map(|(_, ty)| ty.clone());
            let found = match &expected {
                Some(expected) => self.check_expr_with_expected(arg, expected),
                None => self.check_expr(arg),
            };
            if let (Some(found), Some(expected)) = (found, expected) {
                if !self.types_compatible(&expected, &found) {
                    self.diagnostics.push(Diagnostic::new(
                        "E0202",
                        format!(
                            "Argument {index} of `{method}` expects `{expected}`, found `{found}`"
                        ),
                        Some(arg.span()),
                    ));
                }
            }
        }
        Some(signature.return_type.clone())
    }

    /// Exact type equality, except that a structure implementing a trait
    /// can be used where a trait object is expected.
    fn types_compatible(&self, expected: &Type, found: &Type) -> bool {
        if expected == found {
            return true;
        }
        match expected {
            Type::TraitObject(trait_name) => {
                let struct_name = match found {
                    Type::Struct(name) | Type::Instance(name, _) => name,
                    _ => return false,
                };
                self.impls
                    .contains(&(trait_name.clone(), struct_name.clone()))
            }
            _ => false,
        }
    }

    fn check_expr(&mut self, expr: &Expr) -> Option<Type> {
        if self.expr_depth >= MAX_EXPR_DEPTH {
            if !self.reported_deep_expr {
                self.reported_deep_expr = true;
                self.diagnostics.push(
                    Diagnostic::new(
                        "E0239",
                        format!("Expression nesting exceeds the checker limit of {MAX_EXPR_DEPTH} levels"),
                        Some(expr.span()),
                    )
                    .with_help("Break the expression into smaller `let` bindings."),
                );
            }
            return None;
        }
        self.expr_depth += 1;
        let result = self.check_expr_inner(expr);
        self.expr_depth -= 1;
        result
    }

    /// Check `expr`, letting `Ok(...)`/`Err(...)` infer their types from the
    /// expected `Result` type. Without an expected context they would be
    /// `E0237` ("requires a `Result` return type").
    fn check_expr_with_expected(&mut self, expr: &Expr, expected: &Type) -> Option<Type> {
        if let (Expr::Array { elements, .. }, Type::Array(element)) = (expr, expected) {
            for item in elements {
                if let Some(found) = self.check_expr_with_expected(item, element) {
                    if !self.types_compatible(element, &found) {
                        self.diagnostics.push(Diagnostic::new(
                            "E0202",
                            format!("Array element expects `{element}`, found `{found}`"),
                            Some(item.span()),
                        ));
                    }
                }
            }
            return Some(expected.clone());
        }
        if let (Expr::Var { name, .. }, Type::Option(_)) = (expr, expected) {
            if name == "None" {
                return Some(expected.clone());
            }
        }
        if let Expr::Call {
            name,
            name_span,
            args,
            ..
        } = expr
        {
            if let Type::Option(inner) = expected {
                if name == "None" && args.is_empty() {
                    return Some(expected.clone());
                }
                if name == "Some" && args.len() == 1 {
                    if let Some(found) = args.first().and_then(|arg| self.check_expr(arg)) {
                        if found != **inner {
                            self.diagnostics.push(Diagnostic::new(
                                "E0202",
                                format!("`Some` expects `{inner}`, found `{found}`"),
                                Some(args[0].span()),
                            ));
                        }
                    }
                    return Some(expected.clone());
                }
            }
            if let Type::Result(ok, error) = expected {
                if (name == "Ok" || name == "Err") && !contains_type_param(expected) {
                    if args.len() != 1 {
                        self.diagnostics.push(Diagnostic::new(
                            "E0204",
                            format!("`{name}` expects 1 argument"),
                            Some(*name_span),
                        ));
                    }
                    let target = if name == "Ok" {
                        (**ok).clone()
                    } else {
                        (**error).clone()
                    };
                    if let Some(inner) = args.first() {
                        if let Some(found) = self.check_expr(inner) {
                            if found != target {
                                self.diagnostics.push(Diagnostic::new(
                                    "E0202",
                                    format!("`{name}` expects `{target}`, found `{found}`"),
                                    Some(inner.span()),
                                ));
                            }
                        }
                    }
                    return Some(expected.clone());
                }
            }
        }
        self.check_expr(expr)
    }

    /// Check `receiver.method(args)` where `receiver` has type parameter
    /// `param` and a trait bound. Returns `None` (after reporting) when the
    /// parameter has no bound or the trait is unknown.
    /// Type-check a nested pattern against a payload type, adding bindings to
    /// `scope`. Handles bindings, wildcards, and nested enum/Result patterns.
    /// Check `match` on a structure value with `Struct { field, ... }`
    /// patterns. A pattern may name a subset of the fields.
    fn check_struct_match(
        &mut self,
        name: &str,
        arms: &[crate::ast::MatchArm],
        _span: Span,
    ) -> Option<Type> {
        let Some(fields) = self.structs.get(name).cloned() else {
            self.diagnostics.push(Diagnostic::new(
                "E0226",
                format!("Unknown structure `{name}`"),
                None,
            ));
            return None;
        };
        let mut exhaustive = false;
        let mut result_type = None;
        for arm in arms {
            let mut scope = HashMap::new();
            let mut irrefutable = true;
            match &arm.pattern {
                Pattern::Wildcard => {}
                Pattern::Binding(binding) => {
                    scope.insert(binding.clone(), Type::Struct(name.to_owned()));
                }
                Pattern::Struct {
                    name: pattern_name,
                    fields: pattern_fields,
                } => {
                    if pattern_name != name {
                        self.diagnostics.push(Diagnostic::new(
                            "E0226",
                            format!("Cannot destructure `{pattern_name}` as `{name}`"),
                            Some(arm.pattern_span),
                        ));
                        continue;
                    }
                    let mut seen = HashSet::new();
                    for (field, pattern) in pattern_fields {
                        let Some(ty) = fields.get(field) else {
                            self.diagnostics.push(Diagnostic::new(
                                "E0224",
                                format!("Structure `{name}` has no field `{field}`"),
                                Some(arm.pattern_span),
                            ));
                            continue;
                        };
                        if !seen.insert(field.clone()) {
                            self.diagnostics.push(Diagnostic::new(
                                "E0221",
                                format!("Duplicate field `{field}` in pattern"),
                                Some(arm.pattern_span),
                            ));
                        }
                        if !pattern_is_irrefutable(pattern, &self.enums) {
                            irrefutable = false;
                        }
                        self.check_nested_pattern(pattern, ty, &mut scope);
                    }
                }
                _ => {
                    self.diagnostics.push(Diagnostic::new(
                        "E0236",
                        format!("`{name}` requires a structure pattern"),
                        Some(arm.pattern_span),
                    ));
                    continue;
                }
            }
            if arm.guard.is_none() && irrefutable {
                exhaustive = true;
            }
            self.check_arm_with_scope(arm, scope, &mut result_type);
        }
        if !exhaustive {
            self.diagnostics.push(
                Diagnostic::new("E0231", format!("Non-exhaustive match on `{name}`"), None)
                    .with_help("Add a final `_` arm or a pattern covering every case."),
            );
        }
        Some(result_type.unwrap_or(Type::Void))
    }

    fn check_tuple_match(
        &mut self,
        types: &[Type],
        arms: &[crate::ast::MatchArm],
        _span: Span,
    ) -> Option<Type> {
        let mut exhaustive = false;
        let mut result_type = None;
        for arm in arms {
            let mut scope = HashMap::new();
            let mut irrefutable = true;
            match &arm.pattern {
                Pattern::Wildcard => {}
                Pattern::Binding(binding) => {
                    scope.insert(binding.clone(), Type::Tuple(types.to_vec()));
                }
                Pattern::Tuple(elements) => {
                    if elements.len() != types.len() {
                        self.diagnostics.push(Diagnostic::new(
                            "E0204",
                            format!(
                                "Tuple pattern has {} element(s), but the tuple has {}",
                                elements.len(),
                                types.len()
                            ),
                            Some(arm.pattern_span),
                        ));
                    }
                    for (pattern, ty) in elements.iter().zip(types.iter()) {
                        if !pattern_is_irrefutable(pattern, &self.enums) {
                            irrefutable = false;
                        }
                        self.check_nested_pattern(pattern, ty, &mut scope);
                    }
                }
                _ => {
                    self.diagnostics.push(Diagnostic::new(
                        "E0236",
                        "A tuple requires a tuple pattern",
                        Some(arm.pattern_span),
                    ));
                    continue;
                }
            }
            if arm.guard.is_none() && irrefutable {
                exhaustive = true;
            }
            self.check_arm_with_scope(arm, scope, &mut result_type);
        }
        if !exhaustive {
            self.diagnostics.push(
                Diagnostic::new("E0231", "Non-exhaustive match on a tuple", None)
                    .with_help("Add a final `_` arm."),
            );
        }
        Some(result_type.unwrap_or(Type::Void))
    }

    /// Check an arm's guard and body with `scope` in effect.
    fn check_arm_with_scope(
        &mut self,
        arm: &crate::ast::MatchArm,
        scope: HashMap<String, Type>,
        result_type: &mut Option<Type>,
    ) {
        self.scopes.push(scope);
        if let Some(guard) = &arm.guard {
            if let Some(found) = self.check_expr(guard) {
                if found != Type::Bool {
                    self.diagnostics.push(Diagnostic::new(
                        "E0215",
                        format!("Match guard must be `Bool`, found `{found}`"),
                        Some(guard.span()),
                    ));
                }
            }
        }
        if let Some(found) = self.check_expr(&arm.body) {
            match result_type {
                Some(expected) if *expected != found && *expected != Type::Void => {
                    self.diagnostics.push(Diagnostic::new(
                        "E0202",
                        format!("Match arm expects `{expected}`, found `{found}`"),
                        Some(arm.body.span()),
                    ));
                }
                Some(_) => {}
                None => *result_type = Some(found),
            }
        }
        self.scopes.pop();
    }

    fn check_nested_pattern(
        &mut self,
        pattern: &Pattern,
        ty: &Type,
        scope: &mut HashMap<String, Type>,
    ) {
        match pattern {
            Pattern::Wildcard => {}
            Pattern::Binding(name) => {
                if scope.insert(name.clone(), ty.clone()).is_some() {
                    self.diagnostics.push(Diagnostic::new(
                        "E0209",
                        format!("Duplicate binding `{name}` in pattern"),
                        None,
                    ));
                }
            }
            Pattern::Variant { variant, fields } => {
                let variants: HashMap<String, Vec<Type>> = match ty {
                    Type::Enum(enum_name) => match self.enums.get(enum_name) {
                        Some(variants) => variants.clone(),
                        None => return,
                    },
                    Type::Result(ok, error) => {
                        let mut variants = HashMap::new();
                        variants.insert("Ok".to_owned(), vec![(**ok).clone()]);
                        variants.insert("Err".to_owned(), vec![(**error).clone()]);
                        variants
                    }
                    Type::Option(inner) => {
                        // Option is matchable inside another payload
                        // (Lab finding LAB-LIVE-015).
                        let mut variants = HashMap::new();
                        variants.insert("Some".to_owned(), vec![(**inner).clone()]);
                        variants.insert("None".to_owned(), Vec::new());
                        variants
                    }
                    other => {
                        self.diagnostics.push(
                            Diagnostic::new(
                                "E0236",
                                format!("Cannot match a pattern on `{other}`"),
                                None,
                            )
                            .with_help("Only enum and Result payloads can be destructured."),
                        );
                        return;
                    }
                };
                let Some(payload) = variants.get(variant) else {
                    self.diagnostics.push(Diagnostic::new(
                        "E0235",
                        format!("No variant `{variant}`"),
                        None,
                    ));
                    return;
                };
                if fields.len() != payload.len() {
                    self.diagnostics.push(
                        Diagnostic::new(
                            "E0204",
                            format!(
                                "Pattern `{variant}` has {} field pattern(s), but the variant carries {}",
                                fields.len(),
                                payload.len()
                            ),
                            None,
                        )
                        .with_help("Match every payload value, or use `_`."),
                    );
                }
                for (field, ty) in fields.iter().zip(payload.iter()) {
                    self.check_nested_pattern(field, ty, scope);
                }
            }
            Pattern::Struct { name, fields } => {
                let Type::Struct(expected) = ty else {
                    self.diagnostics.push(Diagnostic::new(
                        "E0236",
                        format!("Cannot destructure `{name}` from `{ty}`"),
                        None,
                    ));
                    return;
                };
                if name != expected {
                    self.diagnostics.push(Diagnostic::new(
                        "E0226",
                        format!("Cannot destructure `{name}` as `{expected}`"),
                        None,
                    ));
                    return;
                }
                let Some(definition) = self.structs.get(expected).cloned() else {
                    return;
                };
                for (field, pattern) in fields {
                    match definition.get(field) {
                        Some(field_type) => self.check_nested_pattern(pattern, field_type, scope),
                        None => self.diagnostics.push(Diagnostic::new(
                            "E0224",
                            format!("Structure `{expected}` has no field `{field}`"),
                            None,
                        )),
                    }
                }
            }
            Pattern::Tuple(elements) => {
                let Type::Tuple(types) = ty else {
                    self.diagnostics.push(Diagnostic::new(
                        "E0236",
                        format!("Cannot destructure a tuple from `{ty}`"),
                        None,
                    ));
                    return;
                };
                for (pattern, element_type) in elements.iter().zip(types.iter()) {
                    self.check_nested_pattern(pattern, element_type, scope);
                }
            }
        }
    }

    fn check_bound_method(
        &mut self,
        param: &str,
        method: &str,
        method_span: Span,
        args: &[Expr],
    ) -> Option<Type> {
        let bounds = self.type_param_bounds.get(param).cloned()?;
        let mut found: Vec<(String, TraitMethodSignature)> = Vec::new();
        for trait_name in &bounds {
            let Some(methods) = self.traits.get(trait_name).cloned() else {
                self.diagnostics.push(
                    Diagnostic::new(
                        "E0246",
                        format!("Unknown trait `{trait_name}` in the bound of `{param}`"),
                        Some(method_span),
                    )
                    .with_help("Declare the trait with `trait Name { ... }`."),
                );
                return Some(Type::Void);
            };
            if let Some(method_signature) = methods
                .into_iter()
                .find(|candidate| candidate.name == method)
            {
                found.push((trait_name.clone(), method_signature));
            }
        }
        let (_trait_name, method_signature) = match found.len() {
            0 => {
                self.diagnostics.push(
                    Diagnostic::new(
                        "E0250",
                        format!("None of the traits bound to `{param}` declares `{method}`"),
                        Some(method_span),
                    )
                    .with_help("Check the trait declarations."),
                );
                return Some(Type::Void);
            }
            1 => found.remove(0),
            _ => {
                self.diagnostics.push(
                    Diagnostic::new(
                        "E0258",
                        format!(
                            "Method `{method}` is ambiguous: declared by {} traits bound to `{param}`",
                            found.len()
                        ),
                        Some(method_span),
                    )
                    .with_help("Call it through a concrete structure instead."),
                );
                return Some(Type::Void);
            }
        };
        let mut substitution = HashMap::new();
        substitution.insert("Self".to_owned(), Type::Param(param.to_owned()));
        if args.len() != method_signature.params.len() {
            self.diagnostics.push(Diagnostic::new(
                "E0204",
                format!(
                    "Method `{method}` expects {} arguments, but {} were provided",
                    method_signature.params.len(),
                    args.len()
                ),
                Some(method_span),
            ));
        }
        for (index, arg) in args.iter().enumerate() {
            let Some(found) = self.check_expr(arg) else {
                continue;
            };
            if let Some((param_name, expected)) = method_signature.params.get(index) {
                let expected = substitute_type(expected, &substitution);
                if found != expected {
                    self.diagnostics.push(Diagnostic::new(
                        "E0202",
                        format!(
                            "Argument {index} (`{param_name}`) of `{method}` expects `{expected}`, found `{found}`"
                        ),
                        Some(arg.span()),
                    ));
                }
            }
        }
        Some(substitute_type(
            &method_signature.return_type,
            &substitution,
        ))
    }

    fn check_expr_inner(&mut self, expr: &Expr) -> Option<Type> {
        match expr {
            Expr::Int { .. } => Some(Type::Int),
            Expr::Float { .. } => Some(Type::Float),
            Expr::String { .. } => Some(Type::String),
            Expr::Bool { .. } => Some(Type::Bool),
            Expr::Var { name, span } => {
                if name == "None" {
                    if let Some(Type::Option(inner)) = self.current_return.clone() {
                        return Some(Type::Option(inner));
                    }
                    self.diagnostics.push(
                        Diagnostic::new(
                            "E0237",
                            "`None` requires an `Option` return type in context",
                            Some(*span),
                        )
                        .with_help("Declare the enclosing function with `-> Option[T]`."),
                    );
                    return None;
                }
                if let Some(ty) = self.lookup_variable(name) {
                    Some(ty)
                } else if let Some(signature) = self.functions.get(name).cloned() {
                    let params: Vec<Type> =
                        signature.params.iter().map(|(_, ty)| ty.clone()).collect();
                    Some(Type::Function(params, Box::new(signature.return_type)))
                } else {
                    self.diagnostics.push(
                        Diagnostic::new(
                            "E0201",
                            format!("Undefined variable `{name}`"),
                            Some(*span),
                        )
                        .with_help("Declare the variable with `let` before using it."),
                    );
                    None
                }
            }
            Expr::Unary { op, operand, span } => {
                let operand_type = self.check_expr(operand)?;
                match op {
                    UnaryOp::Negate if operand_type.is_numeric() => Some(operand_type),
                    UnaryOp::Not if operand_type == Type::Bool => Some(Type::Bool),
                    UnaryOp::Negate => {
                        self.diagnostics.push(
                            Diagnostic::new(
                                "E0214",
                                format!("Cannot apply unary `-` to `{operand_type}`"),
                                Some(*span),
                            )
                            .with_help("Unary `-` is only defined for `Int` and `Float` values."),
                        );
                        None
                    }
                    UnaryOp::Not => {
                        self.diagnostics.push(
                            Diagnostic::new(
                                "E0214",
                                format!("Cannot apply `!` to `{operand_type}`"),
                                Some(*span),
                            )
                            .with_help("`!` expects a `Bool` value."),
                        );
                        None
                    }
                }
            }
            Expr::Binary {
                left,
                op,
                right,
                span,
            } => {
                if *op == BinaryOp::Assign {
                    if !matches!(left.as_ref(), Expr::FieldAccess { .. } | Expr::Index { .. }) {
                        self.diagnostics.push(
                            Diagnostic::new(
                                "E0103",
                                "Invalid assignment target",
                                Some(expr.span()),
                            )
                            .with_help(
                                "Only variables, fields, and indexed elements can be assigned.",
                            ),
                        );
                        return None;
                    }
                    let target_type = self.check_expr(left)?;
                    let value_type = self.check_expr_with_expected(right, &target_type)?;
                    if value_type == Type::Void {
                        self.diagnostics.push(Diagnostic::new(
                            "E0205",
                            "Cannot assign a `Void` value",
                            Some(right.span()),
                        ));
                        return None;
                    }
                    if !self.types_compatible(&target_type, &value_type) {
                        self.diagnostics.push(
                            Diagnostic::new(
                                "E0202",
                                format!("Cannot assign `{value_type}` to a `{target_type}` target"),
                                Some(right.span()),
                            )
                            .with_help("A field or element keeps the type of its container."),
                        );
                        return None;
                    }
                    return Some(target_type);
                }

                let left_type = self.check_expr(left)?;
                let right_type = self.check_expr(right)?;

                if left_type == Type::Void || right_type == Type::Void {
                    self.diagnostics.push(
                        Diagnostic::new(
                            "E0205",
                            "A `Void` value cannot be used in an expression",
                            Some(*span),
                        )
                        .with_help(
                            "Only expressions that produce a value can be combined with operators.",
                        ),
                    );
                    return None;
                }

                self.binary_result(*op, left_type, right_type, *span)
            }
            Expr::Call {
                name,
                name_span,
                args,
                span: _,
            } => {
                if let Some((qualifier, member)) = name.split_once('.') {
                    if self.stdlib_aliases.get(qualifier).map(String::as_str) == Some("json")
                        && (member == "stringify" || member == "stringify_pretty")
                    {
                        if args.len() != 1 {
                            self.diagnostics.push(Diagnostic::new(
                                "E0204",
                                "`json.stringify` expects 1 argument",
                                Some(*name_span),
                            ));
                        }
                        for arg in args {
                            match self.check_expr(arg) {
                                Some(Type::Void) => self.diagnostics.push(Diagnostic::new(
                                    "E0205",
                                    "Cannot serialize a `Void` value",
                                    Some(arg.span()),
                                )),
                                _ => {}
                            }
                        }
                        return Some(Type::String);
                    }
                    if self.stdlib_aliases.get(qualifier).map(String::as_str) == Some("collections")
                    {
                        match member {
                            "len" => {
                                if args.len() != 1 {
                                    self.diagnostics.push(Diagnostic::new(
                                        "E0204",
                                        "`collections.len` expects 1 argument",
                                        Some(*name_span),
                                    ));
                                }
                                for arg in args {
                                    if let Some(ty) = self.check_expr(arg) {
                                        if !matches!(
                                            ty,
                                            Type::Array(_) | Type::Tuple(_) | Type::Map(..)
                                        ) {
                                            self.diagnostics.push(Diagnostic::new(
                                                "E0202",
                                                format!("`collections.len` cannot measure `{ty}`"),
                                                Some(arg.span()),
                                            ));
                                        }
                                    }
                                }
                                return Some(Type::Int);
                            }
                            "contains" => {
                                if args.len() != 2 {
                                    self.diagnostics.push(Diagnostic::new(
                                        "E0204",
                                        "`collections.contains` expects 2 arguments",
                                        Some(*name_span),
                                    ));
                                }
                                if let Some(collection) =
                                    args.first().and_then(|arg| self.check_expr(arg))
                                {
                                    let element = match &collection {
                                        Type::Array(element) => Some((**element).clone()),
                                        Type::Tuple(elements) => elements.first().cloned(),
                                        Type::Map(key, _) => Some((**key).clone()),
                                        other => {
                                            self.diagnostics.push(Diagnostic::new(
                                                "E0202",
                                                format!("`collections.contains` cannot search `{other}`"),
                                                Some(args[0].span()),
                                            ));
                                            None
                                        }
                                    };
                                    if let (Some(expected), Some(needle)) =
                                        (element, args.get(1).and_then(|arg| self.check_expr(arg)))
                                    {
                                        if needle != expected {
                                            self.diagnostics.push(Diagnostic::new(
                                                "E0202",
                                                format!("`collections.contains` expects a `{expected}` value, found `{needle}`"),
                                                Some(args[1].span()),
                                            ));
                                        }
                                    }
                                }
                                return Some(Type::Bool);
                            }
                            "reverse" => {
                                if args.len() != 1 {
                                    self.diagnostics.push(Diagnostic::new(
                                        "E0204",
                                        "`collections.reverse` expects 1 argument",
                                        Some(*name_span),
                                    ));
                                }
                                if let Some(collection) =
                                    args.first().and_then(|arg| self.check_expr(arg))
                                {
                                    return match collection {
                                        Type::Array(_) | Type::Tuple(_) => Some(collection),
                                        other => {
                                            self.diagnostics.push(Diagnostic::new(
                                                "E0202",
                                                format!("`collections.reverse` cannot reverse `{other}`"),
                                                Some(args[0].span()),
                                            ));
                                            None
                                        }
                                    };
                                }
                                return None;
                            }
                            _ => {}
                        }
                    }
                }
                if name == "Ok" || name == "Err" {
                    let Some(Type::Result(ok_type, error_type)) = self.current_return.clone()
                    else {
                        self.diagnostics.push(
                            Diagnostic::new(
                                "E0237",
                                format!("`{name}` requires a `Result` return type in context"),
                                Some(*name_span),
                            )
                            .with_help("Declare the enclosing function with `-> Result[T, E]`."),
                        );
                        for arg in args {
                            self.check_expr(arg);
                        }
                        return None;
                    };
                    if args.len() != 1 {
                        self.diagnostics.push(Diagnostic::new(
                            "E0204",
                            format!("`{name}` expects 1 argument"),
                            Some(*name_span),
                        ));
                    }
                    let expected = if name == "Ok" {
                        (*ok_type).clone()
                    } else {
                        (*error_type).clone()
                    };
                    for arg in args {
                        if let Some(found) = self.check_expr(arg) {
                            if found != expected {
                                self.diagnostics.push(Diagnostic::new(
                                    "E0202",
                                    format!("`{name}` expects `{expected}`, found `{found}`"),
                                    Some(arg.span()),
                                ));
                            }
                        }
                    }
                    return Some(Type::Result(ok_type, error_type));
                }
                if name == "Some" || name == "None" {
                    let Some(Type::Option(inner)) = self.current_return.clone() else {
                        self.diagnostics.push(
                            Diagnostic::new(
                                "E0237",
                                format!("`{name}` requires an `Option` return type in context"),
                                Some(*name_span),
                            )
                            .with_help("Declare the enclosing function with `-> Option[T]`."),
                        );
                        for arg in args {
                            self.check_expr(arg);
                        }
                        return None;
                    };
                    if name == "None" {
                        if !args.is_empty() {
                            self.diagnostics.push(Diagnostic::new(
                                "E0204",
                                "`None` takes no arguments",
                                Some(*name_span),
                            ));
                        }
                        return Some(Type::Option(inner));
                    }
                    if args.len() != 1 {
                        self.diagnostics.push(Diagnostic::new(
                            "E0204",
                            "`Some` expects 1 argument",
                            Some(*name_span),
                        ));
                    }
                    for arg in args {
                        if let Some(found) = self.check_expr(arg) {
                            if found != *inner {
                                self.diagnostics.push(Diagnostic::new(
                                    "E0202",
                                    format!("`Some` expects `{inner}`, found `{found}`"),
                                    Some(arg.span()),
                                ));
                            }
                        }
                    }
                    return Some(Type::Option(inner));
                }
                if name == "print" {
                    if args.len() != 1 {
                        self.diagnostics.push(
                            Diagnostic::new(
                                "E0204",
                                format!(
                                    "`print` expects 1 argument, but {} {} provided",
                                    args.len(),
                                    if args.len() == 1 { "was" } else { "were" }
                                ),
                                Some(*name_span),
                            )
                            .with_help("Use `print(value)` to display exactly one value."),
                        );
                    }
                    for arg in args {
                        if let Some(ty) = self.check_expr(arg) {
                            if ty == Type::Void {
                                self.diagnostics.push(
                                    Diagnostic::new(
                                        "E0205",
                                        "Cannot print a `Void` value",
                                        Some(arg.span()),
                                    )
                                    .with_help(
                                        "`print` and `Void` functions do not produce a value.",
                                    ),
                                );
                            }
                        }
                    }
                    return Some(Type::Void);
                }

                // A local binding shadows a top-level function of the same name.
                if let Some(call_variable) = self.lookup_variable(name) {
                    let Type::Function(params, return_type) = call_variable else {
                        self.diagnostics.push(
                            Diagnostic::new(
                                "E0202",
                                format!(
                                    "`{name}` has type `{call_variable}`, which is not callable"
                                ),
                                Some(*name_span),
                            )
                            .with_help("Call a function or a value typed `fn(...) -> ...`."),
                        );
                        for arg in args {
                            self.check_expr(arg);
                        }
                        return None;
                    };
                    if args.len() != params.len() {
                        self.diagnostics.push(Diagnostic::new(
                            "E0204",
                            format!("Function `{name}` expects {} arguments", params.len()),
                            Some(*name_span),
                        ));
                    }
                    for (index, arg) in args.iter().enumerate() {
                        if let Some(found) = self.check_expr(arg) {
                            if let Some(expected) = params.get(index) {
                                if found != *expected {
                                    self.diagnostics.push(Diagnostic::new(
                                        "E0202",
                                        format!("Argument {index} expects `{expected}`, found `{found}`"),
                                        Some(arg.span()),
                                    ));
                                }
                            }
                        }
                    }
                    return Some(*return_type);
                }

                // `value.method(args)` where `value` is a structure binding.
                if let Some((qualifier, member)) = name.split_once('.') {
                    match self.lookup_variable(qualifier) {
                        Some(Type::Struct(struct_name)) => {
                            return check_method_call(self, &struct_name, member, *name_span, args)
                        }
                        Some(Type::Instance(struct_name, _)) => {
                            return check_method_call(self, &struct_name, member, *name_span, args)
                        }
                        Some(Type::TraitObject(trait_name)) => {
                            if let Some(ty) = self.check_trait_object_method(
                                &trait_name,
                                member,
                                *name_span,
                                args,
                            ) {
                                return Some(ty);
                            }
                        }
                        Some(Type::Param(param)) => {
                            if let Some(ty) =
                                self.check_bound_method(&param, member, *name_span, args)
                            {
                                return Some(ty);
                            }
                            if !self.functions.contains_key(name) {
                                self.diagnostics.push(
                                    Diagnostic::new(
                                        "E0249",
                                        format!("Method calls on `{param}` require a trait bound"),
                                        Some(*name_span),
                                    )
                                    .with_help(
                                        "Add a bound, e.g. `[T: Show]`, or use a structure.",
                                    ),
                                );
                                for arg in args {
                                    self.check_expr(arg);
                                }
                                return None;
                            }
                        }
                        Some(other) if !self.functions.contains_key(name) => {
                            self.diagnostics.push(
                                Diagnostic::new(
                                    "E0249",
                                    format!(
                                        "Method calls require a structure receiver, found `{other}`"
                                    ),
                                    Some(*name_span),
                                )
                                .with_help("Traits are implemented by structures."),
                            );
                            for arg in args {
                                self.check_expr(arg);
                            }
                            return None;
                        }
                        _ => {}
                    }
                }

                let Some(signature) = self.functions.get(name).cloned() else {
                    self.diagnostics.push(
                        Diagnostic::new(
                            "E0203",
                            format!("Undefined function `{name}`"),
                            Some(*name_span),
                        )
                        .with_help("Declare the function with `fn`, or check the spelling."),
                    );
                    for arg in args {
                        self.check_expr(arg);
                    }
                    return None;
                };

                if args.len() != signature.params.len() {
                    self.diagnostics.push(
                        Diagnostic::new(
                            "E0204",
                            format!(
                                "Function `{name}` expects {} {}, but {} {} provided",
                                signature.params.len(),
                                if signature.params.len() == 1 {
                                    "argument"
                                } else {
                                    "arguments"
                                },
                                args.len(),
                                if args.len() == 1 { "was" } else { "were" }
                            ),
                            Some(*name_span),
                        )
                        .with_help("Check the function declaration and update this call."),
                    );
                }

                let mut substitution: HashMap<String, Type> = HashMap::new();
                // Constructor payloads whose expected type is still generic:
                // unified after every argument is known (F-15873ddfc0).
                let mut deferred_constructors: Vec<(Type, Type, Span)> = Vec::new();
                for (index, arg) in args.iter().enumerate() {
                    let raw_param = signature.params.get(index).map(|(_, ty)| ty.clone());
                    if let Some(raw) = &raw_param {
                        if let Some((constructor, payload)) = constructor_payload(arg) {
                            let component = match (constructor, raw) {
                                ("Ok", Type::Result(ok, _)) => Some((**ok).clone()),
                                ("Err", Type::Result(_, error)) => Some((**error).clone()),
                                ("Some", Type::Option(inner)) => Some((**inner).clone()),
                                _ => None,
                            };
                            if let Some(component) = component {
                                if let Some(found) = self.check_expr(payload) {
                                    deferred_constructors.push((component, found, arg.span()));
                                }
                                continue;
                            }
                        }
                        if matches!(arg, Expr::Var { name, .. } if name == "None")
                            && matches!(raw, Type::Option(_))
                        {
                            continue;
                        }
                    }
                    let expected_param = raw_param
                        .filter(|ty| signature.type_params.is_empty() || !contains_type_param(ty));
                    let Some(found) = (match &expected_param {
                        Some(expected) => self.check_expr_with_expected(arg, expected),
                        None => self.check_expr(arg),
                    }) else {
                        continue;
                    };
                    if found == Type::Void {
                        self.diagnostics.push(
                            Diagnostic::new(
                                "E0205",
                                "Cannot pass a `Void` value as an argument",
                                Some(arg.span()),
                            )
                            .with_help("Pass an expression that produces a value."),
                        );
                        continue;
                    }
                    if let Some((param_name, expected)) = signature.params.get(index) {
                        let matches = if signature.type_params.is_empty() {
                            self.types_compatible(expected, &found)
                        } else {
                            unify_type(expected, &found, &mut substitution)
                        };
                        if !matches {
                            // Show what an already-partially-bound type
                            // parameter resolved to, so `T` is not opaque in
                            // the message.
                            let display = substitute_type(expected, &substitution);
                            let expected_text = if display != *expected {
                                format!("`{expected}` (= `{display}` from earlier arguments)")
                            } else {
                                format!("`{expected}`")
                            };
                            self.diagnostics.push(
                                Diagnostic::new(
                                    "E0202",
                                    format!(
                                        "Argument {index} (`{param_name}`) of `{name}` expects {expected_text}, found `{found}`"
                                    ),
                                    Some(arg.span()),
                                )
                                .with_help("TURCH requires function arguments to match parameter types exactly."),
                            );
                        }
                    }
                }

                for (expected, found, span) in &deferred_constructors {
                    if !unify_type(expected, found, &mut substitution) {
                        self.diagnostics.push(Diagnostic::new(
                            "E0202",
                            format!("Constructor payload expects `{expected}`, found `{found}`"),
                            Some(*span),
                        ));
                    }
                }
                let mut return_type = signature.return_type.clone();
                if !signature.type_params.is_empty() {
                    return_type = substitute_type(&return_type, &substitution);
                    let unresolved: Vec<&str> = signature
                        .type_params
                        .iter()
                        .filter(|param| !substitution.contains_key(*param))
                        .map(String::as_str)
                        .collect();
                    if !unresolved.is_empty() {
                        self.diagnostics.push(
                            Diagnostic::new(
                                "E0243",
                                format!(
                                    "Cannot infer type parameter `{}` for `{name}`",
                                    unresolved.join("`, `")
                                ),
                                Some(*name_span),
                            )
                            .with_help(
                                "A type parameter must appear in an argument position to be inferred.",
                            ),
                        );
                    }
                }
                for (param, trait_names) in &signature.bounds {
                    let Some(ty) = substitution.get(param) else {
                        continue;
                    };
                    for trait_name in trait_names {
                        match ty {
                        Type::Param(_) => {}
                        Type::Struct(struct_name) | Type::Instance(struct_name, _) => {
                            if !self
                                .impls
                                .contains(&(trait_name.clone(), struct_name.clone()))
                            {
                                self.diagnostics.push(
                                    Diagnostic::new(
                                        "E0256",
                                        format!(
                                            "`{struct_name}` does not implement `{trait_name}`, required by `{param}` of `{name}`"
                                        ),
                                        Some(*name_span),
                                    )
                                    .with_help("Implement the trait for the argument type."),
                                );
                            }
                        }
                        other => self.diagnostics.push(
                            Diagnostic::new(
                                "E0256",
                                format!(
                                    "`{other}` does not implement `{trait_name}`, required by `{param}` of `{name}`"
                                ),
                                Some(*name_span),
                            )
                            .with_help("Only structures implementing the trait are accepted."),
                        ),
                    }
                    }
                }
                Some(return_type)
            }
            Expr::StructLiteral {
                name,
                name_span,
                fields,
                span,
            } => {
                let Some(definition) = self.structs.get(name).cloned() else {
                    self.diagnostics.push(
                        Diagnostic::new(
                            "E0203",
                            format!("Undefined structure `{name}`"),
                            Some(*name_span),
                        )
                        .with_help("Declare the structure with `struct` before creating a value."),
                    );
                    return None;
                };

                let type_params = self.struct_params.get(name).cloned().unwrap_or_default();
                let mut substitution: HashMap<String, Type> = HashMap::new();
                let mut seen = HashMap::new();
                for (field_name, field_span, value) in fields {
                    let Some(expected) = definition.get(field_name) else {
                        self.diagnostics.push(
                            Diagnostic::new(
                                "E0224",
                                format!("Structure `{name}` has no field `{field_name}`"),
                                Some(*field_span),
                            )
                            .with_help("Check the field name against the structure declaration."),
                        );
                        continue;
                    };
                    if seen.insert(field_name.clone(), ()).is_some() {
                        self.diagnostics.push(Diagnostic::new(
                            "E0221",
                            format!("Duplicate field `{field_name}` in literal"),
                            Some(*field_span),
                        ));
                    }
                    if let Some(found) = self.check_expr_with_expected(value, expected) {
                        let matches = if type_params.is_empty() {
                            self.types_compatible(expected, &found)
                        } else {
                            unify_type(expected, &found, &mut substitution)
                        };
                        if !matches {
                            self.diagnostics.push(Diagnostic::new(
                                "E0202",
                                format!(
                                    "Field `{field_name}` expects `{expected}`, found `{found}`"
                                ),
                                Some(value.span()),
                            ));
                        }
                    }
                }

                for field_name in definition.keys() {
                    if !seen.contains_key(field_name) {
                        self.diagnostics.push(
                            Diagnostic::new(
                                "E0225",
                                format!("Missing field `{field_name}` for structure `{name}`"),
                                Some(*span),
                            )
                            .with_help("Provide every declared field in the structure literal."),
                        );
                    }
                }

                if type_params.is_empty() {
                    Some(Type::Struct(name.clone()))
                } else {
                    let unresolved: Vec<&str> = type_params
                        .iter()
                        .filter(|param| !substitution.contains_key(*param))
                        .map(String::as_str)
                        .collect();
                    if !unresolved.is_empty() {
                        self.diagnostics.push(
                            Diagnostic::new(
                                "E0243",
                                format!(
                                    "Cannot infer type parameter `{}` for `{name}`",
                                    unresolved.join("`, `")
                                ),
                                Some(*span),
                            )
                            .with_help("A field value must determine every type parameter."),
                        );
                        return None;
                    }
                    let args = type_params
                        .iter()
                        .map(|param| substitution.get(param).cloned().unwrap_or(Type::Void))
                        .collect();
                    Some(Type::Instance(name.clone(), args))
                }
            }
            Expr::FieldAccess {
                object,
                field,
                field_span,
                span: _,
            } => {
                let object_type = self.check_expr(object)?;
                let (name, instance_args) = match object_type {
                    Type::Struct(name) => (name, None),
                    Type::Instance(name, args) => (name, Some(args)),
                    other => {
                        self.diagnostics.push(
                            Diagnostic::new(
                                "E0226",
                                format!("Cannot access field `{field}` on `{other}`"),
                                Some(*field_span),
                            )
                            .with_help("Field access is only available on structure values."),
                        );
                        return None;
                    }
                };
                // A structure from an imported module is registered as
                // `alias.Name`; accept a unique suffix match.
                let definition = match self.structs.get(&name) {
                    Some(definition) => definition.clone(),
                    None => {
                        let matches: Vec<&HashMap<String, Type>> = self
                            .structs
                            .iter()
                            .filter(|(candidate, _)| candidate.ends_with(&format!(".{name}")))
                            .map(|(_, fields)| fields)
                            .collect();
                        match matches.len() {
                            1 => matches[0].clone(),
                            0 => {
                                self.diagnostics.push(
                                    Diagnostic::new(
                                        "E0226",
                                        format!("Unknown structure `{name}`"),
                                        Some(*field_span),
                                    )
                                    .with_help("Declare the structure or check its name."),
                                );
                                return None;
                            }
                            _ => {
                                self.diagnostics.push(
                                    Diagnostic::new(
                                        "E0226",
                                        format!("Structure `{name}` is ambiguous across modules"),
                                        Some(*field_span),
                                    )
                                    .with_help("Rename one of the structures."),
                                );
                                return None;
                            }
                        }
                    }
                };
                if let Some(ty) = definition.get(field) {
                    let ty = match &instance_args {
                        Some(args) => {
                            let params = self.struct_params.get(&name).cloned().unwrap_or_default();
                            let substitution: HashMap<String, Type> =
                                params.iter().cloned().zip(args.iter().cloned()).collect();
                            substitute_type(ty, &substitution)
                        }
                        None => ty.clone(),
                    };
                    Some(ty)
                } else {
                    self.diagnostics.push(
                        Diagnostic::new(
                            "E0224",
                            format!("Structure `{name}` has no field `{field}`"),
                            Some(*field_span),
                        )
                        .with_help("Check the field name against the structure declaration."),
                    );
                    None
                }
            }
            Expr::MethodCall {
                receiver,
                method,
                method_span,
                args,
                span: _,
            } => {
                let receiver_type = self.check_expr(receiver)?;
                let name = match receiver_type {
                    Type::Struct(name) => name,
                    Type::Instance(name, _) => name,
                    Type::TraitObject(trait_name) => {
                        if let Some(ty) =
                            self.check_trait_object_method(&trait_name, method, *method_span, args)
                        {
                            return Some(ty);
                        }
                        String::new()
                    }
                    Type::Param(param) => {
                        if let Some(ty) =
                            self.check_bound_method(&param, method, *method_span, args)
                        {
                            return Some(ty);
                        }
                        self.diagnostics.push(
                            Diagnostic::new(
                                "E0249",
                                format!(
                                    "Method calls require a structure receiver or a trait bound, found `{param}`"
                                ),
                                Some(*method_span),
                            )
                            .with_help("Add a bound, e.g. `[T: Show]`, or use a structure."),
                        );
                        for arg in args {
                            self.check_expr(arg);
                        }
                        return None;
                    }
                    other => {
                        self.diagnostics.push(
                            Diagnostic::new(
                                "E0249",
                                format!(
                                    "Method calls require a structure receiver, found `{other}`"
                                ),
                                Some(*method_span),
                            )
                            .with_help("Traits are implemented by structures."),
                        );
                        for arg in args {
                            self.check_expr(arg);
                        }
                        return None;
                    }
                };
                check_method_call(self, &name, method, *method_span, args)
            }
            Expr::Array { elements, span } => {
                let mut element_type = None;
                for element in elements {
                    let found = self.check_expr(element)?;
                    if found == Type::Void {
                        self.diagnostics.push(Diagnostic::new(
                            "E0205",
                            "Array elements cannot be `Void`",
                            Some(element.span()),
                        ));
                        return None;
                    }
                    match &element_type {
                        None => element_type = Some(found),
                        Some(expected) if *expected != found => {
                            self.diagnostics.push(
                                Diagnostic::new(
                                    "E0202",
                                    format!("Expected `{expected}` array element, found `{found}`"),
                                    Some(element.span()),
                                )
                                .with_help("All array elements must have the same type."),
                            );
                            return None;
                        }
                        Some(_) => {}
                    }
                }
                match element_type {
                    Some(ty) => Some(Type::Array(Box::new(ty))),
                    None => {
                        self.diagnostics.push(
                            Diagnostic::new(
                                "E0227",
                                "Cannot infer the type of an empty array",
                                Some(*span),
                            )
                            .with_help(
                                "Add at least one element, or declare an annotated `let` binding.",
                            ),
                        );
                        None
                    }
                }
            }
            Expr::Tuple { elements, span: _ } => {
                let mut types = Vec::new();
                for element in elements {
                    let found = self.check_expr(element)?;
                    if found == Type::Void {
                        self.diagnostics.push(Diagnostic::new(
                            "E0205",
                            "Tuple elements cannot be `Void`",
                            Some(element.span()),
                        ));
                        return None;
                    }
                    types.push(found);
                }
                Some(Type::Tuple(types))
            }
            Expr::Map { entries, span } => {
                let mut key_type = None;
                let mut value_type = None;
                for (key, value) in entries {
                    let found_key = self.check_expr(key)?;
                    if !found_key.is_map_key() {
                        self.diagnostics.push(
                            Diagnostic::new(
                                "E0223",
                                format!("Map keys cannot have type `{found_key}`"),
                                Some(key.span()),
                            )
                            .with_help("Map keys must be `Int`, `String`, or `Bool`."),
                        );
                        return None;
                    }
                    let found_value = self.check_expr(value)?;
                    if found_value == Type::Void {
                        self.diagnostics.push(Diagnostic::new(
                            "E0205",
                            "Map values cannot be `Void`",
                            Some(value.span()),
                        ));
                        return None;
                    }
                    match &key_type {
                        None => key_type = Some(found_key),
                        Some(expected) if *expected != found_key => {
                            self.diagnostics.push(Diagnostic::new(
                                "E0202",
                                format!("Expected `{expected}` map key, found `{found_key}`"),
                                Some(key.span()),
                            ));
                            return None;
                        }
                        Some(_) => {}
                    }
                    match &value_type {
                        None => value_type = Some(found_value),
                        Some(expected) if *expected != found_value => {
                            self.diagnostics.push(Diagnostic::new(
                                "E0202",
                                format!("Expected `{expected}` map value, found `{found_value}`"),
                                Some(value.span()),
                            ));
                            return None;
                        }
                        Some(_) => {}
                    }
                }
                match (key_type, value_type) {
                    (Some(key), Some(value)) => Some(Type::Map(Box::new(key), Box::new(value))),
                    _ => {
                        self.diagnostics.push(
                            Diagnostic::new(
                                "E0228",
                                "Cannot infer the type of an empty map",
                                Some(*span),
                            )
                            .with_help("Add at least one entry."),
                        );
                        None
                    }
                }
            }
            Expr::Index {
                collection,
                index,
                span,
            } => {
                let collection_type = self.check_expr(collection)?;
                let index_type = self.check_expr(index)?;
                match collection_type {
                    Type::Array(element) => {
                        if index_type != Type::Int {
                            self.diagnostics.push(Diagnostic::new(
                                "E0202",
                                format!("Array index must be `Int`, found `{index_type}`"),
                                Some(index.span()),
                            ));
                            return None;
                        }
                        Some(*element)
                    }
                    Type::Tuple(elements) => {
                        if index_type != Type::Int {
                            self.diagnostics.push(Diagnostic::new(
                                "E0202",
                                format!("Tuple index must be `Int`, found `{index_type}`"),
                                Some(index.span()),
                            ));
                            return None;
                        }
                        if let Expr::Int { value, .. } = index.as_ref() {
                            if *value < 0 || *value as usize >= elements.len() {
                                self.diagnostics.push(
                                    Diagnostic::new(
                                        "E0229",
                                        format!("Tuple index {value} is out of bounds"),
                                        Some(index.span()),
                                    )
                                    .with_help("Tuple indices are known at compile time."),
                                );
                                return None;
                            }
                            return Some(elements[*value as usize].clone());
                        }
                        self.diagnostics.push(
                            Diagnostic::new(
                                "E0230",
                                "Tuple indices must be integer literals",
                                Some(index.span()),
                            )
                            .with_help("Tuples have a fixed length, so the index must be known statically."),
                        );
                        None
                    }
                    Type::Map(key, value) => {
                        if index_type != *key {
                            self.diagnostics.push(Diagnostic::new(
                                "E0202",
                                format!("Map key must be `{key}`, found `{index_type}`"),
                                Some(index.span()),
                            ));
                            return None;
                        }
                        Some(*value)
                    }
                    other => {
                        self.diagnostics.push(
                            Diagnostic::new(
                                "E0226",
                                format!("Cannot index a value of type `{other}`"),
                                Some(*span),
                            )
                            .with_help("Indexing is available for arrays, tuples, and maps."),
                        );
                        None
                    }
                }
            }
            Expr::Try { expr, span } => {
                if !self.allow_try {
                    self.diagnostics.push(
                        Diagnostic::new(
                            "E0238",
                            "`?` is only allowed directly in `let`, assignment, or `return` values",
                            Some(*span),
                        )
                        .with_help("Write `let value = call()?` or `return call()?`."),
                    );
                    return None;
                }
                let value_type = self.check_expr(expr)?;
                let Type::Result(ok, error) = value_type else {
                    self.diagnostics.push(Diagnostic::new(
                        "E0238",
                        format!("`?` requires a `Result` value, found `{value_type}`"),
                        Some(*span),
                    ));
                    return None;
                };
                let Some(current) = self.current_return.clone() else {
                    self.diagnostics.push(Diagnostic::new(
                        "E0238",
                        "`?` requires a `Result`-returning function",
                        Some(*span),
                    ));
                    return None;
                };
                let Type::Result(_, outer_error) = current else {
                    self.diagnostics.push(Diagnostic::new(
                        "E0238",
                        format!(
                            "`?` requires the enclosing function to return `Result`, found `{current}` (the propagated error is `{error}`)"
                        ),
                        Some(*span),
                    ));
                    return None;
                };
                if *error != *outer_error {
                    self.diagnostics.push(
                        Diagnostic::new(
                            "E0238",
                            format!("`?` error type `{error}` does not match function error type `{outer_error}`"),
                            Some(*span),
                        ),
                    );
                    return None;
                }
                Some(*ok)
            }
            Expr::Closure {
                params,
                return_type,
                body,
                span,
            } => {
                let mut scope = HashMap::new();
                let mut param_types = Vec::new();
                let mut valid = true;
                for param in params {
                    if scope.contains_key(&param.name) {
                        self.diagnostics.push(Diagnostic::new(
                            "E0209",
                            format!("Duplicate parameter `{}`", param.name),
                            Some(param.name_span),
                        ));
                        valid = false;
                    }
                    if is_reserved_builtin(&param.name) {
                        self.diagnostics.push(Diagnostic::new(
                            "E0207",
                            format!("`{}` is a reserved built-in name", param.name),
                            Some(param.name_span),
                        ));
                        valid = false;
                    }
                    match self.resolve_type(&param.ty) {
                        Some(Type::Void) => {
                            self.diagnostics.push(Diagnostic::new(
                                "E0205",
                                "`Void` is not a valid parameter type",
                                Some(param.ty.span()),
                            ));
                            valid = false;
                        }
                        Some(ty) => {
                            scope.insert(param.name.clone(), ty.clone());
                            param_types.push(ty);
                        }
                        None => valid = false,
                    }
                }
                let Some(return_ty) = self.resolve_type(return_type) else {
                    return None;
                };
                if !valid {
                    return None;
                }

                let saved_return = self.current_return.take();
                let saved_loop_depth = std::mem::replace(&mut self.loop_depth, 0);
                self.current_return = Some(return_ty.clone());
                self.scopes.push(scope);
                for statement in &body.statements {
                    self.check_stmt(statement);
                }
                self.scopes.pop();
                self.current_return = saved_return;
                self.loop_depth = saved_loop_depth;

                if return_ty != Type::Void && !block_guarantees_return(body) {
                    self.diagnostics.push(
                        Diagnostic::new(
                            "E0213",
                            format!("Closure may finish without returning a `{return_ty}` value"),
                            Some(*span),
                        )
                        .with_help("Add a `return` on every path."),
                    );
                }

                Some(Type::Function(param_types, Box::new(return_ty)))
            }
            Expr::EnumVariant {
                enum_name,
                variant,
                args,
                span,
            } => {
                // `Struct.associated(...)` reuses the `Type.member` syntax.
                if let Some(signature) = self
                    .functions
                    .get(&format!("{enum_name}.{variant}"))
                    .cloned()
                {
                    if args.len() != signature.params.len() {
                        self.diagnostics.push(Diagnostic::new(
                            "E0204",
                            format!(
                                "`{enum_name}.{variant}` expects {} argument(s), but {} provided",
                                signature.params.len(),
                                args.len()
                            ),
                            Some(*span),
                        ));
                    }
                    for (index, arg) in args.iter().enumerate() {
                        let expected = signature.params.get(index).map(|(_, ty)| ty.clone());
                        let found = match &expected {
                            Some(expected) => self.check_expr_with_expected(arg, expected),
                            None => self.check_expr(arg),
                        };
                        if let (Some(found), Some(expected)) = (found, expected) {
                            if found != expected {
                                self.diagnostics.push(Diagnostic::new(
                                    "E0202",
                                    format!(
                                        "Argument {index} of `{enum_name}.{variant}` expects `{expected}`, found `{found}`"
                                    ),
                                    Some(arg.span()),
                                ));
                            }
                        }
                    }
                    return Some(signature.return_type);
                }
                let Some(variants) = self.enums.get(enum_name).cloned() else {
                    self.diagnostics.push(
                        Diagnostic::new(
                            "E0203",
                            format!("Undefined enum `{enum_name}`"),
                            Some(*span),
                        )
                        .with_help("Declare the enum with `enum` before using its variants."),
                    );
                    return None;
                };
                let Some(payload) = variants.get(variant) else {
                    self.diagnostics.push(Diagnostic::new(
                        "E0235",
                        format!("Enum `{enum_name}` has no variant `{variant}`"),
                        Some(*span),
                    ));
                    return None;
                };
                if args.len() != payload.len() {
                    self.diagnostics.push(
                        Diagnostic::new(
                            "E0204",
                            format!(
                                "Variant `{enum_name}.{variant}` expects {} payload {}, but {} {} provided",
                                payload.len(),
                                if payload.len() == 1 { "value" } else { "values" },
                                args.len(),
                                if args.len() == 1 { "was" } else { "were" }
                            ),
                            Some(*span),
                        )
                        .with_help("Check the variant declaration in the enum."),
                    );
                }
                for (index, arg) in args.iter().enumerate() {
                    let expected = payload.get(index).cloned();
                    let Some(found) = (match &expected {
                        Some(expected) => self.check_expr_with_expected(arg, expected),
                        None => self.check_expr(arg),
                    }) else {
                        continue;
                    };
                    if let Some(expected) = expected {
                        if found != expected {
                            self.diagnostics.push(Diagnostic::new(
                                "E0202",
                                format!(
                                    "Payload {index} of `{enum_name}.{variant}` expects `{expected}`, found `{found}`"
                                ),
                                Some(arg.span()),
                            ));
                        }
                    }
                }
                Some(Type::Enum(enum_name.clone()))
            }
            Expr::Match { value, arms, span } => {
                let value_type = self.check_expr(value)?;
                match &value_type {
                    Type::Struct(name) => {
                        return self.check_struct_match(&name.clone(), arms, *span)
                    }
                    Type::Tuple(types) => {
                        return self.check_tuple_match(&types.clone(), arms, *span)
                    }
                    _ => {}
                }
                let (match_name, variants) = match value_type {
                    Type::Enum(enum_name) => match self.enums.get(&enum_name).cloned() {
                        Some(variants) => (enum_name, variants),
                        None => return None,
                    },
                    Type::Result(ok, error) => {
                        let mut variants = HashMap::new();
                        variants.insert("Ok".to_owned(), vec![*ok]);
                        variants.insert("Err".to_owned(), vec![*error]);
                        ("Result".to_owned(), variants)
                    }
                    Type::Option(inner) => {
                        let mut variants = HashMap::new();
                        variants.insert("Some".to_owned(), vec![*inner]);
                        variants.insert("None".to_owned(), Vec::new());
                        ("Option".to_owned(), variants)
                    }
                    other => {
                        self.diagnostics.push(Diagnostic::new(
                            "E0236",
                            format!("`match` requires an enum or `Result` value, found `{other}`"),
                            Some(value.span()),
                        ));
                        return None;
                    }
                };
                let enum_name = match_name;

                let mut seen = HashMap::new();
                let mut covered = 0usize;
                let mut wildcard_index = None;
                let mut result_type = None;

                for (index, arm) in arms.iter().enumerate() {
                    match &arm.pattern {
                        Pattern::Struct { .. } | Pattern::Tuple(_) => {
                            // Not valid when matching an enum or Result.
                            self.diagnostics.push(Diagnostic::new(
                                "E0236",
                                "Structure and tuple patterns require a structure or tuple value",
                                Some(arm.pattern_span),
                            ));
                        }
                        Pattern::Wildcard => {
                            if arm.guard.is_none() {
                                wildcard_index = Some(index);
                            }
                            if let Some(guard) = &arm.guard {
                                if let Some(found) = self.check_expr(guard) {
                                    if found != Type::Bool {
                                        self.diagnostics.push(Diagnostic::new(
                                            "E0215",
                                            format!("Match guard must be `Bool`, found `{found}`"),
                                            Some(guard.span()),
                                        ));
                                    }
                                }
                            }
                        }
                        Pattern::Binding(name) if variants.contains_key(name) => {
                            // A bare variant name (`Red`) is a variant pattern.
                            if arm.guard.is_none() && seen.insert(format!("{name}:"), ()).is_some()
                            {
                                self.diagnostics.push(
                                    Diagnostic::new(
                                        "E0232",
                                        format!("Unreachable pattern `{name}`"),
                                        Some(arm.pattern_span),
                                    )
                                    .with_help("Each variant can be matched only once."),
                                );
                            } else if arm.guard.is_none() {
                                covered += 1;
                            }
                            if let Some(guard) = &arm.guard {
                                if let Some(found) = self.check_expr(guard) {
                                    if found != Type::Bool {
                                        self.diagnostics.push(Diagnostic::new(
                                            "E0215",
                                            format!("Match guard must be `Bool`, found `{found}`"),
                                            Some(guard.span()),
                                        ));
                                    }
                                }
                            }
                            if let Some(found) = self.check_expr(&arm.body) {
                                // Every arm must agree with the match result
                                // type (Lab finding LAB-LIVE-009).
                                if found == Type::Void {
                                    result_type = Some(Type::Void);
                                } else if let Some(expected) = &result_type {
                                    if *expected != found && *expected != Type::Void {
                                        self.diagnostics.push(Diagnostic::new(
                                            "E0202",
                                            format!(
                                                "Match arm expects `{expected}`, found `{found}`"
                                            ),
                                            Some(arm.body.span()),
                                        ));
                                    }
                                } else {
                                    result_type = Some(found);
                                }
                            }
                            continue;
                        }
                        Pattern::Binding(name) => {
                            if arm.guard.is_none() {
                                wildcard_index = Some(index);
                            }
                            self.scopes.push(HashMap::from([(
                                name.clone(),
                                Type::Enum(enum_name.clone()),
                            )]));
                            if let Some(guard) = &arm.guard {
                                if let Some(found) = self.check_expr(guard) {
                                    if found != Type::Bool {
                                        self.diagnostics.push(Diagnostic::new(
                                            "E0215",
                                            format!("Match guard must be `Bool`, found `{found}`"),
                                            Some(guard.span()),
                                        ));
                                    }
                                }
                            }
                            if let Some(found) = self.check_expr(&arm.body) {
                                // Every arm must agree with the match result
                                // type (Lab finding LAB-LIVE-009).
                                if found == Type::Void {
                                    result_type = Some(Type::Void);
                                } else if let Some(expected) = &result_type {
                                    if *expected != found && *expected != Type::Void {
                                        self.diagnostics.push(Diagnostic::new(
                                            "E0202",
                                            format!(
                                                "Match arm expects `{expected}`, found `{found}`"
                                            ),
                                            Some(arm.body.span()),
                                        ));
                                    }
                                } else {
                                    result_type = Some(found);
                                }
                            }
                            self.scopes.pop();
                            continue;
                        }
                        Pattern::Variant { variant, fields } => {
                            let payload = variants.get(variant);
                            if payload.is_none() {
                                self.diagnostics.push(Diagnostic::new(
                                    "E0235",
                                    format!("Enum `{enum_name}` has no variant `{variant}`"),
                                    Some(arm.pattern_span),
                                ));
                            } else if arm.guard.is_none()
                                && seen.insert(format!("{variant}:{fields:?}"), ()).is_some()
                            {
                                self.diagnostics.push(
                                    Diagnostic::new(
                                        "E0232",
                                        format!("Unreachable pattern `{variant}`"),
                                        Some(arm.pattern_span),
                                    )
                                    .with_help("Each variant can be matched only once."),
                                );
                            } else if arm.guard.is_none() {
                                covered += 1;
                            }

                            let payload = payload.cloned().unwrap_or_default();
                            if fields.len() != payload.len() {
                                self.diagnostics.push(
                                    Diagnostic::new(
                                        "E0204",
                                        format!(
                                            "Pattern `{variant}` has {} field pattern(s), but the variant carries {}",
                                            fields.len(),
                                            payload.len()
                                        ),
                                        Some(arm.pattern_span),
                                    )
                                    .with_help("Match every payload value, or use `_`."),
                                );
                            }
                            let mut scope = HashMap::new();
                            for (field, ty) in fields.iter().zip(payload.iter()) {
                                self.check_nested_pattern(field, ty, &mut scope);
                            }
                            self.scopes.push(scope);
                            if let Some(guard) = &arm.guard {
                                if let Some(found) = self.check_expr(guard) {
                                    if found != Type::Bool {
                                        self.diagnostics.push(Diagnostic::new(
                                            "E0215",
                                            format!("Match guard must be `Bool`, found `{found}`"),
                                            Some(guard.span()),
                                        ));
                                    }
                                }
                            }
                            if let Some(found) = self.check_expr(&arm.body) {
                                if found == Type::Void {
                                    result_type = Some(Type::Void);
                                } else if let Some(expected) = &result_type {
                                    if *expected != found && *expected != Type::Void {
                                        self.diagnostics.push(Diagnostic::new(
                                            "E0202",
                                            format!(
                                                "Match arm expects `{expected}`, found `{found}`"
                                            ),
                                            Some(arm.body.span()),
                                        ));
                                    }
                                } else {
                                    result_type = Some(found);
                                }
                            }
                            self.scopes.pop();
                            continue;
                        }
                    }

                    if let Some(found) = self.check_expr(&arm.body) {
                        if found == Type::Void {
                            result_type = Some(Type::Void);
                        } else if let Some(expected) = &result_type {
                            if *expected != found && *expected != Type::Void {
                                self.diagnostics.push(Diagnostic::new(
                                    "E0202",
                                    format!("Match arm expects `{expected}`, found `{found}`"),
                                    Some(arm.body.span()),
                                ));
                            }
                        } else {
                            result_type = Some(found);
                        }
                    }
                }

                if let Some(index) = wildcard_index {
                    if index + 1 != arms.len() {
                        for arm in &arms[index + 1..] {
                            self.diagnostics.push(
                                Diagnostic::new(
                                    "E0232",
                                    "Unreachable pattern after `_`",
                                    Some(arm.pattern_span),
                                )
                                .with_help("Move the wildcard arm to the end."),
                            );
                        }
                    }
                } else if covered < variants.len() {
                    // `seen` keys are `"{variant}:{fields:?}"` (see the arm
                    // handling above), so a bare variant name never matches
                    // them directly; compare with the colon delimiter.
                    let missing: Vec<String> = variants
                        .keys()
                        .filter(|variant| {
                            !seen
                                .keys()
                                .any(|key| key.starts_with(&format!("{variant}:")))
                        })
                        .map(|variant| format!("`{variant}`"))
                        .collect();
                    self.diagnostics.push(
                        Diagnostic::new(
                            "E0231",
                            format!(
                                "Non-exhaustive match on `{enum_name}`: missing {}",
                                missing.join(", ")
                            ),
                            Some(*span),
                        )
                        .with_help("Handle every enum variant, or add a final `_` arm."),
                    );
                }

                Some(result_type.unwrap_or(Type::Void))
            }
            Expr::Cast { expr, ty, span } => {
                let source = self.check_expr(expr)?;
                let target = self.resolve_type(ty)?;
                let scalar =
                    |t: &Type| matches!(t, Type::Int | Type::Float | Type::String | Type::Bool);
                if !scalar(&source) || !scalar(&target) {
                    self.diagnostics.push(
                        Diagnostic::new(
                            "E0214",
                            format!("Cannot convert `{source}` to `{target}`"),
                            Some(*span),
                        )
                        .with_help(
                            "`as` converts only between `Int`, `Float`, `String`, and `Bool`.",
                        ),
                    );
                    return None;
                }
                Some(target)
            }
        }
    }

    fn binary_result(&mut self, op: BinaryOp, left: Type, right: Type, span: Span) -> Option<Type> {
        use BinaryOp::*;

        match op {
            BinaryOp::Assign => Some(left),
            And | Or => {
                if left == Type::Bool && right == Type::Bool {
                    Some(Type::Bool)
                } else {
                    self.invalid_binary(op, left, right, span);
                    None
                }
            }
            Add => match (left.clone(), right.clone()) {
                (Type::Int, Type::Int) => Some(Type::Int),
                (Type::Float, Type::Float) => Some(Type::Float),
                (Type::String, Type::String) => Some(Type::String),
                _ => {
                    self.invalid_binary(op, left, right, span);
                    None
                }
            },
            Subtract | Multiply | Divide => {
                if left == right && left.is_numeric() {
                    Some(left)
                } else {
                    self.invalid_binary(op, left, right, span);
                    None
                }
            }
            Remainder => {
                if left == Type::Int && right == Type::Int {
                    Some(Type::Int)
                } else {
                    self.invalid_binary(op, left, right, span);
                    None
                }
            }
            Equal | NotEqual => {
                if left == right {
                    Some(Type::Bool)
                } else {
                    self.invalid_binary(op, left, right, span);
                    None
                }
            }
            Less | LessEqual | Greater | GreaterEqual => {
                if left == right && left.is_ordered() {
                    Some(Type::Bool)
                } else {
                    self.invalid_binary(op, left, right, span);
                    None
                }
            }
        }
    }

    fn invalid_binary(&mut self, op: BinaryOp, left: Type, right: Type, span: Span) {
        self.diagnostics.push(
            Diagnostic::new(
                "E0214",
                format!(
                    "Operator `{}` is not defined for `{left}` and `{right}`",
                    op.symbol()
                ),
                Some(span),
            )
            .with_help(binary_help(op)),
        );
    }

    fn resolve_type(&mut self, type_expr: &TypeExpr) -> Option<Type> {
        match type_expr {
            TypeExpr::Named { name, span } => {
                if let Some(ty) = Type::from_name(name) {
                    return Some(ty);
                }
                if self.type_params.contains(name) {
                    return Some(Type::Param(name.clone()));
                }
                if let Some(aliased) = self.type_aliases.get(name).cloned() {
                    if !self.aliases_in_progress.insert(name.clone()) {
                        self.diagnostics.push(
                            Diagnostic::new(
                                "E0261",
                                format!("Type alias `{name}` refers to itself"),
                                Some(*span),
                            )
                            .with_help("Break the cycle between aliases."),
                        );
                        return None;
                    }
                    let resolved = self.resolve_type(&aliased);
                    self.aliases_in_progress.remove(name);
                    return resolved;
                }
                if self.enums.contains_key(name) {
                    return Some(Type::Enum(name.clone()));
                }
                if !self.structs.contains_key(name) && self.declared_structures.contains(name) {
                    // Declared later in the file; fields are not needed to
                    // name the type here.
                    return Some(Type::Struct(name.clone()));
                }
                if self.structs.contains_key(name) {
                    if self
                        .struct_params
                        .get(name)
                        .is_some_and(|params| !params.is_empty())
                    {
                        self.diagnostics.push(
                            Diagnostic::new(
                                "E0254",
                                format!("Structure `{name}` needs type arguments"),
                                Some(*span),
                            )
                            .with_help(format!("Write `{name}[Int]` (or another concrete type).")),
                        );
                        return None;
                    }
                    return Some(Type::Struct(name.clone()));
                }
                self.diagnostics.push(
                    Diagnostic::new("E0219", format!("Unknown type `{name}`"), Some(*span))
                        .with_help("Built-in types are `Int`, `Float`, `String`, `Bool`, and `Void`; user-defined structures use their declared names."),
                );
                None
            }
            TypeExpr::TraitObject { name, span } => {
                if !self.traits.contains_key(name) {
                    self.diagnostics.push(
                        Diagnostic::new("E0246", format!("Unknown trait `{name}`"), Some(*span))
                            .with_help("Declare the trait with `trait Name { ... }` first."),
                    );
                    return None;
                }
                Some(Type::TraitObject(name.clone()))
            }
            TypeExpr::Generic { name, args, span } => {
                let mut resolved = Vec::new();
                for arg in args {
                    resolved.push(self.resolve_type(arg)?);
                }
                let Some(params) = self.struct_params.get(name) else {
                    self.diagnostics.push(
                        Diagnostic::new("E0219", format!("Unknown type `{name}`"), Some(*span))
                            .with_help("Declare the structure with `struct` first."),
                    );
                    return None;
                };
                if params.len() != resolved.len() {
                    self.diagnostics.push(
                        Diagnostic::new(
                            "E0255",
                            format!(
                                "Structure `{name}` expects {} type argument(s), found {}",
                                params.len(),
                                resolved.len()
                            ),
                            Some(*span),
                        )
                        .with_help("Check the structure declaration."),
                    );
                    return None;
                }
                Some(Type::Instance(name.clone(), resolved))
            }
            TypeExpr::Array { element, span } => {
                let element = self.resolve_type(element)?;
                if element == Type::Void {
                    self.diagnostics.push(Diagnostic::new(
                        "E0205",
                        "Array elements cannot be `Void`",
                        Some(*span),
                    ));
                    return None;
                }
                Some(Type::Array(Box::new(element)))
            }
            TypeExpr::Tuple { elements, span } => {
                let mut resolved = Vec::new();
                for element in elements {
                    let ty = self.resolve_type(element)?;
                    if ty == Type::Void {
                        self.diagnostics.push(Diagnostic::new(
                            "E0205",
                            "Tuple elements cannot be `Void`",
                            Some(*span),
                        ));
                        return None;
                    }
                    resolved.push(ty);
                }
                Some(Type::Tuple(resolved))
            }
            TypeExpr::Function {
                params,
                return_type,
                span: _,
            } => {
                let mut resolved = Vec::new();
                for param in params {
                    resolved.push(self.resolve_type(param)?);
                }
                let return_type = self.resolve_type(return_type)?;
                Some(Type::Function(resolved, Box::new(return_type)))
            }
            TypeExpr::Option { inner, span } => {
                let inner = self.resolve_type(inner)?;
                if inner == Type::Void {
                    self.diagnostics.push(Diagnostic::new(
                        "E0205",
                        "Option values cannot be `Void`",
                        Some(*span),
                    ));
                    return None;
                }
                Some(Type::Option(Box::new(inner)))
            }
            TypeExpr::Result { ok, error, span } => {
                let ok = self.resolve_type(ok)?;
                let error = self.resolve_type(error)?;
                if ok == Type::Void || error == Type::Void {
                    self.diagnostics.push(Diagnostic::new(
                        "E0205",
                        "`Result` parameters cannot be `Void`",
                        Some(*span),
                    ));
                    return None;
                }
                Some(Type::Result(Box::new(ok), Box::new(error)))
            }
            TypeExpr::Map { key, value, span } => {
                let key = self.resolve_type(key)?;
                let value = self.resolve_type(value)?;
                if !key.is_map_key() {
                    self.diagnostics.push(
                        Diagnostic::new(
                            "E0223",
                            format!("Map keys cannot have type `{key}`"),
                            Some(*span),
                        )
                        .with_help("Map keys must be `Int`, `String`, or `Bool`."),
                    );
                    return None;
                }
                if value == Type::Void {
                    self.diagnostics.push(Diagnostic::new(
                        "E0205",
                        "Map values cannot be `Void`",
                        Some(*span),
                    ));
                    return None;
                }
                Some(Type::Map(Box::new(key), Box::new(value)))
            }
        }
    }

    fn lookup_variable(&self, name: &str) -> Option<Type> {
        self.scopes
            .iter()
            .rev()
            .find_map(|scope| scope.get(name).cloned())
    }
}

fn is_reserved_builtin(name: &str) -> bool {
    matches!(name, "print" | "Ok" | "Err")
}

fn binary_help(op: BinaryOp) -> &'static str {
    use BinaryOp::*;
    match op {
        Add => "`+` requires two `Int`, two `Float`, or two `String` values.",
        Subtract | Multiply | Divide => {
            "Arithmetic requires both operands to have the same numeric type (`Int` or `Float`)."
        }
        Remainder => "`%` is defined only for two `Int` values.",
        Equal | NotEqual => "Both values must have exactly the same type.",
        Less | LessEqual | Greater | GreaterEqual => {
            "Ordered comparisons require two `Int`, two `Float`, or two `String` values."
        }
        And | Or => "Logical operators require two `Bool` values.",
        BinaryOp::Assign => "Assignment requires a matching target type.",
    }
}

fn block_guarantees_return(block: &Block) -> bool {
    block.statements.iter().any(stmt_guarantees_return)
}

fn stmt_guarantees_return(statement: &Stmt) -> bool {
    match statement {
        Stmt::Return { .. } => true,
        Stmt::If {
            then_block,
            else_block: Some(else_block),
            ..
        } => block_guarantees_return(then_block) && block_guarantees_return(else_block),
        _ => false,
    }
}

/// Check a method call on a structure through its registered
/// `Struct.method` implementation.
fn check_method_call(
    checker: &mut Checker,
    name: &str,
    method: &str,
    method_span: Span,
    args: &[Expr],
) -> Option<Type> {
    let key = format!("{name}.{method}");
    // Methods of module structures are registered as `alias.Struct.method`;
    // a unique suffix match makes them callable from the importing file.
    let qualified: Vec<(String, FunctionSignature)> = checker
        .functions
        .iter()
        .filter(|(candidate, _)| candidate.ends_with(&format!(".{key}")))
        .map(|(candidate, signature)| (candidate.clone(), signature.clone()))
        .collect();
    let found = match checker.functions.get(&key).cloned() {
        Some(signature) => Some(signature),
        None => match qualified.len() {
            1 => Some(qualified[0].1.clone()),
            0 => None,
            _ => {
                checker.diagnostics.push(
                    Diagnostic::new(
                        "E0250",
                        format!("Method `{method}` on `{name}` is ambiguous across modules"),
                        Some(method_span),
                    )
                    .with_help("Struct names are per module; rename one of the structures."),
                );
                for arg in args {
                    checker.check_expr(arg);
                }
                return None;
            }
        },
    };
    let Some(signature) = found else {
        checker.diagnostics.push(
            Diagnostic::new(
                "E0250",
                format!("Structure `{name}` has no method `{method}`"),
                Some(method_span),
            )
            .with_help("Declare a trait method and implement it for this structure."),
        );
        for arg in args {
            checker.check_expr(arg);
        }
        return None;
    };
    let expected = signature.params.len().saturating_sub(1);
    if args.len() != expected {
        checker.diagnostics.push(Diagnostic::new(
            "E0204",
            format!(
                "Method `{method}` expects {expected} {}, but {} {} provided",
                if expected == 1 {
                    "argument"
                } else {
                    "arguments"
                },
                args.len(),
                if args.len() == 1 { "was" } else { "were" }
            ),
            Some(method_span),
        ));
    }
    for (index, arg) in args.iter().enumerate() {
        let Some(found) = checker.check_expr(arg) else {
            continue;
        };
        if let Some((param_name, expected)) = signature.params.get(index + 1) {
            if found != *expected {
                checker.diagnostics.push(
                    Diagnostic::new(
                        "E0202",
                        format!(
                            "Argument {index} (`{param_name}`) of `{method}` expects `{expected}`, found `{found}`"
                        ),
                        Some(arg.span()),
                    )
                    .with_help("Method arguments must match the trait signature."),
                );
            }
        }
    }
    Some(signature.return_type)
}

/// `Ok(x)`, `Err(x)`, or `Some(x)` with exactly one argument.
fn constructor_payload(expr: &Expr) -> Option<(&'static str, &Expr)> {
    let Expr::Call { name, args, .. } = expr else {
        return None;
    };
    if args.len() != 1 {
        return None;
    }
    let constructor = match name.as_str() {
        "Ok" => "Ok",
        "Err" => "Err",
        "Some" => "Some",
        _ => return None,
    };
    Some((constructor, &args[0]))
}

/// True when a type mentions a generic parameter.
fn contains_type_param(ty: &Type) -> bool {
    match ty {
        Type::Param(_) => true,
        Type::Array(element) => contains_type_param(element),
        Type::Instance(_, args) => args.iter().any(contains_type_param),
        Type::Tuple(elements) => elements.iter().any(contains_type_param),
        Type::Map(key, value) | Type::Result(key, value) => {
            contains_type_param(key) || contains_type_param(value)
        }
        Type::Function(params, return_type) => {
            params.iter().any(contains_type_param) || contains_type_param(return_type)
        }
        _ => false,
    }
}

/// True when a type mentions the trait `Self` placeholder.
fn type_mentions_self(ty: &Type) -> bool {
    match ty {
        Type::Param(name) => name == "Self",
        Type::Array(element) | Type::Option(element) => type_mentions_self(element),
        Type::Tuple(elements) => elements.iter().any(type_mentions_self),
        Type::Map(key, value) | Type::Result(key, value) => {
            type_mentions_self(key) || type_mentions_self(value)
        }
        Type::Function(params, return_type) => {
            params.iter().any(type_mentions_self) || type_mentions_self(return_type)
        }
        Type::Instance(_, args) => args.iter().any(type_mentions_self),
        _ => false,
    }
}

/// A pattern that always matches: wildcard, binding, or a structure/tuple of
/// irrefutable patterns.
fn pattern_is_irrefutable(
    pattern: &Pattern,
    enums: &HashMap<String, HashMap<String, Vec<Type>>>,
) -> bool {
    match pattern {
        Pattern::Wildcard => true,
        // A bare name is refutable when it names a declared variant.
        Pattern::Binding(name) => {
            name != "Ok"
                && name != "Err"
                && !enums.values().any(|variants| variants.contains_key(name))
        }
        Pattern::Struct { fields, .. } => fields
            .iter()
            .all(|(_, pattern)| pattern_is_irrefutable(pattern, enums)),
        Pattern::Tuple(elements) => elements
            .iter()
            .all(|pattern| pattern_is_irrefutable(pattern, enums)),
        Pattern::Variant { .. } => false,
    }
}

/// Substitution mapping `Self` to the implementing structure.
fn self_param(declaration: &crate::ast::ImplDecl) -> HashMap<String, Type> {
    let mut substitution = HashMap::new();
    substitution.insert(
        "Self".to_owned(),
        Type::Struct(declaration.struct_name.clone()),
    );
    substitution
}

/// Unify a declared parameter type with an argument type, binding type
/// parameters. Type parameters in the argument position stay rigid.
fn unify_type(expected: &Type, found: &Type, substitution: &mut HashMap<String, Type>) -> bool {
    match expected {
        Type::Param(name) => match substitution.get(name).cloned() {
            Some(bound) => unify_type(&bound, found, substitution),
            None => {
                substitution.insert(name.clone(), found.clone());
                true
            }
        },
        Type::Array(element) => match found {
            Type::Array(found_element) => unify_type(element, found_element, substitution),
            _ => false,
        },
        Type::Instance(name, args) => match found {
            Type::Instance(found_name, found_args)
                if name == found_name && args.len() == found_args.len() =>
            {
                args.iter()
                    .zip(found_args)
                    .all(|(arg, found)| unify_type(arg, found, substitution))
            }
            _ => false,
        },
        Type::Tuple(elements) => match found {
            Type::Tuple(found_elements) if elements.len() == found_elements.len() => elements
                .iter()
                .zip(found_elements)
                .all(|(element, found)| unify_type(element, found, substitution)),
            _ => false,
        },
        Type::Map(key, value) => match found {
            Type::Map(found_key, found_value) => {
                unify_type(key, found_key, substitution)
                    && unify_type(value, found_value, substitution)
            }
            _ => false,
        },
        Type::Result(ok, error) => match found {
            Type::Result(found_ok, found_error) => {
                unify_type(ok, found_ok, substitution)
                    && unify_type(error, found_error, substitution)
            }
            _ => false,
        },
        Type::Function(params, return_type) => match found {
            Type::Function(found_params, found_return) if params.len() == found_params.len() => {
                params
                    .iter()
                    .zip(found_params)
                    .all(|(param, found)| unify_type(param, found, substitution))
                    && unify_type(return_type, found_return, substitution)
            }
            _ => false,
        },
        other => other == found,
    }
}

fn substitute_type(ty: &Type, substitution: &HashMap<String, Type>) -> Type {
    match ty {
        Type::Param(name) => substitution
            .get(name)
            .cloned()
            .unwrap_or_else(|| ty.clone()),
        Type::Array(element) => Type::Array(Box::new(substitute_type(element, substitution))),
        Type::Instance(name, args) => Type::Instance(
            name.clone(),
            args.iter()
                .map(|arg| substitute_type(arg, substitution))
                .collect(),
        ),
        Type::Tuple(elements) => Type::Tuple(
            elements
                .iter()
                .map(|element| substitute_type(element, substitution))
                .collect(),
        ),
        Type::Map(key, value) => Type::Map(
            Box::new(substitute_type(key, substitution)),
            Box::new(substitute_type(value, substitution)),
        ),
        Type::Result(ok, error) => Type::Result(
            Box::new(substitute_type(ok, substitution)),
            Box::new(substitute_type(error, substitution)),
        ),
        Type::Function(params, return_type) => Type::Function(
            params
                .iter()
                .map(|param| substitute_type(param, substitution))
                .collect(),
            Box::new(substitute_type(return_type, substitution)),
        ),
        other => other.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lexer::lex;
    use crate::parser::parse;

    fn diagnostics(source: &str) -> Vec<Diagnostic> {
        let tokens = lex(source).unwrap();
        let program = parse(&tokens).unwrap();
        check(&program).unwrap_err()
    }

    #[test]
    fn accepts_the_core_language() {
        let source = r#"
            fn add(a: Int, b: Int) -> Int {
                return a + b
            }
            let result: Int = add(2, 3)
            if result == 5 {
                print("ok")
            }
            for n in 0..3 {
                print(n)
            }
        "#;
        let tokens = lex(source).unwrap();
        let program = parse(&tokens).unwrap();
        assert!(check(&program).is_ok());
    }

    #[test]
    fn catches_undefined_variable_and_function() {
        let errors = diagnostics("print(missing)\nhello(1)");
        assert_eq!(errors[0].code, "E0201");
        assert!(errors.iter().any(|error| error.code == "E0203"));
    }

    #[test]
    fn catches_type_mismatches() {
        let errors = diagnostics(r#"let name: Int = "Ada""#);
        assert_eq!(errors[0].code, "E0202");
    }

    #[test]
    fn catches_variable_type_changes() {
        let errors = diagnostics("let x = 1\nx = true");
        assert_eq!(errors[0].code, "E0206");
    }

    #[test]
    fn catches_non_boolean_conditions() {
        let errors = diagnostics("if 1 { print(1) }");
        assert_eq!(errors[0].code, "E0215");
    }

    #[test]
    fn catches_missing_returns() {
        let errors = diagnostics("fn bad(x: Int) -> Int { if x > 0 { return 1 } }");
        assert_eq!(errors[0].code, "E0213");
    }

    #[test]
    fn accepts_if_else_that_returns_on_both_paths() {
        let tokens =
            lex("fn sign(x: Int) -> Int { if x >= 0 { return 1 } else { return -1 } }").unwrap();
        let program = parse(&tokens).unwrap();
        assert!(check(&program).is_ok());
    }

    #[test]
    fn rejects_global_access_from_functions() {
        let errors = diagnostics("let x = 1\nfn show() -> Void { print(x) }");
        assert_eq!(errors[0].code, "E0201");
    }

    #[test]
    fn detects_break_outside_loops() {
        let errors = diagnostics("break");
        assert_eq!(errors[0].code, "E0217");
    }
}
