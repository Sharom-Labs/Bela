//! The fields of the `Token` classes: SymPy's `_fields`, `defaults`,
//! `not_in_args` and `_construct_<field>` class attributes.

use super::CodegenClass;

/// A field's default value (SymPy's `defaults[field]`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldDefault {
    /// No default: the field must be given.
    Required,
    /// `none`.
    NoneToken,
    /// `Tuple()`.
    EmptyTuple,
    /// `untyped`.
    Untyped,
    /// `Integer(1)`.
    One,
    /// `false`.
    False,
}

/// How a field's value is constructed from the argument given
/// (`_construct_<field>`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ctor {
    /// No constructor: the value as given.
    Raw,
    /// `sympify`.
    Sympify,
    /// `_sympify`.
    StrictSympify,
    /// `String(arg)` (and its subclasses), or another token class:
    /// `Type(arg)`, `Variable(arg)`, `Label(arg)`, ...
    Class(CodegenClass),
    /// `String._construct_text`: a Python `str`.
    Text,
    /// `Integer(arg)`.
    Integer,
    /// `_mk_Tuple`: a `Tuple` of the items, `str`s made `String`s.
    MkTuple,
    /// `Tuple(*arg)`.
    TupleOf,
    /// A `CodeBlock` as is, else `CodeBlock(*arg)`.
    Body,
    /// `CodeBlock(*arg)`.
    BodyAlways,
    /// `For._construct_iterable`: an iterable, `_sympify`'d.
    Iterable,
    /// `FunctionPrototype._construct_parameters`: `Variable`s (declared,
    /// given or deduced).
    Parameters,
    /// `Subroutine._construct_parameters`: `Variable.deduced` of each.
    DeducedParameters,
    /// `struct._construct_declarations`: `Declaration` of each.
    Declarations,
    /// `fnodes._name`: the argument's `name`, else `String(arg)`.
    Name,
    /// `use._construct_rename`: `use_rename`s.
    Renames,
    /// `use._construct_only`: `use_rename`s and names.
    Only,
    /// `Module._construct_declarations`: a `CodeBlock`, `str`s made `Str`s.
    ModuleDeclarations,
    /// `true if arg else false`.
    Bool,
}

/// A field of a `Token` class.
#[derive(Clone, Copy, Debug)]
pub struct Field {
    pub name: &'static str,
    pub default: FieldDefault,
    pub ctor: Ctor,
}

macro_rules! f {
    ($name:literal, $default:expr, $ctor:expr $(,)?) => {
        Field {
            name: $name,
            default: $default,
            ctor: $ctor,
        }
    };
}

use Ctor as C;
use FieldDefault as D;

const NO_FIELDS: &[Field] = &[];
const TEXT: &[Field] = &[f!("text", D::Required, C::Text)];
const NODE: &[Field] = &[f!("attrs", D::EmptyTuple, C::MkTuple)];
const TYPE: &[Field] = &[f!("name", D::Required, C::Class(CodegenClass::String))];
const SIZED_INT: &[Field] = &[
    f!("name", D::Required, C::Class(CodegenClass::String)),
    f!("nbits", D::Required, C::Integer),
];
const FLOAT_TYPE: &[Field] = &[
    f!("name", D::Required, C::Class(CodegenClass::String)),
    f!("nbits", D::Required, C::Integer),
    f!("nmant", D::Required, C::Integer),
    f!("nexp", D::Required, C::Integer),
];
const VARIABLE: &[Field] = &[
    f!("symbol", D::Required, C::Sympify),
    f!("type", D::Untyped, C::Raw),
    f!("value", D::NoneToken, C::Sympify),
    f!("attrs", D::EmptyTuple, C::MkTuple),
];
const FUNCTION_PROTOTYPE: &[Field] = &[
    f!("return_type", D::Required, C::Class(CodegenClass::Type)),
    f!("name", D::Required, C::Class(CodegenClass::String)),
    f!("parameters", D::Required, C::Parameters),
    f!("attrs", D::EmptyTuple, C::MkTuple),
];
const FUNCTION_DEFINITION: &[Field] = &[
    f!("return_type", D::Required, C::Class(CodegenClass::Type)),
    f!("name", D::Required, C::Class(CodegenClass::String)),
    f!("parameters", D::Required, C::Parameters),
    f!("body", D::Required, C::Body),
    f!("attrs", D::EmptyTuple, C::MkTuple),
];
const STRUCT: &[Field] = &[
    f!("name", D::NoneToken, C::Class(CodegenClass::String)),
    f!("declarations", D::Required, C::Declarations),
];
const ARRAY_REDUCTION: &[Field] = &[
    f!("array", D::Required, C::Sympify),
    f!("dim", D::NoneToken, C::Sympify),
    f!("mask", D::NoneToken, C::Raw),
];
const NUMPY_REDUCTION: &[Field] = &[
    f!("array", D::Required, C::Raw),
    f!("axis", D::NoneToken, C::Sympify),
];

/// The fields of a `Token` class (`_fields`), empty for the other classes.
pub fn fields(c: CodegenClass) -> &'static [Field] {
    use CodegenClass as K;
    match c {
        K::String | K::QuotedString | K::Comment => TEXT,
        K::Node => NODE,
        K::Type | K::IntBaseType | K::FloatBaseType | K::ComplexBaseType => TYPE,
        K::SizedIntType | K::SignedIntType | K::UnsignedIntType => SIZED_INT,
        K::FloatType | K::ComplexType => FLOAT_TYPE,
        K::For => &[
            f!("target", D::Required, C::StrictSympify),
            f!("iterable", D::Required, C::Iterable),
            f!("body", D::Required, C::Body),
        ],
        K::Attribute => &[
            f!("name", D::Required, C::Class(CodegenClass::String)),
            f!("parameters", D::EmptyTuple, C::MkTuple),
        ],
        K::Variable | K::Pointer => VARIABLE,
        K::Element => &[
            f!("symbol", D::Required, C::Sympify),
            f!("indices", D::Required, C::TupleOf),
            f!("strides", D::NoneToken, C::TupleOf),
            f!("offset", D::NoneToken, C::Sympify),
        ],
        K::Declaration => &[f!(
            "variable",
            D::Required,
            C::Class(CodegenClass::Variable)
        )],
        K::While => &[
            f!("condition", D::Required, C::StrictSympify),
            f!("body", D::Required, C::Body),
        ],
        K::Scope => &[f!("body", D::Required, C::Body)],
        K::Stream => &[f!("name", D::Required, C::Class(CodegenClass::String))],
        K::Print => &[
            f!("print_args", D::Required, C::MkTuple),
            f!(
                "format_string",
                D::NoneToken,
                C::Class(CodegenClass::QuotedString),
            ),
            f!("file", D::NoneToken, C::Class(CodegenClass::Stream)),
        ],
        K::FunctionPrototype => FUNCTION_PROTOTYPE,
        K::FunctionDefinition => FUNCTION_DEFINITION,
        K::Return => &[f!("return", D::Required, C::StrictSympify)],
        K::FunctionCall => &[
            f!("name", D::Required, C::Class(CodegenClass::String)),
            f!("function_args", D::Required, C::TupleOf),
        ],
        K::Raise => &[f!("exception", D::Required, C::Raw)],
        K::RuntimeError => &[f!("message", D::Required, C::Class(CodegenClass::String))],
        K::Label => &[
            f!("name", D::Required, C::Class(CodegenClass::String)),
            f!("body", D::NoneToken, C::Body),
        ],
        K::Goto => &[f!("label", D::Required, C::Class(CodegenClass::Label))],
        K::Struct | K::Union => STRUCT,
        K::Using => &[
            f!("type", D::Required, C::Class(CodegenClass::Type)),
            f!("alias", D::NoneToken, C::Class(CodegenClass::String)),
        ],
        K::Program => &[
            f!("name", D::Required, C::Class(CodegenClass::String)),
            f!("body", D::Required, C::BodyAlways),
        ],
        K::UseRename => &[
            f!("local", D::Required, C::Class(CodegenClass::String)),
            f!("original", D::Required, C::Class(CodegenClass::String)),
        ],
        K::Use => &[
            f!("namespace", D::Required, C::Name),
            f!("rename", D::NoneToken, C::Renames),
            f!("only", D::NoneToken, C::Only),
        ],
        K::Module => &[
            f!("name", D::Required, C::Class(CodegenClass::String)),
            f!("declarations", D::EmptyTuple, C::ModuleDeclarations),
            f!("definitions", D::Required, C::BodyAlways),
        ],
        K::Subroutine => &[
            f!("name", D::Required, C::Class(CodegenClass::String)),
            f!("parameters", D::Required, C::DeducedParameters),
            f!("body", D::Required, C::Body),
            f!("attrs", D::EmptyTuple, C::MkTuple),
        ],
        K::SubroutineCall => &[
            f!("name", D::Required, C::Name),
            f!("subroutine_args", D::Required, C::MkTuple),
        ],
        K::Do => &[
            f!("body", D::Required, C::BodyAlways),
            f!("counter", D::Required, C::Sympify),
            f!("first", D::Required, C::Sympify),
            f!("last", D::Required, C::Sympify),
            f!("step", D::One, C::Sympify),
            f!("concurrent", D::False, C::Bool),
        ],
        K::ArrayConstructor => &[f!("elements", D::Required, C::MkTuple)],
        K::ImpliedDoLoop => &[
            f!("expr", D::Required, C::Sympify),
            f!("counter", D::Required, C::Sympify),
            f!("first", D::Required, C::Sympify),
            f!("last", D::Required, C::Sympify),
            f!("step", D::One, C::Sympify),
        ],
        K::GoTo => &[
            f!("labels", D::Required, C::MkTuple),
            f!("expr", D::NoneToken, C::Sympify),
        ],
        K::FortranReturn => &[f!("return_value", D::NoneToken, C::Sympify)],
        K::SumF | K::ProductF => ARRAY_REDUCTION,
        K::NumExprEvaluate => &[f!("expr", D::Required, C::Raw)],
        K::Amin | K::Amax => NUMPY_REDUCTION,
        K::MatrixSolve => &[
            f!("matrix", D::Required, C::Sympify),
            f!("vector", D::Required, C::Sympify),
        ],
        K::CodegenAST
        | K::Token
        | K::BreakToken
        | K::ContinueToken
        | K::NoneToken
        | K::Assignment
        | K::AddAugmentedAssignment
        | K::SubAugmentedAssignment
        | K::MulAugmentedAssignment
        | K::DivAugmentedAssignment
        | K::ModAugmentedAssignment
        | K::CodeBlock
        | K::CommaOperator
        | K::PreDecrement
        | K::PostDecrement
        | K::PreIncrement
        | K::PostIncrement
        | K::Extent
        | K::List
        | K::PyList
        | K::Literal
        | K::LiteralSp
        | K::LiteralDp => NO_FIELDS,
    }
}

/// The index of `name` among the fields of `c`.
pub fn field_index(c: CodegenClass, name: &str) -> Option<usize> {
    fields(c).iter().position(|f| f.name == name)
}

/// SymPy's `indented_args`: the fields `_sympyrepr` prints indented.
pub fn is_indented(field: &str) -> bool {
    field == "body"
}

/// The fields that are not arguments (`not_in_args`): `String.text`.
pub fn in_args(c: CodegenClass) -> bool {
    !c.is_string()
}

/// The defaults of `c` in SymPy's `defaults` dict order.
pub fn defaults_order(c: CodegenClass) -> Vec<&'static Field> {
    use CodegenClass as K;
    let fs = fields(c);
    // `Variable.defaults` is `Node.defaults` updated: `attrs` first.
    let order: &[&str] = match c {
        K::Variable | K::Pointer => &["attrs", "type", "value"],
        _ => &[],
    };
    if order.is_empty() {
        return fs
            .iter()
            .filter(|f| f.default != FieldDefault::Required)
            .collect();
    }
    order
        .iter()
        .filter_map(|n| fs.iter().find(|f| f.name == *n))
        .collect()
}
