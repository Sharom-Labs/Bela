//! The Python values `sympy.integrals.intpoly` works on, with Python's
//! semantics.
//!
//! The module takes polytopes as Python lists and tuples of Python numbers
//! (`[(0, 0, 0), (0, 0, 5), ...]`, `[((-1, 0), 0), ...]`) and computes with
//! them as given: `int` and `float` operands stay Python numbers until they
//! meet a SymPy object (`3/2` is the float `1.5`, `0 * x` is SymPy's `0`),
//! and dicts are keyed by Python equality. [`Pv`] is such a value, and the
//! `pv_*` methods are Python's operators on it.
#[allow(unused_imports)]
use crate::prelude::*;

use std::cmp::Ordering;

use crate as geometry;
use crate::GArg;
use crate::error::{Error, Result};
use crate::expr::{Compound, Context, Expr, Node};
use crate::number::{Integer, Number};

/// A Python value.
#[derive(Clone, Debug)]
pub enum Pv {
    None,
    Bool(bool),
    /// A Python `int`.
    Int(Integer),
    /// A Python `float`.
    Float(f64),
    Str(String),
    /// A SymPy object (an expression, a geometric entity, ...).
    E(Expr),
    Tuple(Vec<Pv>),
    List(Vec<Pv>),
    /// A dict, in insertion order.
    Dict(Vec<(Pv, Pv)>),
    Set(Vec<Pv>),
    /// Another object: its type name.
    Other(String),
}

impl From<Expr> for Pv {
    fn from(e: Expr) -> Pv {
        Pv::E(e)
    }
}

impl Pv {
    pub fn int(v: i64) -> Pv {
        Pv::Int(Integer::Small(v))
    }

    pub fn is_none(&self) -> bool {
        matches!(self, Pv::None)
    }

    pub fn expr(&self) -> Option<&Expr> {
        match self {
            Pv::E(e) => Some(e),
            _ => None,
        }
    }

    /// `type(v).__name__`.
    pub fn type_name(&self) -> String {
        match self {
            Pv::None => "NoneType".into(),
            Pv::Bool(_) => "bool".into(),
            Pv::Int(_) => "int".into(),
            Pv::Float(_) => "float".into(),
            Pv::Str(_) => "str".into(),
            Pv::E(e) => crate::order::class_name(e).into(),
            Pv::Tuple(_) => "tuple".into(),
            Pv::List(_) => "list".into(),
            Pv::Dict(_) => "dict".into(),
            Pv::Set(_) => "set".into(),
            Pv::Other(n) => n.clone(),
        }
    }

    /// The value of a Python `int` (or `bool`).
    fn py_int(&self) -> Option<Integer> {
        match self {
            Pv::Int(i) => Some(i.clone()),
            Pv::Bool(b) => Some(Integer::Small(i64::from(*b))),
            _ => None,
        }
    }

    /// Whether `v` is a Python number (`bool`, `int` or `float`).
    fn is_py_number(&self) -> bool {
        matches!(self, Pv::Bool(_) | Pv::Int(_) | Pv::Float(_))
    }

    /// The dict entry `self[key]`, by Python equality of the keys.
    pub fn dict_find(&self, c: &Context, key: &Pv) -> Result<Option<usize>> {
        let Pv::Dict(items) = self else {
            return Ok(None);
        };
        for (i, (k, _)) in items.iter().enumerate() {
            if c.pv_eq(k, key)? {
                return Ok(Some(i));
            }
        }
        Ok(None)
    }

    /// `d[key] = value`: an existing equal key keeps its place and object.
    pub fn dict_set(&mut self, c: &Context, key: Pv, value: Pv) -> Result<()> {
        let at = self.dict_find(c, &key)?;
        if let Pv::Dict(items) = self {
            match at {
                Some(i) => items[i].1 = value,
                None => items.push((key, value)),
            }
        }
        Ok(())
    }

    /// `d.get(key)`.
    pub fn dict_get(&self, c: &Context, key: &Pv) -> Result<Option<Pv>> {
        Ok(match (self, self.dict_find(c, key)?) {
            (Pv::Dict(items), Some(i)) => Some(items[i].1.clone()),
            _ => None,
        })
    }

    /// `set(values)`: the values without duplicates, first ones kept.
    pub fn set_of(c: &Context, values: Vec<Pv>) -> Result<Pv> {
        let mut out: Vec<Pv> = vec![];
        for v in values {
            let mut seen = false;
            for o in &out {
                if c.pv_eq(o, &v)? {
                    seen = true;
                    break;
                }
            }
            if !seen {
                out.push(v);
            }
        }
        Ok(Pv::Set(out))
    }
}

/// A binary operator of Python.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Op {
    Add,
    Sub,
    Mul,
    Div,
    Pow,
}

impl Op {
    fn symbol(self) -> &'static str {
        match self {
            Op::Add => "+",
            Op::Sub => "-",
            Op::Mul => "*",
            Op::Div => "/",
            Op::Pow => "** or pow()",
        }
    }
}

/// A comparison of Python.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Cmp {
    Lt,
    Le,
    Gt,
    Ge,
}

impl Cmp {
    fn symbol(self) -> &'static str {
        match self {
            Cmp::Lt => "<",
            Cmp::Le => "<=",
            Cmp::Gt => ">",
            Cmp::Ge => ">=",
        }
    }

    fn holds(self, o: Ordering) -> bool {
        match self {
            Cmp::Lt => o == Ordering::Less,
            Cmp::Le => o != Ordering::Greater,
            Cmp::Gt => o == Ordering::Greater,
            Cmp::Ge => o != Ordering::Less,
        }
    }

    fn compound(self) -> Compound {
        match self {
            Cmp::Lt => Compound::StrictLessThan,
            Cmp::Le => Compound::LessThan,
            Cmp::Gt => Compound::StrictGreaterThan,
            Cmp::Ge => Compound::GreaterThan,
        }
    }
}

fn type_error(msg: impl Into<String>) -> Error {
    Error::Type(msg.into())
}

/// `int / int` in Python: the correctly rounded quotient.
fn int_true_div(a: &Integer, b: &Integer) -> f64 {
    const EXACT: i64 = 1 << 53;
    match (a.to_i64(), b.to_i64()) {
        (Some(x), Some(y)) if x.abs() <= EXACT && y.abs() <= EXACT => x as f64 / y as f64,
        _ => Number::rational(a.clone(), b.clone()).map_or(f64::NAN, |q| q.to_f64()),
    }
}

/// `x ** y` of Python floats (`float.__pow__`).
fn float_pow(x: f64, y: f64) -> Result<f64> {
    if x == 0.0 && y < 0.0 {
        return Err(Error::ZeroDivision("zero to a negative power".into()));
    }
    Ok(x.powf(y))
}

/// SymPy's `==` of two SymPy objects: structural, but Floats by value.
fn sympy_eq(x: &Expr, y: &Expr) -> bool {
    if let (Some(Number::Float(_)), Some(Number::Float(_))) = (x.as_number(), y.as_number()) {
        return x
            .as_number()
            .zip(y.as_number())
            .is_some_and(|(p, q)| p.cmp_value(q) == Ordering::Equal);
    }
    x == y
}

/// Whether `e` is a SymPy `Tuple`.
fn is_tuple(e: &Expr) -> bool {
    matches!(e.node(), Node::Compound(Compound::Tuple, _))
}

/// `AttributeError: 'int' object has no attribute 'name'`.
pub(crate) fn no_attribute(v: &Pv, name: &str) -> Error {
    Error::Attribute(format!(
        "'{}' object has no attribute '{name}'",
        v.type_name()
    ))
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait IntpolyPyvalContext {
    /// `sympify(v)` of a value (`S(v)`, `_sympify(v)`).
    fn pv_sympify(&self, v: &Pv) -> Result<Expr>;
    /// `a <op> b`.
    fn pv_op(&self, op: Op, a: &Pv, b: &Pv) -> Result<Pv>;
    fn pv_add(&self, a: &Pv, b: &Pv) -> Result<Pv>;
    fn pv_sub(&self, a: &Pv, b: &Pv) -> Result<Pv>;
    fn pv_mul(&self, a: &Pv, b: &Pv) -> Result<Pv>;
    fn pv_div(&self, a: &Pv, b: &Pv) -> Result<Pv>;
    fn pv_pow(&self, a: &Pv, b: &Pv) -> Result<Pv>;
    /// `sum(items)`: from the int `0`, left to right.
    fn pv_sum(&self, items: impl IntoIterator<Item = Pv>) -> Result<Pv>;
    /// `a == b`.
    fn pv_eq(&self, a: &Pv, b: &Pv) -> Result<bool>;
    /// `a <cmp> b`, as a Python bool (`bool(rel)` of SymPy's comparisons).
    fn pv_cmp(&self, cmp: Cmp, a: &Pv, b: &Pv) -> Result<bool>;
    /// `bool(v)`.
    fn pv_truthy(&self, v: &Pv) -> Result<bool>;
    /// `v.is_zero`: SymPy's fuzzy query (None is false); an
    /// `AttributeError` for a Python number.
    fn pv_is_zero(&self, v: &Pv) -> Result<bool>;
    /// `v.is_number`.
    fn pv_is_number(&self, v: &Pv) -> Result<bool>;
    /// The elements of an iterable (`list(v)`).
    fn pv_items(&self, v: &Pv) -> Result<Vec<Pv>>;
    /// `len(v)`.
    fn pv_len(&self, v: &Pv) -> Result<usize>;
    /// `v[key]`.
    fn pv_get(&self, v: &Pv, key: &Pv) -> Result<Pv>;
    /// `v[i]` of an integer index.
    fn pv_index(&self, v: &Pv, i: i64) -> Result<Pv>;
    /// `a, b, ... = v`: exactly `n` elements.
    fn pv_unpack(&self, v: &Pv, n: usize) -> Result<Vec<Pv>>;
    /// `repr(v)`, for messages.
    fn pv_repr(&self, v: &Pv) -> String;
}

impl IntpolyPyvalContext for crate::Context {
    fn pv_sympify(&self, v: &Pv) -> Result<Expr> {
        match v {
            Pv::E(e) => Ok(e.clone()),
            Pv::Int(i) => Ok(self.integer(i.clone())),
            Pv::Bool(b) => Ok(self.boolean(*b)),
            Pv::Float(f) => Ok(self.float(*f)),
            Pv::Tuple(items) => {
                let items = items
                    .iter()
                    .map(|x| self.pv_sympify(x))
                    .collect::<Result<Vec<_>>>()?;
                self.tuple(&items)
            }
            _ => Err(Error::InvalidArgument(format!(
                "SympifyError: {}",
                self.pv_repr(v)
            ))),
        }
    }
    fn pv_op(&self, op: Op, a: &Pv, b: &Pv) -> Result<Pv> {
        let unsupported = || {
            type_error(format!(
                "unsupported operand type(s) for {}: '{}' and '{}'",
                op.symbol(),
                a.type_name(),
                b.type_name()
            ))
        };
        if let (Some(x), Some(y)) = (a.py_int(), b.py_int()) {
            return Ok(match op {
                Op::Add => Pv::Int(x.add(&y)),
                Op::Sub => Pv::Int(x.sub(&y)),
                Op::Mul => Pv::Int(x.mul(&y)),
                Op::Div => {
                    if y.is_zero() {
                        return Err(Error::ZeroDivision("division by zero".into()));
                    }
                    Pv::Float(int_true_div(&x, &y))
                }
                Op::Pow => match y.to_u32() {
                    Some(e) => Pv::Int(x.pow(e)),
                    None if y.is_negative() => {
                        if x.is_zero() {
                            return Err(Error::ZeroDivision("zero to a negative power".into()));
                        }
                        Pv::Float(float_pow(x.to_f64(), y.to_f64())?)
                    }
                    None => return Err(Error::Overflow("exponent too large".into())),
                },
            });
        }
        if a.is_py_number() && b.is_py_number() {
            let f = |v: &Pv| match v {
                Pv::Float(f) => *f,
                other => other.py_int().map_or(f64::NAN, |i| i.to_f64()),
            };
            let (x, y) = (f(a), f(b));
            return Ok(Pv::Float(match op {
                Op::Add => x + y,
                Op::Sub => x - y,
                Op::Mul => x * y,
                Op::Div => {
                    if y == 0.0 {
                        // A float operand (3.12/3.13 wording).
                        return Err(Error::ZeroDivision("float division by zero".into()));
                    }
                    x / y
                }
                Op::Pow => float_pow(x, y)?,
            }));
        }
        let operand = |v: &Pv| -> Option<Expr> {
            match v {
                Pv::E(e) if crate::build::logic::is_expr(e) => Some(e.clone()),
                Pv::Int(_) | Pv::Bool(_) | Pv::Float(_) => self.pv_sympify(v).ok(),
                _ => None,
            }
        };
        if !(matches!(a, Pv::E(_)) || matches!(b, Pv::E(_))) {
            return Err(unsupported());
        }
        let (Some(x), Some(y)) = (operand(a), operand(b)) else {
            return Err(unsupported());
        };
        Ok(Pv::E(match op {
            Op::Add => self.add([x, y])?,
            Op::Sub => self.sub(&x, &y)?,
            Op::Mul => self.mul([x, y])?,
            Op::Div => self.div(&x, &y)?,
            Op::Pow => self.pow(&x, &y)?,
        }))
    }
    fn pv_add(&self, a: &Pv, b: &Pv) -> Result<Pv> {
        self.pv_op(Op::Add, a, b)
    }
    fn pv_sub(&self, a: &Pv, b: &Pv) -> Result<Pv> {
        self.pv_op(Op::Sub, a, b)
    }
    fn pv_mul(&self, a: &Pv, b: &Pv) -> Result<Pv> {
        self.pv_op(Op::Mul, a, b)
    }
    fn pv_div(&self, a: &Pv, b: &Pv) -> Result<Pv> {
        self.pv_op(Op::Div, a, b)
    }
    fn pv_pow(&self, a: &Pv, b: &Pv) -> Result<Pv> {
        self.pv_op(Op::Pow, a, b)
    }
    fn pv_sum(&self, items: impl IntoIterator<Item = Pv>) -> Result<Pv> {
        let mut s = Pv::int(0);
        for v in items {
            s = self.pv_add(&s, &v)?;
        }
        Ok(s)
    }
    fn pv_eq(&self, a: &Pv, b: &Pv) -> Result<bool> {
        Ok(match (a, b) {
            (Pv::None, Pv::None) => true,
            (Pv::Str(x), Pv::Str(y)) => x == y,
            (Pv::Tuple(x), Pv::Tuple(y)) | (Pv::List(x), Pv::List(y)) => {
                if x.len() != y.len() {
                    return Ok(false);
                }
                for (p, q) in x.iter().zip(y) {
                    if !self.pv_eq(p, q)? {
                        return Ok(false);
                    }
                }
                true
            }
            (Pv::Float(x), Pv::Float(y)) => x == y,
            (Pv::Float(f), i) | (i, Pv::Float(f)) if i.py_int().is_some() => {
                i.py_int().is_some_and(|i| i.to_f64() == *f)
            }
            (x, y) if x.py_int().is_some() && y.py_int().is_some() => x.py_int() == y.py_int(),
            (Pv::E(_), _) | (_, Pv::E(_)) => {
                let (Ok(x), Ok(y)) = (self.pv_sympify(a), self.pv_sympify(b)) else {
                    return Ok(false);
                };
                sympy_eq(&x, &y)
            }
            _ => false,
        })
    }
    fn pv_cmp(&self, cmp: Cmp, a: &Pv, b: &Pv) -> Result<bool> {
        if a.is_py_number() && b.is_py_number() {
            let o = match (a.py_int(), b.py_int()) {
                (Some(x), Some(y)) => x.to_big().cmp(&y.to_big()),
                _ => {
                    let f = |v: &Pv| match v {
                        Pv::Float(f) => *f,
                        other => other.py_int().map_or(f64::NAN, |i| i.to_f64()),
                    };
                    match f(a).partial_cmp(&f(b)) {
                        Some(o) => o,
                        None => return Ok(false),
                    }
                }
            };
            return Ok(cmp.holds(o));
        }
        let operand = |v: &Pv| -> Option<Expr> {
            match v {
                Pv::E(e) if crate::build::logic::is_expr(e) => Some(e.clone()),
                Pv::Int(_) | Pv::Bool(_) | Pv::Float(_) => self.pv_sympify(v).ok(),
                _ => None,
            }
        };
        match (operand(a), operand(b)) {
            (Some(x), Some(y)) if matches!(a, Pv::E(_)) || matches!(b, Pv::E(_)) => {
                let rel = self.relational(cmp.compound(), &x, &y)?;
                self.gtruth(&rel)
            }
            _ => Err(type_error(format!(
                "'{}' not supported between instances of '{}' and '{}'",
                cmp.symbol(),
                a.type_name(),
                b.type_name()
            ))),
        }
    }
    fn pv_truthy(&self, v: &Pv) -> Result<bool> {
        Ok(match v {
            Pv::None => false,
            Pv::Bool(b) => *b,
            Pv::Int(i) => !i.is_zero(),
            Pv::Float(f) => *f != 0.0,
            Pv::Str(s) => !s.is_empty(),
            Pv::E(e) => {
                if let Node::Compound(k, _) = e.node()
                    && k.is_relational()
                {
                    return self.gtruth(e);
                }
                geometry::py_truthy(e)
            }
            Pv::Tuple(v) | Pv::List(v) | Pv::Set(v) => !v.is_empty(),
            Pv::Dict(v) => !v.is_empty(),
            Pv::Other(_) => true,
        })
    }
    fn pv_is_zero(&self, v: &Pv) -> Result<bool> {
        match v {
            Pv::E(e) => Ok(crate::assume::facts(e).zero() == Some(true)),
            _ => Err(no_attribute(v, "is_zero")),
        }
    }
    fn pv_is_number(&self, v: &Pv) -> Result<bool> {
        match v {
            Pv::E(e) => Ok(crate::assume::is_number(e)),
            _ => Err(no_attribute(v, "is_number")),
        }
    }
    fn pv_items(&self, v: &Pv) -> Result<Vec<Pv>> {
        match v {
            Pv::Tuple(v) | Pv::List(v) | Pv::Set(v) => Ok(v.clone()),
            Pv::Dict(v) => Ok(v.iter().map(|(k, _)| k.clone()).collect()),
            Pv::Str(s) => Ok(s.chars().map(|c| Pv::Str(c.to_string())).collect()),
            Pv::E(e) if geometry::is_point(e) || is_tuple(e) => {
                Ok(e.args().iter().cloned().map(Pv::E).collect())
            }
            _ => Err(type_error(format!(
                "'{}' object is not iterable",
                v.type_name()
            ))),
        }
    }
    fn pv_len(&self, v: &Pv) -> Result<usize> {
        match v {
            Pv::Tuple(v) | Pv::List(v) | Pv::Set(v) => Ok(v.len()),
            Pv::Dict(v) => Ok(v.len()),
            Pv::Str(s) => Ok(s.chars().count()),
            Pv::E(e) if geometry::is_point(e) || is_tuple(e) => Ok(e.args().len()),
            _ => Err(type_error(format!(
                "object of type '{}' has no len()",
                v.type_name()
            ))),
        }
    }
    fn pv_get(&self, v: &Pv, key: &Pv) -> Result<Pv> {
        if let Pv::Dict(_) = v {
            return match v.dict_get(self, key)? {
                Some(x) => Ok(x),
                None => Err(match key {
                    Pv::E(e) => Error::KeyExpr(e.clone()),
                    other => Error::Key(self.pv_repr(other)),
                }),
            };
        }
        let kind = match v {
            Pv::List(_) => "list",
            Pv::Str(_) => "string",
            _ => "tuple",
        };
        let i = match key {
            Pv::E(e) => match e.as_number() {
                Some(Number::Integer(i)) => i.clone(),
                _ => {
                    return Err(type_error(format!(
                        "{kind} indices must be integers or slices, not {}",
                        key.type_name()
                    )));
                }
            },
            other => match other.py_int() {
                Some(i) => i,
                None => {
                    return Err(type_error(format!(
                        "{kind} indices must be integers or slices, not {}",
                        key.type_name()
                    )));
                }
            },
        };
        self.pv_index(v, i.to_i64().unwrap_or(i64::MAX))
    }
    fn pv_index(&self, v: &Pv, i: i64) -> Result<Pv> {
        let pick = |items: Vec<Pv>, kind: &str| -> Result<Pv> {
            let n = items.len() as i64;
            let j = if i < 0 { i + n } else { i };
            if j < 0 || j >= n {
                return Err(Error::Index(format!("{kind} index out of range")));
            }
            Ok(items[j as usize].clone())
        };
        match v {
            Pv::List(items) => pick(items.clone(), "list"),
            Pv::Tuple(items) => pick(items.clone(), "tuple"),
            Pv::Str(_) => pick(self.pv_items(v)?, "string"),
            Pv::E(e) if geometry::is_point(e) || is_tuple(e) => pick(self.pv_items(v)?, "tuple"),
            Pv::Dict(_) => self.pv_get(v, &Pv::int(i)),
            _ => Err(type_error(format!(
                "'{}' object is not subscriptable",
                v.type_name()
            ))),
        }
    }
    fn pv_unpack(&self, v: &Pv, n: usize) -> Result<Vec<Pv>> {
        let items = match v {
            Pv::E(e) if !(geometry::is_point(e) || is_tuple(e)) => {
                return Err(type_error(format!(
                    "cannot unpack non-iterable {} object",
                    v.type_name()
                )));
            }
            Pv::None | Pv::Bool(_) | Pv::Int(_) | Pv::Float(_) | Pv::Other(_) => {
                return Err(type_error(format!(
                    "cannot unpack non-iterable {} object",
                    v.type_name()
                )));
            }
            _ => self.pv_items(v)?,
        };
        if items.len() != n {
            return Err(Error::Unpack {
                expected: n,
                got: items.len(),
            });
        }
        Ok(items)
    }
    fn pv_repr(&self, v: &Pv) -> String {
        match v {
            Pv::None => "None".into(),
            Pv::Bool(b) => if *b { "True" } else { "False" }.into(),
            Pv::Int(i) => i.to_big().to_string(),
            Pv::Float(f) => format!("{f:?}"),
            Pv::Str(s) => format!("'{s}'"),
            Pv::E(e) => crate::display::to_str(e),
            Pv::Tuple(v) => {
                let items: Vec<String> = v.iter().map(|x| self.pv_repr(x)).collect();
                if items.len() == 1 {
                    format!("({},)", items[0])
                } else {
                    format!("({})", items.join(", "))
                }
            }
            Pv::List(v) => {
                let items: Vec<String> = v.iter().map(|x| self.pv_repr(x)).collect();
                format!("[{}]", items.join(", "))
            }
            Pv::Dict(v) => {
                let items: Vec<String> = v
                    .iter()
                    .map(|(k, x)| format!("{}: {}", self.pv_repr(k), self.pv_repr(x)))
                    .collect();
                format!("{{{}}}", items.join(", "))
            }
            Pv::Set(v) => {
                let items: Vec<String> = v.iter().map(|x| self.pv_repr(x)).collect();
                format!("{{{}}}", items.join(", "))
            }
            Pv::Other(n) => format!("<{n} object>"),
        }
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait IntpolyPyvalContextInternal {
    /// A value as an argument of a geometry constructor.
    fn pv_garg(&self, v: &Pv) -> GArg;
}

impl IntpolyPyvalContextInternal for crate::Context {
    fn pv_garg(&self, v: &Pv) -> GArg {
        match v {
            Pv::None => GArg::None,
            Pv::Bool(b) => GArg::Bool(*b),
            Pv::Int(i) => GArg::Expr(self.integer(i.clone())),
            Pv::Float(f) => GArg::Expr(self.float(*f)),
            Pv::Str(s) => GArg::Str(s.clone()),
            Pv::E(e) => GArg::Expr(e.clone()),
            Pv::Tuple(v) | Pv::List(v) => GArg::Seq(v.iter().map(|x| self.pv_garg(x)).collect()),
            Pv::Dict(_) | Pv::Set(_) | Pv::Other(_) => GArg::Other(v.type_name()),
        }
    }
}
