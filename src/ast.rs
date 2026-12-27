use crate::token::Span;

#[derive(Clone, Debug, PartialEq)]
pub struct StdlibImport {
    pub name: String,
    pub alias: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Program {
    pub items: Vec<Item>,
    pub modules: Vec<Module>,
    pub stdlib: Vec<StdlibImport>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Module {
    pub alias: String,
    pub path: String,
    pub program: Box<Program>,
    /// Module source text, for diagnostics (spans are relative to it).
    pub source: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Item {
    Import(Import),
    Struct(StructDecl),
    Enum(EnumDecl),
    Function(FunctionDecl),
    Trait(TraitDecl),
    Impl(ImplDecl),
    TypeAlias(TypeAliasDecl),
    Statement(Stmt),
}

/// `type Name = Type` - a program-wide type alias.
#[derive(Clone, Debug, PartialEq)]
pub struct TypeAliasDecl {
    pub name: String,
    pub name_span: Span,
    pub ty: TypeExpr,
    pub span: Span,
}

/// A trait: a named contract of methods taking `self`.
#[derive(Clone, Debug, PartialEq)]
pub struct TraitDecl {
    pub name: String,
    pub name_span: Span,
    /// Associated type names, e.g. `type Item`.
    pub associated: Vec<(String, Span)>,
    pub methods: Vec<TraitMethod>,
    pub span: Span,
}

/// One method signature inside a trait declaration.
#[derive(Clone, Debug, PartialEq)]
pub struct TraitMethod {
    pub name: String,
    pub name_span: Span,
    /// Parameters after `self`, each with an explicit type.
    pub params: Vec<Param>,
    pub return_type: TypeExpr,
    /// Optional default implementation used when an `impl` omits the method.
    pub body: Option<Block>,
    pub span: Span,
}

/// `impl Trait for Struct { ... }`
#[derive(Clone, Debug, PartialEq)]
pub struct ImplDecl {
    pub trait_name: String,
    pub trait_span: Span,
    pub struct_name: String,
    pub struct_span: Span,
    /// Associated type bindings, e.g. `type Item = Int`.
    pub associated: Vec<(String, TypeExpr, Span)>,
    /// Methods, each with `self` as its first parameter.
    pub methods: Vec<FunctionDecl>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FunctionDecl {
    pub name: String,
    pub name_span: Span,
    /// Declared type parameters, e.g. `[T, U]` in `fn f[T, U](...)`.
    pub type_params: Vec<TypeParam>,
    pub params: Vec<Param>,
    pub return_type: TypeExpr,
    pub body: Block,
    pub span: Span,
}

/// One generic type parameter with its source location.
#[derive(Clone, Debug, PartialEq)]
pub struct TypeParam {
    pub name: String,
    pub span: Span,
    /// Trait bounds, e.g. `T: Show + Scale`.
    pub bounds: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Param {
    pub name: String,
    pub name_span: Span,
    pub ty: TypeExpr,
}

#[derive(Clone, Debug, PartialEq)]
pub struct StructDecl {
    pub name: String,
    pub name_span: Span,
    /// Declared type parameters, e.g. `[T]` in `struct Box[T]`.
    pub type_params: Vec<TypeParam>,
    pub fields: Vec<FieldDecl>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Import {
    pub module: String,
    pub alias: String,
    pub path_span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct EnumDecl {
    pub name: String,
    pub name_span: Span,
    pub variants: Vec<EnumVariantDecl>,
    pub span: Span,
}

/// One enum variant, optionally carrying payload types.
#[derive(Clone, Debug, PartialEq)]
pub struct EnumVariantDecl {
    pub name: String,
    pub name_span: Span,
    /// Payload types; empty for a bare variant.
    pub payload: Vec<TypeExpr>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Pattern {
    /// `Variant`, `Variant(pattern, ...)` - the fields may nest.
    Variant {
        variant: String,
        fields: Vec<Pattern>,
    },
    /// `_` - matches anything, binds nothing.
    Wildcard,
    /// `name` - matches anything, binds the value.
    Binding(String),
    /// `Point { x, y: pattern }` - structure destructuring.
    Struct {
        name: String,
        fields: Vec<(String, Pattern)>,
    },
    /// `(a, b)` - tuple destructuring.
    Tuple(Vec<Pattern>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct MatchArm {
    pub pattern: Pattern,
    pub pattern_span: Span,
    /// Optional `if condition` guard.
    pub guard: Option<Expr>,
    pub body: Expr,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FieldDecl {
    pub name: String,
    pub name_span: Span,
    pub ty: TypeExpr,
}

#[derive(Clone, Debug, PartialEq)]
pub enum TypeExpr {
    Named {
        name: String,
        span: Span,
    },
    /// `Box[Int]` - a parameterized structure type.
    Generic {
        name: String,
        args: Vec<TypeExpr>,
        span: Span,
    },
    /// `dyn Trait` - a trait object.
    TraitObject {
        name: String,
        span: Span,
    },
    Array {
        element: Box<TypeExpr>,
        span: Span,
    },
    Tuple {
        elements: Vec<TypeExpr>,
        span: Span,
    },
    Map {
        key: Box<TypeExpr>,
        value: Box<TypeExpr>,
        span: Span,
    },
    Result {
        ok: Box<TypeExpr>,
        error: Box<TypeExpr>,
        span: Span,
    },
    Option {
        inner: Box<TypeExpr>,
        span: Span,
    },
    Function {
        params: Vec<TypeExpr>,
        return_type: Box<TypeExpr>,
        span: Span,
    },
}

impl TypeExpr {
    pub fn span(&self) -> Span {
        match self {
            TypeExpr::Named { span, .. }
            | TypeExpr::Generic { span, .. }
            | TypeExpr::TraitObject { span, .. }
            | TypeExpr::Array { span, .. }
            | TypeExpr::Tuple { span, .. }
            | TypeExpr::Map { span, .. }
            | TypeExpr::Result { span, .. }
            | TypeExpr::Option { span, .. }
            | TypeExpr::Function { span, .. } => *span,
        }
    }

    pub fn is_void(&self) -> bool {
        matches!(self, TypeExpr::Named { name, .. } if name == "Void")
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Block {
    pub statements: Vec<Stmt>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Stmt {
    Let {
        name: String,
        name_span: Span,
        ty: Option<TypeExpr>,
        value: Expr,
        span: Span,
    },
    Assign {
        name: String,
        name_span: Span,
        value: Expr,
        span: Span,
    },
    If {
        condition: Expr,
        then_block: Block,
        else_block: Option<Block>,
        span: Span,
    },
    While {
        condition: Expr,
        body: Block,
        span: Span,
    },
    For {
        variable: String,
        variable_span: Span,
        start: Expr,
        end: Expr,
        body: Block,
        span: Span,
    },
    ForEach {
        variable: String,
        variable_span: Span,
        iterable: Expr,
        body: Block,
        span: Span,
    },
    Return {
        value: Option<Expr>,
        span: Span,
    },
    Break {
        span: Span,
    },
    Continue {
        span: Span,
    },
    Expr {
        expr: Expr,
        span: Span,
    },
}

impl Stmt {
    pub fn span(&self) -> Span {
        match self {
            Stmt::Let { span, .. }
            | Stmt::Assign { span, .. }
            | Stmt::If { span, .. }
            | Stmt::While { span, .. }
            | Stmt::For { span, .. }
            | Stmt::ForEach { span, .. }
            | Stmt::Return { span, .. }
            | Stmt::Break { span }
            | Stmt::Continue { span }
            | Stmt::Expr { span, .. } => *span,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Expr {
    Int {
        value: i64,
        span: Span,
    },
    Float {
        value: f64,
        span: Span,
    },
    String {
        value: String,
        span: Span,
    },
    Bool {
        value: bool,
        span: Span,
    },
    Var {
        name: String,
        span: Span,
    },
    Unary {
        op: UnaryOp,
        operand: Box<Expr>,
        span: Span,
    },
    Binary {
        left: Box<Expr>,
        op: BinaryOp,
        right: Box<Expr>,
        span: Span,
    },
    Call {
        name: String,
        name_span: Span,
        args: Vec<Expr>,
        span: Span,
    },
    StructLiteral {
        name: String,
        name_span: Span,
        fields: Vec<(String, Span, Expr)>,
        span: Span,
    },
    FieldAccess {
        object: Box<Expr>,
        field: String,
        field_span: Span,
        span: Span,
    },
    /// `receiver.method(args)` - static dispatch through a trait implementation.
    MethodCall {
        receiver: Box<Expr>,
        method: String,
        method_span: Span,
        args: Vec<Expr>,
        span: Span,
    },
    Index {
        collection: Box<Expr>,
        index: Box<Expr>,
        span: Span,
    },
    Array {
        elements: Vec<Expr>,
        span: Span,
    },
    Tuple {
        elements: Vec<Expr>,
        span: Span,
    },
    Map {
        entries: Vec<(Expr, Expr)>,
        span: Span,
    },
    Cast {
        expr: Box<Expr>,
        ty: TypeExpr,
        span: Span,
    },
    EnumVariant {
        enum_name: String,
        variant: String,
        args: Vec<Expr>,
        span: Span,
    },
    Match {
        value: Box<Expr>,
        arms: Vec<MatchArm>,
        span: Span,
    },
    Try {
        expr: Box<Expr>,
        span: Span,
    },
    Closure {
        params: Vec<Param>,
        return_type: TypeExpr,
        body: Block,
        span: Span,
    },
}

impl Expr {
    pub fn span(&self) -> Span {
        match self {
            Expr::Int { span, .. }
            | Expr::Float { span, .. }
            | Expr::String { span, .. }
            | Expr::Bool { span, .. }
            | Expr::Var { span, .. }
            | Expr::Unary { span, .. }
            | Expr::Binary { span, .. }
            | Expr::Call { span, .. }
            | Expr::StructLiteral { span, .. }
            | Expr::FieldAccess { span, .. }
            | Expr::MethodCall { span, .. }
            | Expr::Index { span, .. }
            | Expr::Array { span, .. }
            | Expr::Tuple { span, .. }
            | Expr::Map { span, .. }
            | Expr::Cast { span, .. }
            | Expr::EnumVariant { span, .. }
            | Expr::Match { span, .. }
            | Expr::Try { span, .. }
            | Expr::Closure { span, .. } => *span,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnaryOp {
    Negate,
    Not,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BinaryOp {
    Assign,
    Add,
    Subtract,
    Multiply,
    Divide,
    Remainder,
    Equal,
    NotEqual,
    Less,
    LessEqual,
    Greater,
    GreaterEqual,
    And,
    Or,
}

impl BinaryOp {
    pub fn symbol(self) -> &'static str {
        match self {
            BinaryOp::Add => "+",
            BinaryOp::Assign => "=",
            BinaryOp::Subtract => "-",
            BinaryOp::Multiply => "*",
            BinaryOp::Divide => "/",
            BinaryOp::Remainder => "%",
            BinaryOp::Equal => "==",
            BinaryOp::NotEqual => "!=",
            BinaryOp::Less => "<",
            BinaryOp::LessEqual => "<=",
            BinaryOp::Greater => ">",
            BinaryOp::GreaterEqual => ">=",
            BinaryOp::And => "&&",
            BinaryOp::Or => "||",
        }
    }
}
