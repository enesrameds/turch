use std::fmt;

/// The static type set of TURCH 0.2.0-beta, extended with user-defined
/// structures, arrays, tuples, and maps.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Type {
    Int,
    Float,
    String,
    Bool,
    Void,
    /// A generic type parameter such as `T` in `fn identity[T](x: T) -> T`.
    Param(String),
    Struct(String),
    /// An instantiated generic structure, e.g. `Box[Int]`.
    Instance(String, Vec<Type>),
    /// A trait object, e.g. `dyn Show`.
    TraitObject(String),
    Enum(String),
    Array(Box<Type>),
    Tuple(Vec<Type>),
    Map(Box<Type>, Box<Type>),
    Result(Box<Type>, Box<Type>),
    Option(Box<Type>),
    Function(Vec<Type>, Box<Type>),
}

impl Type {
    pub fn from_name(name: &str) -> Option<Type> {
        match name {
            "Int" => Some(Type::Int),
            "Float" => Some(Type::Float),
            "String" => Some(Type::String),
            "Bool" => Some(Type::Bool),
            "Void" => Some(Type::Void),
            _ => None,
        }
    }

    pub fn name(&self) -> String {
        match self {
            Type::Int => "Int".to_owned(),
            Type::Float => "Float".to_owned(),
            Type::String => "String".to_owned(),
            Type::Bool => "Bool".to_owned(),
            Type::Void => "Void".to_owned(),
            Type::Param(name) => name.clone(),
            Type::Struct(name) => name.clone(),
            Type::Instance(name, args) => format!(
                "{}[{}]",
                name,
                args.iter().map(Type::name).collect::<Vec<_>>().join(", ")
            ),
            Type::Enum(name) => name.clone(),
            Type::Array(element) => format!("[{}]", element.name()),
            Type::Tuple(elements) => {
                let parts: Vec<String> = elements.iter().map(|item| item.name()).collect();
                if parts.len() == 1 {
                    format!("({},)", parts[0])
                } else {
                    format!("({})", parts.join(", "))
                }
            }
            Type::Map(key, value) => format!("Map[{}, {}]", key.name(), value.name()),
            Type::Result(ok, error) => {
                format!("Result[{}, {}]", ok.name(), error.name())
            }
            Type::Option(inner) => format!("Option[{}]", inner.name()),
            Type::TraitObject(name) => format!("dyn {name}"),
            Type::Function(params, return_type) => {
                let parts: Vec<String> = params.iter().map(|item| item.name()).collect();
                format!("fn({}) -> {}", parts.join(", "), return_type.name())
            }
        }
    }

    pub fn display(&self) -> String {
        self.name()
    }

    pub fn is_numeric(&self) -> bool {
        matches!(self, Type::Int | Type::Float)
    }

    pub fn is_ordered(&self) -> bool {
        matches!(self, Type::Int | Type::Float | Type::String)
    }

    pub fn is_map_key(&self) -> bool {
        matches!(self, Type::Int | Type::String | Type::Bool)
    }
}

impl fmt::Display for Type {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.name())
    }
}
