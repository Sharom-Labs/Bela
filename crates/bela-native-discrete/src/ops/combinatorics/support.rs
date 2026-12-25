//! Conversions shared by the combinatorics operations: permutations as
//! table values, integer lists, errors and the host's random generator.
//!
//! A `Permutation` is an opaque node whose argument is its array form
//! (see `bela_matrices::expressions::permutation`), so both
//! adapters pass and return it as an ordinary expression value.

use num_bigint::BigInt;
use num_traits::ToPrimitive;
use bela_matrices::expressions::permutation as node;
use bela_core::{Error, Expr, Integer};

use crate::bind::Args;
use crate::context::{Ctx, Items};
use crate::error::{NativeError, Result};
use crate::value::Value;

/// The text of a string argument (a table string or the host's `str`).
pub fn text(ctx: &Ctx<'_>, v: &Value) -> Option<String> {
    match v {
        Value::Str(s) => Some(s.to_string()),
        _ => ctx.host.str_arg(v),
    }
}

/// The engine's error as the exception SymPy raises.
pub fn cerr(e: bela_combinatorics::Error) -> NativeError {
    use bela_combinatorics::ErrorKind as K;
    if let Some(stop) = crate::rewriting::stopped_by(&e) {
        return NativeError::Core(stop);
    }
    if let Some(s) = e.message.strip_prefix("AssertionError: ") {
        return NativeError::Core(Error::Assertion(s.into()));
    }
    NativeError::Core(match e.kind {
        K::Type => Error::Type(e.message),
        K::NotImplemented => Error::NotImplemented(e.message),
        K::Index => Error::Index(e.message),
        K::Value => Error::InvalidArgument(e.message),
    })
}

pub fn value_error(m: impl Into<String>) -> NativeError {
    NativeError::Core(Error::InvalidArgument(m.into()))
}

pub fn type_error(m: impl Into<String>) -> NativeError {
    NativeError::Core(Error::Type(m.into()))
}

pub fn index_error() -> NativeError {
    NativeError::Core(Error::Index("list index out of range".into()))
}

/// A Python `int`.
pub fn int(n: usize) -> Value {
    Value::int(n as i64)
}

/// A Python `int` of any size.
pub fn big(n: BigInt) -> Value {
    Value::Int(Integer::from(n))
}

/// A list of Python `int`s.
pub fn ints(v: &[usize]) -> Value {
    Value::List(v.iter().map(|&x| int(x)).collect())
}

/// A list of lists of Python `int`s.
pub fn int_lists(v: &[Vec<usize>]) -> Value {
    Value::List(v.iter().map(|x| ints(x)).collect())
}

/// Python's `int(v)`.
pub fn py_int(ctx: &Ctx<'_>, v: &Value) -> Result<BigInt> {
    match v {
        Value::Int(n) => Ok(n.to_big()),
        Value::Bool(b) => Ok(BigInt::from(*b as i64)),
        _ => Ok(ctx.host.int(v)?.to_big()),
    }
}

/// Python's `int(v)` as a machine integer.
pub fn py_i64(ctx: &Ctx<'_>, v: &Value) -> Result<i64> {
    py_int(ctx, v)?
        .to_i64()
        .ok_or_else(|| NativeError::Core(Error::Overflow("Python int too large to convert".into())))
}

/// A non-negative size argument.
pub fn py_usize(ctx: &Ctx<'_>, v: &Value) -> Result<usize> {
    py_int(ctx, v)?.to_usize().ok_or_else(|| {
        NativeError::Core(Error::Overflow(
            "can't convert negative int to unsigned".into(),
        ))
    })
}

/// A size used as `range(n)` or `[0]*n`: a negative one is empty.
pub fn py_size(ctx: &Ctx<'_>, v: &Value) -> Result<usize> {
    let n = py_int(ctx, v)?;
    if n < BigInt::from(0) {
        return Ok(0);
    }
    py_usize(ctx, v)
}

/// Python's `list[i]` index into a list of `len` items: negative from the
/// end, `IndexError` out of range (`assignment`: the store's message).
pub fn py_index(ctx: &Ctx<'_>, v: &Value, len: usize, assignment: bool) -> Result<usize> {
    let i = py_int(ctx, v)?;
    let n = BigInt::from(len);
    let j = if i < BigInt::from(0) { &i + &n } else { i };
    match j.to_usize() {
        Some(j) if j < len => Ok(j),
        _ => Err(NativeError::Core(Error::Index(
            if assignment {
                "list assignment index out of range"
            } else {
                "list index out of range"
            }
            .into(),
        ))),
    }
}

/// The items of an iterable argument.
pub fn items(ctx: &Ctx<'_>, v: &Value) -> Result<Vec<Value>> {
    match v {
        Value::List(x) | Value::Tuple(x) | Value::Set(x) | Value::FrozenSet(x) => Ok(x.clone()),
        _ => match ctx.items(v)? {
            Some(Items::Sequence(x)) | Some(Items::Set(x)) => Ok(x),
            Some(Items::Mapping(x)) => Ok(x.into_iter().map(|(k, _)| k).collect()),
            None => Err(type_error(format!(
                "'{}' object is not iterable",
                ctx.host.type_name(v)
            ))),
        },
    }
}

/// An iterable of integers (`[int(x) for x in v]`).
pub fn i64_list(ctx: &Ctx<'_>, v: &Value) -> Result<Vec<i64>> {
    items(ctx, v)?.iter().map(|x| py_i64(ctx, x)).collect()
}

/// An iterable of non-negative integers.
pub fn usize_list(ctx: &Ctx<'_>, v: &Value) -> Result<Vec<usize>> {
    items(ctx, v)?.iter().map(|x| py_usize(ctx, x)).collect()
}

/// The array form of a permutation value, `None` when it is not one.
pub fn try_af(ctx: &Ctx<'_>, v: &Value) -> Result<Option<Vec<usize>>> {
    let Value::Expr(e) = v else {
        return Ok(None);
    };
    if let Some(af) = node::array_form(e) {
        return Ok(Some(af));
    }
    // A subclass keeps the same node layout under its own class.
    if !matches!(e.node(), bela_core::Node::Opaque(..)) || !ctx.host.flag(v, "is_Permutation") {
        return Ok(None);
    }
    let af = ctx.host.get_attr(v, "array_form")?;
    usize_list(ctx, &af).map(Some)
}

/// The array form of a permutation argument.
pub fn af(ctx: &Ctx<'_>, v: &Value) -> Result<Vec<usize>> {
    try_af(ctx, v)?.ok_or_else(|| {
        type_error(format!(
            "expected a Permutation, not {}",
            ctx.host.type_name(v)
        ))
    })
}

/// The receiver's array form.
pub fn recv(ctx: &Ctx<'_>, a: &Args) -> Result<Vec<usize>> {
    af(ctx, &a.value(0))
}

/// A `Permutation` (the base class) for `af`.
pub fn perm(ctx: &Ctx<'_>, af: &[usize]) -> Result<Value> {
    Ok(Value::Expr(node::permutation_node(ctx.core, af)?))
}

/// A permutation of `proto`'s class for `af`.
pub fn perm_like(ctx: &Ctx<'_>, proto: &Value, af: &[usize]) -> Result<Value> {
    match proto {
        Value::Expr(e) => Ok(Value::Expr(node::permutation_like(e, af)?)),
        _ => perm(ctx, af),
    }
}

/// `cls._af_new(af)` for a class-method receiver: the base class is built
/// here, a subclass by its own constructor.
pub fn perm_of_class(ctx: &Ctx<'_>, cls: &Value, af: &[usize]) -> Result<Value> {
    if matches!(cls, Value::Class(_) | Value::Str(_) | Value::None)
        || matches!(ctx.host.get_attr(cls,"__name__"), Ok(Value::Str(name)) if &*name == "Permutation")
    {
        return perm(ctx, af);
    }
    ctx.host.call(cls, vec![ints(af)])
}

/// An optional permutation result (`None` past the last one).
pub fn opt_perm_like(ctx: &Ctx<'_>, proto: &Value, af: Option<Vec<usize>>) -> Result<Value> {
    match af {
        Some(af) => perm_like(ctx, proto, &af),
        None => Ok(Value::None),
    }
}

/// A list of base-class permutations.
pub fn perms(ctx: &Ctx<'_>, afs: &[Vec<usize>]) -> Result<Value> {
    Ok(Value::List(
        afs.iter().map(|a| perm(ctx, a)).collect::<Result<_>>()?,
    ))
}

/// The array forms of an iterable of permutations.
pub fn afs(ctx: &Ctx<'_>, v: &Value) -> Result<Vec<Vec<usize>>> {
    items(ctx, v)?.iter().map(|p| af(ctx, p)).collect()
}

/// Permutations of `degree` points: a shorter one fixes the rest.
pub fn afs_of_degree(ctx: &Ctx<'_>, v: &Value, degree: usize) -> Result<Vec<Vec<usize>>> {
    let mut out = afs(ctx, v)?;
    for p in &mut out {
        if p.len() > degree {
            return Err(value_error("The permutations must be of equal size."));
        }
        p.extend(p.len()..degree);
    }
    Ok(out)
}

/// Points that a group of this degree acts on.
pub fn points_below(ctx: &Ctx<'_>, v: &Value, degree: usize) -> Result<Vec<usize>> {
    let out = usize_list(ctx, v)?;
    if out.iter().any(|&p| p >= degree) {
        return Err(index_error());
    }
    Ok(out)
}

/// A SymPy `Integer`.
pub fn integer(ctx: &Ctx<'_>, n: BigInt) -> Value {
    Value::Expr(ctx.core.integer(n))
}

/// The expression of a value known to be one.
pub fn expr_of(v: &Value) -> Option<&Expr> {
    match v {
        Value::Expr(e) => Some(e),
        _ => None,
    }
}

/// SymPy's seeded generator (`sympy.core.random`) behind the engine's
/// random interface.
pub struct HostRand<'a, 'b> {
    ctx: &'a Ctx<'b>,
    error: Option<NativeError>,
}

impl<'a, 'b> HostRand<'a, 'b> {
    pub fn new(ctx: &'a Ctx<'b>) -> Self {
        Self { ctx, error: None }
    }

    pub fn fail(&mut self, e: bela_combinatorics::Error) -> NativeError {
        self.error.take().unwrap_or_else(|| cerr(e))
    }
}

impl bela_combinatorics::Rand for HostRand<'_, '_> {
    fn randrange(&mut self, n: &BigInt) -> bela_combinatorics::Result<BigInt> {
        self.ctx.host.randrange(n).map_err(|e| {
            self.error.get_or_insert(e);
            bela_combinatorics::Error {
                kind: bela_combinatorics::ErrorKind::Value,
                message: "random callback failed".into(),
            }
        })
    }
}
