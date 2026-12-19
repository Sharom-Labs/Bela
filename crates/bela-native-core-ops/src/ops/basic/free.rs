//! `Basic.has_free(*patterns)` and the `as_coeff_add(*deps)` methods of
//! `Expr`, `Add` and `Number` that use it (SymPy 1.14's
//! `sympy/core/basic.py`, `expr.py`, `add.py`, `numbers.py`).
//!
//! `has_free` walks SymPy's `iterfreeargs`
//! ([`bela_core::Context::iterfreeargs`]: a node binding symbols is seen
//! through its `as_dummy()`, without the parts holding its canonical
//! variables), testing the patterns as `has_xfree` and `_has` do: equal
//! nodes, instances of the classes, then the patterns' `_has_matcher`
//! (`(x + y + 1).has_free(y + 1)`).

use bela_core::order::sympy_args;
use bela_core::{Error, Expr, Node, Number};

use crate::bind::Args;
use crate::context::{Ctx, Items};
use crate::error::{NativeError, Result};
use crate::op::{CoeffAddKind, Fast, Op, Ty, pos, varargs};
use crate::value::Value;

pub static HAS_FREE: Op = Op::method(
    "Basic.has_free",
    "sympy.core.basic.Basic.has_free",
    "Basic",
    &[pos("self", Ty::Basic), varargs("patterns", Ty::Any)],
    Ty::Truthy,
    has_free_kernel,
);

pub static HAS_XFREE: Op = Op::method(
    "Basic.has_xfree",
    "sympy.core.basic.Basic.has_xfree",
    "Basic",
    &[pos("self", Ty::Basic), pos("s", Ty::Any)],
    Ty::Truthy,
    has_xfree,
);

pub static EXPR_AS_COEFF_ADD: Op = Op::method(
    "Expr.as_coeff_add",
    "sympy.core.expr.Expr.as_coeff_add",
    "Expr",
    &[pos("self", Ty::Basic), varargs("deps", Ty::Any)],
    Ty::Any,
    expr_as_coeff_add,
)
.fast(Fast::CoeffAdd(CoeffAddKind::Expr));

pub static ADD_AS_COEFF_ADD: Op = Op::method(
    "Add.as_coeff_add",
    "sympy.core.add.Add.as_coeff_add",
    "Add",
    &[pos("self", Ty::Basic), varargs("deps", Ty::Any)],
    Ty::Any,
    add_as_coeff_add,
)
.fast(Fast::CoeffAdd(CoeffAddKind::Add))
.cacheit();

pub static NUMBER_AS_COEFF_ADD: Op = Op::method(
    "Number.as_coeff_add",
    "sympy.core.numbers.Number.as_coeff_add",
    "Number",
    &[pos("self", Ty::Basic), varargs("deps", Ty::Any)],
    Ty::Any,
    number_as_coeff_add,
)
.fast(Fast::CoeffAdd(CoeffAddKind::Number));

const NOT_UNPACKED: &str = "\nExpecting 1 or more Basic args, not a single non-Basic iterable. Don't\n\
     forget to unpack iterables: `eq.has_free(*patterns)`";

/// SymPy's `iterable(p)` for a value that is not a `Basic` (strings and
/// dicts excluded).
fn non_basic_iterable(ctx: &Ctx<'_>, p: &Value) -> Result<bool> {
    Ok(match p {
        Value::List(_) | Value::Tuple(_) | Value::Set(_) => true,
        value if crate::owner::native_result(value) => true,
        Value::Foreign(_) => {
            !matches!(ctx.host.type_name(p).as_str(), "str" | "dict")
                && ctx.host.iter_items(p, false)?.is_some()
        }
        _ => false,
    })
}

/// Whether `set()` refuses `p` (Python's mutable containers).
fn unhashable(ctx: &Ctx<'_>, p: &Value) -> Option<String> {
    let t = match p {
        Value::List(_) | Value::Dict(_) | Value::Foreign(_) => ctx.host.type_name(p),
        value if crate::owner::native_result(value) => ctx.host.type_name(p),
        _ => return None,
    };
    matches!(
        t.as_str(),
        "list" | "dict" | "set" | "bytearray" | "MutableDenseMatrix" | "MutableSparseMatrix"
    )
    .then_some(t)
}

/// `e.has_xfree(s)`: a `set` `s` (exactly) holding a node of SymPy's
/// `iterfreeargs(e)`.
fn has_xfree(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = a.basic(ctx, 0)?;
    let s = a.value(1);
    if ctx.host.type_name(&s) != "set" {
        return Err(NativeError::Core(Error::Type(
            "expecting set argument".into(),
        )));
    }
    let items: Vec<Expr> = match ctx.items(&s)? {
        Some(Items::Set(xs) | Items::Sequence(xs)) => {
            xs.iter().filter_map(|x| ctx.convert(x).ok()).collect()
        }
        _ => vec![],
    };
    if items.is_empty() {
        return Ok(Value::Bool(false));
    }
    let nodes = if ctx.core.has_binding_nodes(&e) {
        ctx.core.iterfreeargs(&e)?
    } else {
        bela_core::traverse::post_order(std::slice::from_ref(&e))
    };
    Ok(Value::Bool(nodes.iter().any(|n| items.contains(n))))
}

fn has_free_kernel(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = a.basic(ctx, 0)?;
    has_free(ctx, &e, &a.varargs).map(Value::Bool)
}

/// `e.has_free(*patterns)`.
pub fn has_free(ctx: &Ctx<'_>, e: &Expr, patterns: &[Value]) -> Result<bool> {
    let Some(p0) = patterns.first() else {
        return Ok(false);
    };
    if patterns.len() == 1 && !matches!(p0, Value::Expr(_)) && non_basic_iterable(ctx, p0)? {
        return Err(NativeError::Core(Error::Type(NOT_UNPACKED.into())));
    }
    // `set(patterns)`
    for p in patterns {
        if let Some(t) = unhashable(ctx, p) {
            let message = if bela_core::cpython::minor() >= 14 {
                format!("cannot use '{t}' as a set element (unhashable type: '{t}')")
            } else {
                format!("unhashable type: '{t}'")
            };
            return Err(NativeError::Core(Error::Type(message)));
        }
    }
    // `has_xfree(set(patterns))`, then `_has`: equal nodes, instances of
    // the classes, the matchers. The expression patterns go to the engine
    // (remembered, as SymPy's `cacheit`); classes and host objects are
    // tested on the nodes here.
    let mut exprs = Vec::with_capacity(patterns.len());
    let mut others = vec![];
    for p in patterns {
        if let Value::Expr(pe) = p {
            exprs.push(pe.clone());
        } else if ctx.host.is_type(p) {
            others.push(p.clone());
        } else {
            match ctx.host.try_sympify(ctx.core, p, true)? {
                Some(Value::Expr(pe)) => exprs.push(pe),
                Some(other) => others.push(other),
                None => {}
            }
        }
    }
    if !exprs.is_empty() && ctx.core.has_free_patterns(e, &exprs)? {
        return Ok(true);
    }
    if others.is_empty() {
        return Ok(false);
    }
    let nodes = if ctx.core.has_binding_nodes(e) {
        ctx.core.iterfreeargs(e)?
    } else {
        bela_core::traverse::post_order(std::slice::from_ref(e))
    };
    for p in &others {
        if ctx.host.is_type(p) {
            if ctx
                .host
                .instances(&nodes, std::slice::from_ref(p))?
                .contains(&true)
            {
                return Ok(true);
            }
            continue;
        }
        // A host object without a native node: compared by equality.
        for n in &nodes {
            if ctx.host.eq(&Value::Expr(n.clone()), p)? {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

fn pair(c: Expr, terms: Vec<Expr>) -> Value {
    Value::Tuple(vec![
        Value::Expr(c),
        Value::Tuple(terms.into_iter().map(Value::Expr).collect()),
    ])
}

/// A decomposition decision over borrowed expression data. Adapters only
/// encode these selections using their cached receiver/argument objects.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CoeffAddDecision {
    ZeroReceiver,
    Receiver,
    FirstTail,
    ZeroArgs,
    General,
}

/// The single no-dependency coefficient-selection rule. `first` is borrowed
/// from the receiver's argument representation; no allocation is needed.
/// Receiver data is lazy: Expr's constant policy must not force a deferred node.
#[inline]
pub fn coeff_add_decision<'a>(
    kind: CoeffAddKind,
    receiver: impl FnOnce() -> &'a Expr,
    first: Option<&Expr>,
) -> CoeffAddDecision {
    use CoeffAddDecision::*;
    match kind {
        CoeffAddKind::Expr => ZeroReceiver,
        CoeffAddKind::Number => {
            if is_rational(receiver()) {
                Receiver
            } else {
                ZeroReceiver
            }
        }
        CoeffAddKind::Add => match first {
            None => General,
            Some(first) if matches!(first.node(), Node::Add(_)) => General,
            Some(first) if is_rational(first) && !first.is_zero() => FirstTail,
            Some(_) => ZeroArgs,
        },
    }
}

fn no_deps(ctx: &Ctx<'_>, kind: CoeffAddKind, e: Expr) -> Value {
    if kind == CoeffAddKind::Add {
        let (coeff, rest) = coeff_terms(&e);
        return pair(coeff.unwrap_or_else(|| ctx.core.integer(0)), rest);
    }
    match coeff_add_decision(kind, || &e, None) {
        CoeffAddDecision::Receiver => pair(e, vec![]),
        CoeffAddDecision::ZeroReceiver => pair(ctx.core.integer(0), vec![e]),
        _ => unreachable!("non-additive coefficient decision"),
    }
}

/// `Expr.as_coeff_add(*deps)`: `(self, ())` when `self` has none of `deps`
/// free, else `(0, (self,))`.
fn expr_as_coeff_add(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = a.basic(ctx, 0)?;
    if !a.varargs.is_empty() && !has_free(ctx, &e, &a.varargs)? {
        return Ok(pair(e, vec![]));
    }
    Ok(no_deps(ctx, CoeffAddKind::Expr, e))
}

/// `Number.as_coeff_add(*deps)`: `(self, ())` for a rational, else `(0,
/// (self,))`.
fn number_as_coeff_add(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = a.basic(ctx, 0)?;
    Ok(no_deps(ctx, CoeffAddKind::Number, e))
}

fn is_rational(e: &Expr) -> bool {
    matches!(
        e.node(),
        Node::Number(Number::Integer(_) | Number::Rational(_))
    )
}

/// `self.args[0].as_coeff_add()` past `Add`: the rational coefficient and
/// the other terms, or None (zero) with the terms unchanged.
fn coeff_terms(e: &Expr) -> (Option<Expr>, Vec<Expr>) {
    let args = sympy_args(e);
    let Some(first) = args.first() else {
        return (None, args);
    };
    match coeff_add_decision(CoeffAddKind::Add, || e, Some(first)) {
        CoeffAddDecision::FirstTail => (Some(first.clone()), args[1..].to_vec()),
        CoeffAddDecision::General if matches!(first.node(), Node::Add(_)) => {
            match coeff_terms(first) {
                (Some(c), mut rest) => {
                    rest.extend_from_slice(&args[1..]);
                    (Some(c), rest)
                }
                (None, _) => (None, args),
            }
        }
        _ => (None, args),
    }
}

/// `Add.as_coeff_add(*deps)`: with `deps`, the sum of the terms free of
/// them (`_new_rawargs`) and the others; else the rational term and the
/// rest.
fn add_as_coeff_add(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = a.basic(ctx, 0)?;
    let c = ctx.core;
    if !a.varargs.is_empty() {
        // The terms' `has_free(*deps)`: the engine's (remembered) for
        // expression `deps`, the general method otherwise.
        let exprs: Option<Vec<Expr>> = a.varargs.iter().map(|v| v.as_expr().cloned()).collect();
        if let Some(deps) = exprs {
            let (free, dep) = c.add_coeff_add_deps(&e, &deps)?;
            return Ok(pair(free, dep));
        }
        let (mut dep, mut free) = (vec![], vec![]);
        for t in sympy_args(&e) {
            if has_free(ctx, &t, &a.varargs)? {
                dep.push(t);
            } else {
                free.push(t);
            }
        }
        let free = match free.len() {
            0 => c.integer(0),
            1 => free.pop().expect("one term"),
            _ => c.add_unevaluated(free)?,
        };
        return Ok(pair(free, dep));
    }
    Ok(no_deps(ctx, CoeffAddKind::Add, e))
}
