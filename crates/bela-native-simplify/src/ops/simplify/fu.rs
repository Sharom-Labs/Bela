//! `sympy.simplify.fu`'s rules (`TR0` ... `TR22`, `TRmorrie`, `TRpower`,
//! `L`, `sincos_to_sum`) and helpers (`trig_split`, `as_f_sign_1`) over
//! the engine's (`bela_simplify::fu`). A rule's argument is a SymPy
//! object; any other value is returned as given by the rules SymPy runs
//! through `bottom_up` (which skips an object without `args`), and raises
//! the `AttributeError`/`TypeError` of SymPy's first method call in the
//! others.
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_simplify::prelude::FuContext as _;
#[allow(unused_imports)]
use bela_simplify::prelude::*;

use bela_core::Expr;

use crate::bind::Args;
use crate::context::Ctx;
use bela_core::Error;

use crate::error::{NativeError, Result};
use crate::op::{Lit, Op, Param, Ty, opt, pos};
use crate::value::Value;

const RV: Param = pos("rv", Ty::Expr);
const MAX_POW: &[Param] = &[
    RV,
    opt("max", Ty::Any, Lit::Int(4)),
    opt("pow", Ty::Truthy, Lit::Bool(false)),
];
const FIRST: &[Param] = &[RV, opt("first", Ty::Truthy, Lit::Bool(true))];

/// `TR<n>` statics: `rule!(STAT, "name", params, kernel)`.
macro_rules! rule {
    ($stat:ident, $name:literal, $params:expr, $kernel:expr) => {
        pub static $stat: Op = Op::function(
            $name,
            concat!("sympy.simplify.fu.", $name),
            $params,
            Ty::Expr,
            $kernel,
        );
    };
}

/// The plain rules (one argument).
macro_rules! plain {
    ($($stat:ident $name:literal $kernel:ident;)*) => {
        $(
            rule!($stat, $name, &[RV], $kernel);
            fn $kernel(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
                one(ctx, a, $name)
            }
        )*
    };
}

plain! {
    TR0 "TR0" tr0;
    TR1 "TR1" tr1;
    TR2 "TR2" tr2;
    TR3 "TR3" tr3;
    TR4 "TR4" tr4;
    TR7 "TR7" tr7;
    TR9 "TR9" tr9;
    TR10I "TR10i" tr10i;
    TR12I "TR12i" tr12i;
    TR13 "TR13" tr13;
    TRMORRIE "TRmorrie" trmorrie;
    TR111 "TR111" tr111;
    TRPOWER "TRpower" trpower;
    L "L" l;
}

rule!(
    SINCOS_TO_SUM,
    "sincos_to_sum",
    &[pos("expr", Ty::Expr)],
    sincos_to_sum
);
rule!(
    TR2I,
    "TR2i",
    &[RV, opt("half", Ty::Truthy, Lit::Bool(false))],
    tr2i
);
rule!(TR5, "TR5", MAX_POW, tr5);
rule!(TR6, "TR6", MAX_POW, tr6);
rule!(TR15, "TR15", MAX_POW, tr15);
rule!(TR16, "TR16", MAX_POW, tr16);
rule!(TR22, "TR22", MAX_POW, tr22);
rule!(TR8, "TR8", FIRST, tr8);
rule!(TR10, "TR10", FIRST, tr10);
rule!(TR12, "TR12", FIRST, tr12);
rule!(TR14, "TR14", FIRST, tr14);
rule!(TR11, "TR11", &[RV, opt("base", Ty::Any, Lit::None)], tr11);
pub static TRIG_SPLIT: Op = Op::function(
    "trig_split",
    "sympy.simplify.fu.trig_split",
    &[
        pos("a", Ty::Expr),
        pos("b", Ty::Expr),
        opt("two", Ty::Truthy, Lit::Bool(false)),
    ],
    Ty::Any,
    trig_split,
);
pub static AS_F_SIGN_1: Op = Op::function(
    "as_f_sign_1",
    "sympy.simplify.fu.as_f_sign_1",
    &[pos("e", Ty::Expr)],
    Ty::Any,
    as_f_sign_1,
);

/// `fu(rv, measure=lambda x: (L(x), x.count_ops()))`: the engine's
/// strategy, with a host `measure` called back and its results compared
/// with the host's `<`.
pub static FU: Op = Op::function(
    "fu",
    "sympy.simplify.fu.fu",
    &[RV, opt("measure", Ty::Callable, Lit::Name("fu_measure"))],
    Ty::Expr,
    fu,
);

fn fu(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = ctx.sympify_expr(&a.value(0))?;
    let m = a.value(1);
    if ctx.host.is_builtin(&m, "fu_measure") {
        return Ok(Value::Expr(ctx.detached(|| ctx.core.fu(&e))?));
    }
    // A host error that is not an engine error waits here while the
    // engine unwinds.
    let held: std::cell::RefCell<Option<NativeError>> = Default::default();
    let hold = |err: NativeError| match err {
        NativeError::Core(e) => e,
        other => {
            held.borrow_mut().get_or_insert(other);
            Error::Unsupported("fu: measure failed".into())
        }
    };
    let key = |x: &Expr| {
        ctx.host
            .call(&m, vec![Value::Expr(x.clone())])
            .map_err(hold)
    };
    let lt = |x: &Value, y: &Value| ctx.host.compare("<", x, y).map_err(hold);
    let r = ctx
        .core
        .fu_with(&e, &bela_simplify::fu::FuMeasure { key: &key, lt: &lt });
    if let Some(err) = held.into_inner() {
        return Err(err);
    }
    Ok(Value::Expr(r?))
}

/// The rule's argument when it is a SymPy object.
fn basic(ctx: &Ctx<'_>, v: &Value) -> Option<Expr> {
    match v {
        Value::Expr(e) => Some(e.clone()),
        Value::Payload(__n16_payload_0)
            if bela_native_polys::models::transport::POLY
                .borrow(&__n16_payload_0)
                .is_some_and(|__n16_data| matches!(__n16_data, _)) =>
        {
            let _ = bela_native_polys::models::transport::POLY
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            ctx.convert(v).ok()
        }
        _ => None,
    }
}

/// Python's `AttributeError` for `v.<attr>`.
fn no_attribute(ctx: &Ctx<'_>, v: &Value, attr: &str) -> NativeError {
    NativeError::Core(Error::Attribute(format!(
        "'{}' object has no attribute '{attr}'",
        ctx.host.type_name(v)
    )))
}

/// The SymPy argument of a rule, or (`Err(value)`) a value it returns as
/// given (`bottom_up`) or the error of its first method call.
fn arg(ctx: &Ctx<'_>, a: &Args, name: &str) -> std::result::Result<Expr, Result<Value>> {
    let v = a.value(0);
    if let Some(e) = basic(ctx, &v) {
        return Ok(e);
    }
    let is_str = matches!(v, Value::Str(_)) || ctx.string_value(&v).is_some();
    Err(match name {
        "TR0" => Err(no_attribute(ctx, &v, "normal")),
        "sincos_to_sum" => Err(no_attribute(ctx, &v, "has")),
        "TR4" if is_str => Err(NativeError::Core(Error::Type(
            "replace() argument 1 must be str, not function".into(),
        ))),
        "TR4" => Err(no_attribute(ctx, &v, "replace")),
        "L" if is_str => Err(NativeError::Core(Error::Type(
            "count() argument 1 must be str, not FunctionClass".into(),
        ))),
        "L" => Err(no_attribute(ctx, &v, "count")),
        _ => Ok(v),
    })
}

/// `arg`, returning from the kernel for a non-SymPy value.
macro_rules! arg {
    ($ctx:expr, $a:expr, $name:expr) => {
        match arg($ctx, $a, $name) {
            Ok(e) => e,
            Err(r) => return r,
        }
    };
}

fn one(ctx: &Ctx<'_>, a: &Args, name: &str) -> Result<Value> {
    let e = arg!(ctx, a, name);
    Ok(Value::Expr(
        ctx.detached(|| ctx.core.fu_rule(name, &e, 4, false))?,
    ))
}

fn sincos_to_sum(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    one(ctx, a, "sincos_to_sum")
}

fn tr2i(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = arg!(ctx, a, "TR2i");
    let half = ctx.truthy(&a.value(1))?;
    Ok(Value::Expr(
        ctx.detached(|| ctx.core.fu_rule("TR2i", &e, 4, half))?,
    ))
}

/// The rules with `max` (`int(max)`) and `pow` (`bool(pow)`).
fn max_pow(ctx: &Ctx<'_>, a: &Args, name: &str) -> Result<Value> {
    let e = arg!(ctx, a, name);
    let max = ctx.host.int(&a.value(1))?;
    // `max` is only compared with the power's exponent: past a machine word
    // it is the word's bound (SymPy compares Python ints).
    let max = max.to_i64().unwrap_or(if max.is_negative() {
        i64::MIN
    } else {
        i64::MAX
    });
    let pow = ctx.truthy(&a.value(2))?;
    Ok(Value::Expr(
        ctx.detached(|| ctx.core.fu_rule(name, &e, max, pow))?,
    ))
}

fn tr5(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    max_pow(ctx, a, "TR5")
}

fn tr6(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    max_pow(ctx, a, "TR6")
}

fn tr15(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    max_pow(ctx, a, "TR15")
}

fn tr16(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    max_pow(ctx, a, "TR16")
}

fn tr22(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    max_pow(ctx, a, "TR22")
}

fn first(ctx: &Ctx<'_>, a: &Args, name: &str) -> Result<Value> {
    let e = arg!(ctx, a, name);
    let first = ctx.truthy(&a.value(1))?;
    Ok(Value::Expr(
        ctx.detached(|| ctx.core.fu_rule_first(name, &e, first))?,
    ))
}

fn tr8(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    first(ctx, a, "TR8")
}

fn tr10(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    first(ctx, a, "TR10")
}

fn tr12(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    first(ctx, a, "TR12")
}

fn tr14(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    first(ctx, a, "TR14")
}

/// `TR11(rv, base=None)`.
fn tr11(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = arg!(ctx, a, "TR11");
    let base = a.value(1);
    // SymPy tests `if base:`, so a false base (0) is no base.
    if base.is_none() || !ctx.truthy(&base)? {
        return Ok(Value::Expr(
            ctx.detached(|| ctx.core.fu_rule("TR11", &e, 4, false))?,
        ));
    }
    let b = ctx.sympify_expr(&base)?;
    Ok(Value::Expr(ctx.detached(|| ctx.core.fu_tr11_base(&e, &b))?))
}

/// `trig_split(a, b, two=False)`: `(gcd, n1, n2, a, b, iscos)` or None.
fn trig_split(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let x = ctx.sympify_expr(&a.value(0))?;
    let y = ctx.sympify_expr(&a.value(1))?;
    let two = ctx.truthy(&a.value(2))?;
    Ok(match ctx.core.trig_split_pub(&x, &y, two)? {
        None => Value::None,
        Some((g, n1, n2, p, q, f)) => Value::Tuple(vec![
            Value::Expr(g),
            Value::Int(n1.into()),
            Value::Int(n2.into()),
            Value::Expr(p),
            Value::Expr(q),
            Value::Bool(f),
        ]),
    })
}

/// `as_f_sign_1(e)`: `(g, a, s)` or None.
fn as_f_sign_1(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let v = a.value(0);
    let Some(e) = basic(ctx, &v) else {
        return Err(no_attribute(ctx, &v, "is_Add"));
    };
    Ok(match ctx.core.as_f_sign_1_pub(&e)? {
        None => Value::None,
        // The gcd match's sign is the Python int `n2`; the exact match
        // (an argument of +-1) returns that argument.
        Some((g, f, s))
            if !e
                .args()
                .iter()
                .any(|t| t.is_one() || *t == ctx.core.integer(-1)) =>
        {
            let n2 = if s.is_one() { 1 } else { -1 };
            Value::Tuple(vec![Value::Expr(g), Value::Expr(f), Value::int(n2)])
        }
        Some((g, f, s)) => Value::Tuple(vec![Value::Expr(g), Value::Expr(f), Value::Expr(s)]),
    })
}
