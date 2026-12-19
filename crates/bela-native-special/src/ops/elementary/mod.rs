//! `Pow.__new__` over values, and the roots built on it: `sqrt`, `cbrt`,
//! `root`.
//!
//! [`pow_new`] is SymPy's `Pow.__new__(cls, b, e, evaluate=None)`: both
//! arguments strictly sympified, relationals refused, SymPy's deprecation
//! warning for a non-`Expr` argument, the engine's power (evaluated or
//! not), and the host's constructor postprocessors. The Python `Pow`
//! constructor and the root functions share it.

use bela_core::{Error, Expr, Node};

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::{NativeError, Result};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::value::Value;

pub static SQRT: Op = Op::function(
    "sqrt",
    "sympy.functions.elementary.miscellaneous.sqrt",
    &[
        pos("arg", Ty::Basic),
        opt("evaluate", Ty::Truthy, Lit::None),
    ],
    Ty::Expr,
    sqrt,
);

pub static CBRT: Op = Op::function(
    "cbrt",
    "sympy.functions.elementary.miscellaneous.cbrt",
    &[
        pos("arg", Ty::Basic),
        opt("evaluate", Ty::Truthy, Lit::None),
    ],
    Ty::Expr,
    cbrt,
);

pub static ROOT: Op = Op::function(
    "root",
    "sympy.functions.elementary.miscellaneous.root",
    &[
        pos("arg", Ty::Any),
        pos("n", Ty::Any),
        opt("k", Ty::Any, Lit::Int(0)),
        opt("evaluate", Ty::Truthy, Lit::None),
    ],
    Ty::Expr,
    root,
);

/// `Pow(b, e, evaluate=evaluate)` (see the module docs); None where a
/// postprocessor makes the power `None` (quantum operators).
pub fn pow_new(ctx: &Ctx<'_>, b: &Value, e: &Value, evaluate: &Value) -> Result<Value> {
    let (b, e) = (ctx.strict_sympify(b)?, ctx.strict_sympify(e)?);
    let args = [b, e];
    if args
        .iter()
        .any(|a| matches!(a.node(), Node::Compound(k, _) if k.is_relational()))
    {
        return Err(NativeError::Core(Error::Type(
            "Relational cannot be used in Pow".into(),
        )));
    }
    for a in &args {
        // A native node's classes are the engine's; a host-defined class
        // (an opaque node) is asked.
        let native_expr = match a.node() {
            Node::Number(_) | Node::Symbol(_) | Node::Add(_) | Node::Mul(_) | Node::Pow(_) => true,
            Node::Opaque(..) => false,
            _ => bela_printing::mro::mro(a).contains(&"Expr"),
        };
        if native_expr
            || ctx
                .host
                .instances(std::slice::from_ref(a), &[Value::Class("Expr".into())])?[0]
        {
            continue;
        }
        let name = ctx.host.type_name(&Value::Expr(a.clone()));
        ctx.host.deprecation_warning(
            &format!(
                "\n    Using non-Expr arguments in Pow is deprecated (in this case, one of the\n    \
                 arguments is of type '{name}').\n\n    If you really did intend to construct a power \
                 with this base, use the **\n    operator instead."
            ),
            "1.7",
            "non-expr-args-deprecated",
            4,
        )?;
    }
    let evaluate = match evaluate {
        Value::None => bela_core::parameters::evaluate(),
        v => ctx.truthy(v)?,
    };
    let [b, e] = args;
    if evaluate {
        non_expr_base(ctx, &b, &e)?;
    }
    let core = ctx.core;
    // A matrix base: `Pow.__new__`'s own rules and `b._eval_power(e)`
    // (`MatPow`), returned as they are (not `b**e`, which evaluates).
    if evaluate && let Some(r) = bela_matrices::expressions::ops::pow_constructor(&b, &e)? {
        return Ok(Value::Expr(r));
    }
    let r = if evaluate {
        core.pow(&b, &e)
    } else {
        core.pow_unevaluated(&b, &e)
    };
    if pow_is_none(&r, &b, &e) {
        return Ok(Value::None);
    }
    ctx.host.postprocess(Value::Expr(r?))
}

/// SymPy's evaluated `Pow.__new__` with a base that is not an `Expr` (a
/// set, a boolean, a `Tuple`) and has no `_eval_power`: past the exponents
/// it answers itself (0, 1, `zoo`, `nan`), `oo` fails comparing the base,
/// a `BooleanAtom` refuses arithmetic, and anything else reaches
/// `b._eval_power(e)`, which the class lacks.
fn non_expr_base(ctx: &Ctx<'_>, b: &Expr, e: &Expr) -> Result<()> {
    use bela_core::{Number, Special};
    if matches!(
        b.node(),
        Node::Number(_) | Node::Symbol(_) | Node::Add(_) | Node::Mul(_) | Node::Pow(_)
    ) {
        return Ok(());
    }
    let mro = bela_printing::mro::mro(b);
    if !mro
        .iter()
        .any(|c| matches!(*c, "Set" | "Boolean" | "Tuple"))
        || mro.contains(&"Expr")
        || ctx.host.has_attr(&Value::Expr(b.clone()), "_eval_power")
    {
        return Ok(());
    }
    match e.node() {
        Node::Number(Number::Integer(i)) if i.is_zero() || i.is_one() => return Ok(()),
        Node::Special(Special::ComplexInfinity | Special::NaN) => return Ok(()),
        Node::Special(Special::Infinity) => {
            return Err(NativeError::Core(Error::Type(
                "Can only compare inequalities with Expr".into(),
            )));
        }
        _ => {}
    }
    if mro.contains(&"BooleanAtom") {
        return Err(NativeError::Core(Error::Type(
            "BooleanAtom not allowed in this context.".into(),
        )));
    }
    Err(NativeError::Core(Error::Attribute(format!(
        "'{}' object has no attribute '_eval_power'",
        ctx.host.type_name(&Value::Expr(b.clone()))
    ))))
}

// prep-N14: owner policy retains the exact deferred-error consumption order.
fn pow_is_none(r: &bela_core::Result<Expr>, a: &Expr, b: &Expr) -> bool {
    crate::registry::extensions().iter().any(|bundle| {
        bundle.power_result_none.iter().any(|policy| policy(r,a,b))
    })
}

/// `sqrt(arg, evaluate=None)`: `Pow(arg, S.Half, evaluate=evaluate)`.
fn sqrt(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let half = ctx.core.rational(1, 2)?;
    pow_new(ctx, &a.value(0), &Value::Expr(half), &a.value(1))
}

/// `cbrt(arg, evaluate=None)`: `Pow(arg, Rational(1, 3), evaluate=evaluate)`.
fn cbrt(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let third = ctx.core.rational(1, 3)?;
    pow_new(ctx, &a.value(0), &Value::Expr(third), &a.value(1))
}

/// `root(arg, n, k=0, evaluate=None)`: SymPy's
///
/// ```python
/// n = sympify(n)
/// if k:
///     return Mul(Pow(arg, S.One/n, evaluate=evaluate), S.NegativeOne**(2*k/n), evaluate=evaluate)
/// return Pow(arg, 1/n, evaluate=evaluate)
/// ```
///
/// with the host's operators for `1/n`, `2*k/n` and `**` (Python's, or the
/// engine's under the thread's `evaluate`).
fn root(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (arg, k, evaluate) = (a.value(0), a.value(2), a.value(3));
    let n = ctx.sympify(&a.value(1))?;
    let core = ctx.core;
    let inv = ctx.host.div(core, &Value::Int(1.into()), &n)?;
    if !ctx.truthy(&k)? {
        return pow_new(ctx, &arg, &inv, &evaluate);
    }
    let p = pow_new(ctx, &arg, &inv, &evaluate)?;
    let two_k = crate::raw_ops::scalar_binary(
        ctx,
        crate::Arith::Mul,
        &Value::Int(2.into()),
        &k,
    )?;
    let exp = ctx.sympify_expr(&ctx.host.div(core, &two_k, &n)?)?;
    let minus_one = core.integer(-1);
    let sign = if bela_core::parameters::evaluate() {
        core.pow(&minus_one, &exp)?
    } else {
        core.pow_unevaluated(&minus_one, &exp)?
    };
    let evaluate = match evaluate {
        Value::None => bela_core::parameters::evaluate(),
        v => ctx.truthy(&v)?,
    };
    let factors = vec![ctx.strict_sympify(&p)?, sign];
    let r = if evaluate {
        core.mul(factors)?
    } else {
        core.mul_unevaluated(factors)?
    };
    ctx.host.postprocess(Value::Expr(r))
}
