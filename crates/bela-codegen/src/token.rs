//! Constructing the codegen classes: `Token.__new__` (each field's value
//! from the argument given, through its `_construct_<field>`, or its
//! default), and the constructors of the other classes (`Assignment`,
//! `CodeBlock`, `Extent`, ...).
//!
//! The arguments come from Python as [`Arg`]s, which keep what the
//! constructors look at: whether a value is a `str`, `None`, a Python
//! sequence, or a SymPy object. What only Python can do (parsing a `str`,
//! iterating a SymPy object) is asked of the [`Env`].
#[allow(unused_imports)]
use crate::prelude::*;

use super::fields::{self, Ctor, Field, FieldDefault};
use super::{CodegenClass, codegen_class};
use crate::expr::{Compound, Context, Expr, Node, Special};
use crate::{Error, Result};

/// An argument of a constructor, as Python gave it.
#[derive(Clone, Debug)]
pub enum Arg {
    /// `None`.
    None,
    /// A SymPy object, or a number converted to one.
    Expr(Expr),
    /// A `str`.
    Str(String),
    /// A `bool`.
    Bool(bool),
    /// A Python sequence or other iterable that isn't a SymPy object (a
    /// `list`, `tuple`, `set`, generator, `range`, ...), its items.
    Seq(Vec<Arg>),
    /// Anything else, by its type name.
    Other(String),
}

impl Arg {
    /// `arg == None` (`none` compares equal to `None`).
    fn is_none(&self) -> bool {
        match self {
            Arg::None => true,
            Arg::Expr(e) => is_none_token(e),
            _ => false,
        }
    }

    /// The Python type name, for error messages.
    fn type_name(&self) -> String {
        match self {
            Arg::None => "NoneType".into(),
            Arg::Expr(e) => crate::order::class_name(e).into(),
            Arg::Str(_) => "str".into(),
            Arg::Bool(_) => "bool".into(),
            Arg::Seq(_) => "list".into(),
            Arg::Other(t) => t.clone(),
        }
    }
}

/// What the constructors need from Python.
pub trait Env {
    /// `sympify(s)` of a `str`.
    fn sympify_str(&self, s: &str) -> Result<Expr>;
    /// The items of `iter(e)`, or None if `e` isn't iterable.
    fn iterate(&self, e: &Expr) -> Result<Option<Vec<Expr>>>;
}

/// An [`Env`] without Python: strings are names, and the iterable objects
/// are the tuples and code blocks.
pub struct CoreEnv;

impl Env for CoreEnv {
    fn sympify_str(&self, s: &str) -> Result<Expr> {
        Ok(Context::global().symbol(s))
    }

    fn iterate(&self, e: &Expr) -> Result<Option<Vec<Expr>>> {
        Ok(match e.node() {
            Node::Compound(Compound::Tuple, a) => Some(a.to_vec()),
            Node::Compound(_, a)
                if codegen_class(e)
                    .is_some_and(|c| c == CodegenClass::CodeBlock || c.is_list()) =>
            {
                Some(a.to_vec())
            }
            _ => None,
        })
    }
}

/// Why a constructor failed: an error of the core, or SymPy's `TypeError`
/// for an object that can't be assigned to, whose message names its
/// Python class.
#[derive(Clone, Debug)]
pub enum CgError {
    Core(Error),
    /// `TypeError("Cannot assign to lhs of type %s." % type(lhs))`.
    CannotAssign(Expr),
}

impl From<Error> for CgError {
    fn from(e: Error) -> Self {
        CgError::Core(e)
    }
}

pub type CgResult<T> = std::result::Result<T, CgError>;

fn type_error(m: impl Into<String>) -> CgError {
    CgError::Core(Error::Type(m.into()))
}

fn value_error(m: impl Into<String>) -> CgError {
    CgError::Core(Error::InvalidArgument(m.into()))
}

/// Whether `e` is `none`.
pub fn is_none_token(e: &Expr) -> bool {
    codegen_class(e) == Some(CodegenClass::NoneToken)
}

fn is_dummy(e: &Expr) -> bool {
    matches!(e.node(), Node::Symbol(s) if s.dummy_index().is_some())
}

/// Whether `e` is an instance of `c` (`isinstance(e, c)`).
pub fn is_instance(e: &Expr, c: CodegenClass) -> bool {
    codegen_class(e).is_some_and(|k| k.is_subclass(c))
}

/// A field's value: an expression, or `String.text`.
#[derive(Clone, Debug)]
pub enum Value {
    Expr(Expr),
    Text(String),
}

/// Construct an instance of `c` from the arguments given to `c(*args,
/// **kwargs)`.
pub fn new(
    ctx: &Context,
    c: CodegenClass,
    args: Vec<Arg>,
    kwargs: Vec<(String, Arg)>,
    env: &dyn Env,
) -> CgResult<Expr> {
    crate::metadata::install();
    use CodegenClass as K;
    let b = Builder { ctx, env };
    if c.is_token() && !matches!(c, K::MatrixSolve) || c == K::MatrixSolve {
        return b.token(c, args, kwargs);
    }
    if let Some((k, _)) = kwargs.first() {
        return Err(type_error(format!(
            "{}.__new__() got an unexpected keyword argument '{k}'",
            c.name()
        )));
    }
    match c {
        _ if c.is_assignment() => {
            if args.len() != 2 {
                return Err(type_error(format!(
                    "AssignmentBase.__new__() takes 3 positional arguments but {} were given",
                    args.len() + 1
                )));
            }
            let mut it = args.into_iter();
            let lhs = b.strict(it.next().unwrap())?;
            let rhs = b.strict(it.next().unwrap())?;
            b.assignment(c, lhs, rhs)
        }
        K::CodeBlock => {
            let items = args
                .into_iter()
                .map(|a| b.basic(a))
                .collect::<CgResult<Vec<_>>>()?;
            Ok(ctx.codegen(K::CodeBlock, items))
        }
        K::CommaOperator | K::List | K::PyList => {
            let items = args
                .into_iter()
                .map(|a| b.sympify(a))
                .collect::<CgResult<Vec<_>>>()?;
            Ok(ctx.codegen(c, items))
        }
        K::Extent => b.extent(args),
        _ if c.is_literal() => {
            // `Float(value)`.
            let [a] = <[Arg; 1]>::try_from(args)
                .map_err(|_| type_error(format!("{}() takes one argument", c.name())))?;
            let v = b.sympify(a)?;
            let f = match v.as_number() {
                Some(crate::Number::Float(_)) => v,
                Some(n) => ctx.number(crate::Number::Float(n.to_float(53))),
                None => {
                    return Err(type_error(format!(
                        "Cannot convert {} to Float",
                        crate::display::to_str(&v)
                    )));
                }
            };
            Ok(ctx.codegen(c, vec![f]))
        }
        _ => {
            let items = args
                .into_iter()
                .map(|a| b.basic(a))
                .collect::<CgResult<Vec<_>>>()?;
            Ok(ctx.codegen(c, items))
        }
    }
}

struct Builder<'a> {
    ctx: &'a Context,
    env: &'a dyn Env,
}

impl Builder<'_> {
    /// `Token.__new__(c, *args, **kwargs)`.
    fn token(&self, c: CodegenClass, args: Vec<Arg>, kwargs: Vec<(String, Arg)>) -> CgResult<Expr> {
        // Pass through existing instances when given as sole argument.
        if args.len() == 1
            && kwargs.is_empty()
            && let Arg::Expr(e) = &args[0]
            && is_instance(e, c)
        {
            return Ok(e.clone());
        }
        let fs = fields::fields(c);
        if args.len() > fs.len() {
            return Err(value_error(format!(
                "Too many arguments ({}), expected at most {}",
                args.len(),
                fs.len()
            )));
        }
        let mut kwargs = kwargs;
        let n = args.len();
        let mut values = Vec::with_capacity(fs.len());
        for (f, a) in fs.iter().zip(args) {
            if kwargs.iter().any(|(k, _)| k == f.name) {
                return Err(type_error(format!(
                    "Got multiple values for attribute '{}'",
                    f.name
                )));
            }
            values.push(self.construct(c, f, a)?);
        }
        for f in &fs[n..] {
            let a = if let Some(i) = kwargs.iter().position(|(k, _)| k == f.name) {
                kwargs.remove(i).1
            } else if f.default != FieldDefault::Required {
                Arg::Expr(self.ctx.default_value(f.default))
            } else {
                return Err(type_error(format!(
                    "No value for '{}' given and attribute has no default",
                    f.name
                )));
            };
            values.push(self.construct(c, f, a)?);
        }
        if !kwargs.is_empty() {
            let names: Vec<&str> = kwargs.iter().map(|(k, _)| k.as_str()).collect();
            return Err(value_error(format!(
                "Unknown keyword arguments: {}",
                names.join(" ")
            )));
        }
        Ok(self.assemble(c, values))
    }

    /// The node of `c` with the field values `values`.
    fn assemble(&self, c: CodegenClass, values: Vec<Value>) -> Expr {
        let args = values
            .into_iter()
            .map(|v| match v {
                Value::Expr(e) => e,
                Value::Text(t) => self.ctx.str_atom(&t),
            })
            .collect();
        if c == CodegenClass::MatrixSolve {
            return bela_matrices::expressions::raw(
                self.ctx,
                bela_matrices::MatClass::MatrixSolve,
                args,
            );
        }
        self.ctx.codegen(c, args)
    }

    /// `Token._construct(attr, arg)`.
    fn construct(&self, c: CodegenClass, f: &Field, a: Arg) -> CgResult<Value> {
        if a.is_none() {
            // `cls.defaults.get(attr, none)`
            let d = match f.default {
                FieldDefault::Required => FieldDefault::NoneToken,
                d => d,
            };
            return Ok(Value::Expr(self.ctx.default_value(d)));
        }
        if let Arg::Expr(e) = &a
            && is_dummy(e)
        {
            // SymPy's replace uses Dummy instances.
            return Ok(Value::Expr(e.clone()));
        }
        let _ = c;
        if f.ctor == Ctor::Text {
            return match a {
                Arg::Str(s) => Ok(Value::Text(s)),
                _ => Err(type_error("Argument text is not a string type.")),
            };
        }
        self.ctor(f.ctor, a).map(Value::Expr)
    }

    /// The value `ctor` constructs from `a`.
    fn ctor(&self, ctor: Ctor, a: Arg) -> CgResult<Expr> {
        use CodegenClass as K;
        let ctx = self.ctx;
        match ctor {
            Ctor::Raw => self.basic(a),
            Ctor::Sympify => self.sympify(a),
            Ctor::StrictSympify => self.strict(a),
            Ctor::Class(k) => self.call(k, a),
            Ctor::Text => unreachable!("handled by construct"),
            Ctor::Integer => self.integer(a),
            Ctor::MkTuple => {
                let items = self
                    .iter(a)?
                    .into_iter()
                    .map(|x| match x {
                        Arg::Str(s) => Ok(ctx.codegen_string(K::String, &s)),
                        x => self.sympify(x),
                    })
                    .collect::<CgResult<Vec<_>>>()?;
                Ok(ctx.tuple_(items))
            }
            Ctor::TupleOf => {
                let items = self
                    .iter(a)?
                    .into_iter()
                    .map(|x| self.sympify(x))
                    .collect::<CgResult<Vec<_>>>()?;
                Ok(ctx.tuple_(items))
            }
            Ctor::Body => match &a {
                Arg::Expr(e) if is_instance(e, K::CodeBlock) => Ok(e.clone()),
                _ => self.code_block(a),
            },
            Ctor::BodyAlways => self.code_block(a),
            Ctor::Iterable => match a {
                Arg::Seq(items) => {
                    let items = items
                        .into_iter()
                        .map(|x| self.strict(x))
                        .collect::<CgResult<Vec<_>>>()?;
                    Ok(ctx.tuple_(items))
                }
                Arg::Expr(e) if self.env.iterate(&e)?.is_some() => Ok(e),
                _ => Err(type_error("iterable must be an iterable")),
            },
            Ctor::Parameters => {
                let items = self
                    .iter(a)?
                    .into_iter()
                    .map(|x| match &x {
                        Arg::Expr(e) if is_instance(e, K::Declaration) => Ok(e.args()[0].clone()),
                        Arg::Expr(e) if is_instance(e, K::Variable) => Ok(e.clone()),
                        _ => self.deduced(K::Variable, x, Arg::None, None, true),
                    })
                    .collect::<CgResult<Vec<_>>>()?;
                Ok(ctx.tuple_(items))
            }
            Ctor::DeducedParameters => {
                let items = self
                    .iter(a)?
                    .into_iter()
                    .map(|x| self.deduced(K::Variable, x, Arg::None, None, true))
                    .collect::<CgResult<Vec<_>>>()?;
                Ok(ctx.tuple_(items))
            }
            Ctor::Declarations => {
                let items = self
                    .iter(a)?
                    .into_iter()
                    .map(|x| self.call(K::Declaration, x))
                    .collect::<CgResult<Vec<_>>>()?;
                Ok(ctx.tuple_(items))
            }
            Ctor::Name => self.name(a),
            Ctor::Renames => {
                let items = self
                    .iter(a)?
                    .into_iter()
                    .map(|x| match x {
                        Arg::Expr(e) if is_instance(&e, K::UseRename) => Ok(e),
                        x => {
                            let parts = self.iter(x)?;
                            self.build(K::UseRename, parts)
                        }
                    })
                    .collect::<CgResult<Vec<_>>>()?;
                Ok(ctx.tuple_(items))
            }
            Ctor::Only => {
                let items = self
                    .iter(a)?
                    .into_iter()
                    .map(|x| match x {
                        Arg::Expr(e) if is_instance(&e, K::UseRename) => Ok(e),
                        x => self.name(x),
                    })
                    .collect::<CgResult<Vec<_>>>()?;
                Ok(ctx.tuple_(items))
            }
            Ctor::ModuleDeclarations => {
                let items = self
                    .iter(a)?
                    .into_iter()
                    .map(|x| match x {
                        Arg::Str(s) => Ok(ctx.str_atom(&s)),
                        x => self.basic(x),
                    })
                    .collect::<CgResult<Vec<_>>>()?;
                Ok(ctx.codegen(K::CodeBlock, items))
            }
            Ctor::Bool => Ok(ctx.special(if self.truthy(&a)? {
                Special::True
            } else {
                Special::False
            })),
        }
    }

    /// `k(a)`.
    fn call(&self, k: CodegenClass, a: Arg) -> CgResult<Expr> {
        self.build(k, vec![a])
    }

    fn build(&self, k: CodegenClass, args: Vec<Arg>) -> CgResult<Expr> {
        new(self.ctx, k, args, vec![], self.env)
    }

    /// `CodeBlock(*a)`.
    fn code_block(&self, a: Arg) -> CgResult<Expr> {
        let items = self.iter(a)?;
        self.build(CodegenClass::CodeBlock, items)
    }

    /// The items of `iter(a)`.
    fn iter(&self, a: Arg) -> CgResult<Vec<Arg>> {
        match a {
            Arg::Seq(items) => Ok(items),
            Arg::Str(s) => Ok(s.chars().map(|c| Arg::Str(c.to_string())).collect()),
            Arg::Expr(e) => match self.env.iterate(&e)? {
                Some(items) => Ok(items.into_iter().map(Arg::Expr).collect()),
                None => Err(type_error(format!(
                    "'{}' object is not iterable",
                    crate::order::class_name(&e)
                ))),
            },
            a => Err(type_error(format!(
                "'{}' object is not iterable",
                a.type_name()
            ))),
        }
    }

    /// `bool(a)`.
    fn truthy(&self, a: &Arg) -> CgResult<bool> {
        Ok(match a {
            Arg::None => false,
            Arg::Bool(b) => *b,
            Arg::Str(s) => !s.is_empty(),
            Arg::Seq(v) => !v.is_empty(),
            Arg::Expr(e) => match e.node() {
                Node::Special(Special::True) => true,
                Node::Special(Special::False) => false,
                Node::Number(n) => !n.is_zero(),
                Node::Compound(Compound::Tuple, a) => !a.is_empty(),
                Node::Compound(k, _) if k.is_relational() => {
                    return Err(type_error("cannot determine truth value of Relational"));
                }
                _ => true,
            },
            Arg::Other(_) => true,
        })
    }

    /// `Integer(a)`.
    fn integer(&self, a: Arg) -> CgResult<Expr> {
        let ctx = self.ctx;
        match &a {
            Arg::Bool(b) => return Ok(ctx.integer(*b as i64)),
            Arg::Str(s) => {
                let s: String = s.chars().filter(|c| *c != ' ').collect();
                return s
                    .parse::<crate::Integer>()
                    .map(|i| ctx.integer(i))
                    .map_err(|_| {
                        value_error(format!("invalid literal for int() with base 10: '{s}'"))
                    });
            }
            Arg::Expr(e) => {
                if let Some(n) = e.as_number() {
                    return Ok(ctx.integer(crate::Integer::from_big(
                        n.exact_value().trunc().to_integer(),
                    )));
                }
            }
            _ => {}
        }
        Err(type_error(format!(
            "Argument of Integer should be of numeric type, got {}.",
            match &a {
                Arg::Expr(e) => crate::display::to_str(e),
                a => a.type_name(),
            }
        )))
    }

    /// `fnodes._name(a)`: `a.name` if it has one, else `String(a)`.
    fn name(&self, a: Arg) -> CgResult<Expr> {
        let ctx = self.ctx;
        if let Arg::Expr(e) = &a {
            match e.node() {
                Node::Symbol(s) => return Ok(ctx.codegen_string(CodegenClass::String, s.name())),
                Node::Str(s) => return Ok(ctx.codegen_string(CodegenClass::String, s)),
                Node::Apply(h, _) => return Ok(ctx.codegen_string(CodegenClass::String, h.name())),
                Node::Compound(_, args) if let Some(c) = codegen_class(e) => {
                    if let Some(i) = fields::field_index(c, "name") {
                        return Ok(args[i].clone());
                    }
                }
                _ => {}
            }
        }
        self.call(CodegenClass::String, a)
    }

    /// `Variable.deduced(symbol, value, attrs, cast_check)` for `Variable`
    /// or `Pointer` (`cls`).
    pub(super) fn deduced(
        &self,
        cls: CodegenClass,
        symbol: Arg,
        value: Arg,
        attrs: Option<Arg>,
        cast_check: bool,
    ) -> CgResult<Expr> {
        if let Arg::Expr(e) = &symbol
            && is_instance(e, CodegenClass::Variable)
        {
            return Ok(e.clone());
        }
        let ty = match super::types::from_arg(self.ctx, &symbol) {
            Ok(t) => t,
            Err(_) => super::types::from_arg(self.ctx, &value)?,
        };
        let value = if !matches!(value, Arg::None) && cast_check {
            match super::types::cast_check(self.ctx, &ty, &value, None, None, self.env)? {
                super::types::Cast::Expr(e) => Arg::Expr(e),
                super::types::Cast::Float(f) => Arg::Expr(self.ctx.float(f)),
            }
        } else {
            value
        };
        let attrs = attrs.unwrap_or_else(|| Arg::Expr(self.ctx.tuple_(vec![])));
        self.token(
            cls,
            vec![symbol],
            vec![
                ("type".into(), Arg::Expr(ty)),
                ("value".into(), value),
                ("attrs".into(), attrs),
            ],
        )
    }

    /// `sympify(a)`.
    pub(super) fn sympify(&self, a: Arg) -> CgResult<Expr> {
        match a {
            Arg::Str(s) => Ok(self.env.sympify_str(&s)?),
            a => self.strict(a),
        }
    }

    /// `_sympify(a)`.
    pub(super) fn strict(&self, a: Arg) -> CgResult<Expr> {
        let ctx = self.ctx;
        match a {
            Arg::Expr(e) => Ok(e),
            Arg::Bool(b) => Ok(ctx.special(if b { Special::True } else { Special::False })),
            Arg::Seq(items) => {
                let items = items
                    .into_iter()
                    .map(|x| self.sympify(x))
                    .collect::<CgResult<Vec<_>>>()?;
                Ok(ctx.tuple_(items))
            }
            Arg::None => Ok(ctx.none_token()),
            a => Err(CgError::Core(Error::Type(format!(
                "SympifyError: cannot sympify an object of type {}",
                a.type_name()
            )))),
        }
    }

    /// An argument of `Basic.__new__`: a SymPy object (numbers and
    /// sequences converted).
    fn basic(&self, a: Arg) -> CgResult<Expr> {
        match a {
            Arg::Str(s) => Ok(self.ctx.str_atom(&s)),
            a => self.strict(a),
        }
    }

    /// `Extent(*args)`.
    fn extent(&self, args: Vec<Arg>) -> CgResult<Expr> {
        let ctx = self.ctx;
        match args.len() {
            2 => {
                let mut it = args.into_iter();
                let low = self.sympify(it.next().unwrap())?;
                let high = self.sympify(it.next().unwrap())?;
                Ok(ctx.codegen(CodegenClass::Extent, vec![low, high]))
            }
            0 => Ok(ctx.codegen(CodegenClass::Extent, vec![])),
            1 if matches!(&args[0], Arg::None) || matches!(&args[0], Arg::Str(s) if s == ":") => {
                Ok(ctx.codegen(CodegenClass::Extent, vec![]))
            }
            _ => Err(value_error(
                "Expected 0 or 2 args (or one argument == None or ':')",
            )),
        }
    }

    /// `AssignmentBase.__new__(c, lhs, rhs)`, with `_check_args`.
    fn assignment(&self, c: CodegenClass, lhs: Expr, rhs: Expr) -> CgResult<Expr> {
        check_assignment(&lhs, &rhs)?;
        Ok(self.ctx.codegen(c, vec![lhs, rhs]))
    }
}

/// `Variable.deduced(symbol, value, attrs, cast_check)` for `cls`
/// (`Variable` or `Pointer`).
pub fn deduced(
    ctx: &Context,
    cls: CodegenClass,
    symbol: Arg,
    value: Arg,
    attrs: Option<Arg>,
    cast_check: bool,
    env: &dyn Env,
) -> CgResult<Expr> {
    Builder { ctx, env }.deduced(cls, symbol, value, attrs, cast_check)
}

/// `c._construct_<field>(a)`: the field's constructor.
pub fn construct_field(
    ctx: &Context,
    c: CodegenClass,
    f: &Field,
    a: Arg,
    env: &dyn Env,
) -> CgResult<Expr> {
    let _ = c;
    Builder { ctx, env }.ctor(f.ctor, a)
}

/// `sympify(a)` as the constructors do it.
pub fn sympify_arg(ctx: &Context, a: Arg, env: &dyn Env) -> CgResult<Expr> {
    Builder { ctx, env }.sympify(a)
}

/// Whether `e` has a `shape` attribute, as `AssignmentBase._check_args`
/// looks for it (an `Indexed` doesn't count).
fn has_shape(e: &Expr) -> bool {
    crate::matrix_node::is_matrix(e)
        || codegen_class(e) == Some(CodegenClass::MatrixSolve)
        || matches!(
            crate::order::class_name(e),
            "ArraySymbol" | "ImmutableDenseNDimArray" | "ImmutableSparseNDimArray"
        )
}

/// `AssignmentBase._check_args(lhs, rhs)`.
pub fn check_assignment(lhs: &Expr, rhs: &Expr) -> CgResult<()> {
    let assignable = match lhs.node() {
        Node::Symbol(s) => !s.is_wild_function(),
        Node::Compound(
            bela_matrices::heads::MatrixSymbol | bela_matrices::heads::MatrixElement,
            _,
        ) => true,
        Node::Compound(_, _) if let Some(c) = codegen_class(lhs) => {
            c.is_subclass(CodegenClass::Element) || c.is_subclass(CodegenClass::Variable)
        }
        _ => {
            crate::indexed::kind(lhs) == Some(crate::indexed::Kind::Indexed)
                || crate::order::class_name(lhs) == "ArrayElement"
        }
    };
    if !assignable {
        return Err(CgError::CannotAssign(lhs.clone()));
    }
    let (lm, rm) = (has_shape(lhs), has_shape(rhs));
    if lm {
        if !rm {
            return Err(value_error("Cannot assign a scalar to a matrix."));
        }
        let ls = crate::shape::matrix_shape(lhs)?;
        let rs = crate::shape::matrix_shape(rhs)?;
        if ls != rs {
            return Err(value_error("Dimensions of lhs and rhs do not align."));
        }
    } else if rm {
        return Err(value_error("Cannot assign a matrix to a scalar."));
    }
    Ok(())
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait TokenContext {
    /// An instance of `c` with the arguments `args`, unevaluated
    /// (`Basic.__new__(c, *args)`).
    fn codegen(&self, c: CodegenClass, args: Vec<Expr>) -> Expr;
    /// `c(text)` for `String` or one of its subclasses.
    fn codegen_string(&self, c: CodegenClass, text: &str) -> Expr;
    /// `none`.
    fn none_token(&self) -> Expr;
    /// `c(name)` for one of the `Type` classes taking only a name.
    fn codegen_type(&self, c: CodegenClass, name: &str) -> Expr;
}

impl TokenContext for crate::Context {
    fn codegen(&self, c: CodegenClass, args: Vec<Expr>) -> Expr {
        crate::metadata::install();
        self.intern(Node::Compound(c.head(), args.into()))
    }
    fn codegen_string(&self, c: CodegenClass, text: &str) -> Expr {
        self.codegen(c, vec![self.str_atom(text)])
    }
    fn none_token(&self) -> Expr {
        self.codegen(CodegenClass::NoneToken, vec![])
    }
    fn codegen_type(&self, c: CodegenClass, name: &str) -> Expr {
        self.codegen(c, vec![self.codegen_string(CodegenClass::String, name)])
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait TokenContextInternal {
    fn default_value(&self, d: FieldDefault) -> Expr;
}

impl TokenContextInternal for crate::Context {
    fn default_value(&self, d: FieldDefault) -> Expr {
        match d {
            FieldDefault::Required | FieldDefault::NoneToken => self.none_token(),
            FieldDefault::EmptyTuple => self.tuple_(vec![]),
            FieldDefault::Untyped => self.codegen_type(CodegenClass::Type, "untyped"),
            FieldDefault::One => self.one(),
            FieldDefault::False => self.special(Special::False),
        }
    }
}
