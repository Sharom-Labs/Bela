//! Sums, products and integrals: `summation`, `product`, `integrate`,
//! `Expr.integrate`, and `doit` of `Sum`, `Product` and `Integral`; the
//! construction of the classes with limits (`limits`).
use bela_concrete::prelude::ConvergenceContext as _;
#[allow(unused_imports)]
use bela_concrete::prelude::*;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

// prep-N14: shared constructor, integral operation owner.
pub use bela_native_concrete_support::limits;
pub use bela_native_integrals::ops::concrete_integral::{EXPR_INTEGRATE, INTEGRAL_DOIT, INTEGRATE};

use bela_core::{Compound, Error, Expr, Node};

use crate::bind::Args;
use crate::context::Ctx;
use crate::context::options::option;
use crate::error::{NativeError, Result};
use crate::op::{Op, Ty, pos, varargs, varkw};
use crate::value::Value;

pub use limits::{construct, integral_new, limits_new, process_limits};

macro_rules! constructor {
    ($id:ident, $kind:ident, $path:literal) => {
        pub static $id: Op = Op::function(
            stringify!($kind),
            $path,
            &[
                pos("function", Ty::Any),
                varargs("symbols", Ty::Any),
                varkw("assumptions"),
            ],
            Ty::Any,
            |c, a| construct(c, Compound::$kind, a.value(0), &a.varargs, a.varkw.clone()),
        );
    };
}

constructor!(SUM_NEW, Sum, "sympy.concrete.summations.Sum");
constructor!(PRODUCT_NEW, Product, "sympy.concrete.products.Product");
constructor!(INTEGRAL_NEW, Integral, "sympy.integrals.integrals.Integral");
crate::register_ops! { SUM_NEW, PRODUCT_NEW, INTEGRAL_NEW, SUMMATION_MANY }

/// Use the same constructor descriptor from Python's class slot and the
/// named C and parser calls. The class slot preserves the type of subclasses.
pub fn constructor_for(kind: Compound) -> Option<&'static Op> {
    Some(match kind {
        Compound::Sum => &SUM_NEW,
        Compound::Product => &PRODUCT_NEW,
        Compound::Integral => &INTEGRAL_NEW,
        _ => return None,
    })
}

pub static SUMMATION: Op = Op::function(
    "summation",
    "sympy.concrete.summations.summation",
    &[
        pos("f", Ty::Any),
        varargs("symbols", Ty::Any),
        varkw("kwargs"),
    ],
    Ty::Any,
    summation,
);
pub static PRODUCT: Op = Op::function(
    "product",
    "sympy.concrete.products.product",
    &[varargs("args", Ty::Any), varkw("kwargs")],
    Ty::Any,
    product,
);
pub static SUM_DOIT: Op = Op::method(
    "Sum.doit",
    "sympy.concrete.summations.Sum.doit",
    "Sum",
    &[pos("self", Ty::Basic), varkw("hints")],
    Ty::Any,
    limits_doit,
);
pub static PRODUCT_DOIT: Op = Op::method(
    "Product.doit",
    "sympy.concrete.products.Product.doit",
    "Product",
    &[pos("self", Ty::Basic), varkw("hints")],
    Ty::Any,
    limits_doit,
);

pub static SUM_IS_CONVERGENT: Op = Op::method(
    "Sum.is_convergent",
    "sympy.concrete.summations.Sum.is_convergent",
    "Sum",
    &[pos("self", Ty::Basic)],
    Ty::Expr,
    |c, a| convergence(c, a, Convergence::Sum),
);
pub static SUM_IS_ABSOLUTELY_CONVERGENT: Op = Op::method(
    "Sum.is_absolutely_convergent",
    "sympy.concrete.summations.Sum.is_absolutely_convergent",
    "Sum",
    &[pos("self", Ty::Basic)],
    Ty::Expr,
    |c, a| convergence(c, a, Convergence::SumAbsolutely),
);
pub static PRODUCT_IS_CONVERGENT: Op = Op::method(
    "Product.is_convergent",
    "sympy.concrete.products.Product.is_convergent",
    "Product",
    &[pos("self", Ty::Basic)],
    Ty::Expr,
    |c, a| convergence(c, a, Convergence::Product),
);

enum Convergence {
    Sum,
    SumAbsolutely,
    Product,
}

/// `is_convergent()` of the sum or product's function over its first
/// limit `(i, a, b)`.
fn convergence(ctx: &Ctx<'_>, a: &Args, which: Convergence) -> Result<Value> {
    let e = a.basic(ctx, 0)?;
    let args = e.args();
    let index_error = || NativeError::Core(Error::Index("tuple index out of range".into()));
    let (f, l) = (
        args.first().ok_or_else(index_error)?,
        args.get(1).ok_or_else(index_error)?,
    );
    let [i, lo, hi] = l.args() else {
        return Err(index_error());
    };
    let c = ctx.core;
    let r = ctx.detached(|| match which {
        Convergence::Sum => c.sum_is_convergent(f, i, lo, hi),
        Convergence::SumAbsolutely => c.sum_is_absolutely_convergent(f, i, lo, hi),
        Convergence::Product => c.product_is_convergent(f, i, lo, hi),
    })?;
    Ok(Value::Expr(r))
}

fn is_kind(v: &Value, kind: Compound) -> bool {
    matches!(v, Value::Expr(e) if matches!(e.node(), Node::Compound(k, _) if *k == kind))
}

/// `Sum(...).doit(deep)` / `Product(...).doit(deep)` (the other hints
/// are not read).
fn doit_limits(ctx: &Ctx<'_>, e: &Expr, deep: bool) -> Result<Value> {
    let c = ctx.core;
    Ok(Value::Expr(ctx.detached(|| c.limits_doit(e, deep))?))
}

fn limits_doit(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let deep = match option(&a.varkw, "deep") {
        Some(v) => ctx.truthy(v)?,
        None => true,
    };
    let e = a.basic(ctx, 0)?;
    doit_limits(ctx, &e, deep)
}

/// `summation(f, *symbols)` and `product(f, *symbols)`: `cls(f,
/// *symbols)` done (not deep), unless it doesn't stay a `cls`.
fn evaluate(
    ctx: &Ctx<'_>,
    kind: Compound,
    f: Value,
    symbols: &[Value],
    kwargs: Vec<(String, Value)>,
) -> Result<Value> {
    let s = construct(ctx, kind, f, symbols, kwargs)?;
    match &s {
        Value::Expr(e) if is_kind(&s, kind) => doit_limits(ctx, e, false),
        _ => Ok(s),
    }
}

fn summation(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    evaluate(ctx, Compound::Sum, a.value(0), &a.varargs, a.varkw.clone())
}

fn product(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let Some((f, symbols)) = a.varargs.split_first() else {
        return Err(NativeError::Core(Error::Type(
            "ExprWithLimits.__new__() missing 1 required positional argument: 'function'".into(),
        )));
    };
    evaluate(ctx, Compound::Product, f.clone(), symbols, a.varkw.clone())
}

bela_native_base::independent_call!(
    SUMMATION_MANY,
    "summation_many",
    SUMMATION,
    Some(8),
    summation_request,
    "summation",
    ">>> from sympy_bela import summation_many\n\
     >>> from sympy_bela.sympy import symbols\n\
     >>> n = symbols(\"n\")\n\
     >>> summation_many([n, n**2], (n, 1, 3))\n\
     [6, 14]\n"
);

fn summation_request(_: &Ctx<'_>, a: &Args) -> bool {
    use bela_native_base::independent_calls::scalar_tree;
    a.varkw.is_empty()
        && matches!(a.given(0), Some(Value::Expr(e)) if scalar_tree(e, &[]))
        && !a.varargs.is_empty()
        && a.varargs.iter().all(|limit| {
            let Value::Tuple(items) = limit else {
                return false;
            };
            let [Value::Expr(i), lo, hi] = items.as_slice() else {
                return false;
            };
            matches!(i.node(), Node::Symbol(_))
                && [lo, hi].into_iter().all(|v| match v {
                    Value::Int(_) => true,
                    Value::Expr(e) => scalar_tree(e, &[]),
                    _ => false,
                })
        })
}
