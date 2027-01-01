//! `EvalfMixin.evalf` (and its alias `n`) and `N`: the options read as
//! SymPy reads them, then the engine's `evalf`.

use bela_core::ext::physics_heads::{
    PID_CONTROLLER, STATE_SPACE, TRANSFER_FUNCTION, TRANSFER_FUNCTION_MATRIX,
};
use bela_core::{Chop, Error, EvalfOptions, Expr, Node, Special};

use crate::bind::{Args, bind};
use crate::context::{Ctx, Items, SympifyOptions};
use crate::error::{NativeError, Result};
use crate::op::{Lit, Op, Ty, opt, pos, varkw};
use crate::value::Value;

pub static EVALF: Op = Op::method(
    "EvalfMixin.evalf",
    "sympy.core.evalf.EvalfMixin.evalf",
    "EvalfMixin",
    &[
        pos("self", Ty::Basic),
        opt("n", Ty::Int, Lit::Int(15)),
        opt("subs", Ty::Any, Lit::None),
        opt("maxn", Ty::Int, Lit::Int(100)),
        opt("chop", Ty::Any, Lit::Bool(false)),
        opt("strict", Ty::Truthy, Lit::Bool(false)),
        opt("quad", Ty::Any, Lit::None),
        opt("verbose", Ty::Truthy, Lit::Bool(false)),
    ],
    Ty::Basic,
    evalf,
);

pub static N: Op = Op::function(
    "N",
    "sympy.core.evalf.N",
    &[
        pos("x", Ty::Expr),
        opt("n", Ty::Int, Lit::Int(15)),
        varkw("options"),
    ],
    Ty::Basic,
    n_of,
);

pub use crate::error::evalf_error;

/// `isinstance(e, Number)`.
fn is_number_class(e: &Expr) -> bool {
    e.as_number().is_some()
        || matches!(
            e.node(),
            Node::Special(Special::Infinity | Special::NegativeInfinity | Special::NaN)
        )
}

/// A control-system object whose `_eval_evalf` SymPy's `evalf` calls.
fn is_control(e: &Expr) -> bool {
    matches!(
        e.node(),
        Node::Compound(
            TRANSFER_FUNCTION | PID_CONTROLLER | TRANSFER_FUNCTION_MATRIX | STATE_SPACE,
            _
        )
    )
}

/// SymPy's `_mag(x)` of a number: its decimal magnitude.
fn mag(x: f64) -> i64 {
    let xpos = x.abs();
    if xpos == 0.0 || !xpos.is_finite() {
        return 0;
    }
    let mut digits = xpos.log10().ceil() as i64;
    if xpos / 10f64.powi(i32::try_from(digits).expect("binary64 decimal exponent fits i32")) >= 1.0
    {
        digits += 1;
    }
    digits
}

/// `self.evalf(n, subs, maxn, chop, strict, quad, verbose)`.
fn evalf(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let recv = a.value(0);
    let n = match a.value(1) {
        Value::None => Value::int(15),
        n => n,
    };
    let subs_arg = a.value(2);
    let subs = match &subs_arg {
        Value::None => None,
        s => match ctx.items(s)? {
            Some(Items::Mapping(kv)) => Some(
                kv.iter()
                    .map(|(k, v)| Ok((ctx.sympify(k)?, ctx.sympify(v)?)))
                    .collect::<Result<Vec<_>>>()?,
            ),
            _ => {
                return Err(NativeError::Core(Error::Type(
                    "subs must be given as a dictionary".into(),
                )));
            }
        },
    };
    let maxn = a.value(3);
    if let Value::Expr(e) = &recv
        && is_number_class(e)
        && ctx.host.eq_bool(&n, true)?
    {
        // `rv = self.evalf(2, ...); return rv.round(1 - _mag(rv))`.
        let subs_v = match &subs {
            Some(l) if !l.is_empty() => Value::Dict(l.clone()),
            Some(_) => Value::List(vec![]),
            None => Value::None,
        };
        let positional = vec![
            recv.clone(),
            Value::int(2),
            subs_v,
            maxn.clone(),
            a.value(4),
            a.value(5),
            a.value(6),
            a.value(7),
        ];
        let rv = EVALF.run(ctx, &bind(&EVALF, positional, Vec::<(&str, Value)>::new())?)?;
        let m = mag(ctx.host.float(&rv)?);
        return match &rv {
            Value::Expr(e) => crate::kernel::round_expr(ctx, e, &Value::int(1 - m)),
            _ => ctx
                .host
                .call_method(&rv, "round", vec![Value::int(1 - m)], vec![]),
        };
    }
    let foreign = match &recv {
        Value::Expr(e) => is_control(e),
        _ => true,
    };
    if foreign
        && let Some(r) = ctx.host.evalf_hook(
            &recv,
            &[
                n.clone(),
                subs_arg.clone(),
                maxn.clone(),
                a.value(4),
                a.value(5),
                a.value(6),
                a.value(7),
            ],
        )?
    {
        return Ok(r);
    }
    if crate::object::instance::of(&recv).is_some() && !ctx.host.exports_containers() {
        return plain_evalf(ctx, a, &recv, &n);
    }
    let chop = match a.value(4) {
        Value::Bool(true) => Chop::On,
        Value::None | Value::Bool(false) => Chop::Off,
        c => match ctx.host.float(&c)? {
            t if t < 0.0 => Chop::On,
            t => Chop::Tol(t),
        },
    };
    let strict = ctx.truthy(&a.value(5))?;
    let subs = subs
        .map(|l| {
            let mut expressions = Vec::with_capacity(l.len());
            for (k, v) in &l {
                // A function class does not match an application, and evalf
                // accepts numerical substitutions, not replacement heads.
                let undefined_head = match k {
                    Value::Function(bela_core::raw::FunctionRef::Head(h)) => h.is_undefined(),
                    Value::Foreign(_) | Value::ClassIdentity(_) => ctx.host.instance_of(
                        k,
                        &Value::Class("sympy.core.function.UndefinedFunction".into()),
                    )?,
                    _ => false,
                };
                if !undefined_head {
                    expressions.push((ctx.convert(k)?, ctx.convert(v)?));
                }
            }
            Ok::<_, NativeError>(expressions)
        })
        .transpose()?;
    let quad_osc = match a.value(6) {
        Value::None => false,
        q => ctx.string_value(&q).is_some_and(|s| s == "osc"),
    };
    let int = |v: &Value| -> Result<i64> {
        let i = ctx.host.int(v)?;
        i.to_i64().ok_or_else(|| {
            NativeError::Core(Error::Overflow(
                "Python int too large to convert to C long".into(),
            ))
        })
    };
    let (n, maxn) = (int(&n)?, int(&maxn)?);
    let e = ctx.convert(&recv)?;
    let options = EvalfOptions {
        maxn,
        chop,
        strict,
        subs,
        quad_osc,
    };
    let c = ctx.core;
    // With the host lock held, as the binding ran it: most evaluations
    // are short, and releasing the lock costs more than they take.
    let r = c.evalf(&e, n, &options);
    Ok(Value::Expr(r.map_err(evalf_error)?))
}

/// `EvalfMixin.evalf` inherited by a native instance that is not a `Basic`
/// (physics `Vector`/`Dyadic`; object-M, G3 residue), as the
/// source's `evalf(x, prec + 4, options)` falls back for a type outside
/// its table: `x._eval_evalf(prec + 4)`; None, or a result with no
/// `as_real_imag`, retries `self._eval_evalf(prec)` (None returns `self`,
/// a non-number is returned as it is); an expression result is evaluated
/// to `n` digits.
fn plain_evalf(ctx: &Ctx<'_>, a: &Args, recv: &Value, n: &Value) -> Result<Value> {
    use crate::object::attr;
    if !matches!(a.value(2), Value::None) {
        return Err(NativeError::Core(Error::Unsupported(
            "evalf(subs=...) of a non-Basic object without a runtime".into(),
        )));
    }
    let digits = ctx.host.int(n)?.to_i64().unwrap_or(15);
    let prec = (((digits + 1) as f64) * 3.321_928_094_887_362_6)
        .round()
        .max(1.0) as i64;
    let evaluate = |v: &Value| -> Result<Value> {
        let mut positional = vec![v.clone(), n.clone()];
        positional.extend((2..8).map(|i| a.value(i)));
        EVALF.run(ctx, &bind(&EVALF, positional, Vec::<(&str, Value)>::new())?)
    };
    let first = attr::call(ctx, recv, "_eval_evalf", vec![Value::int(prec + 4)])?;
    if let Value::Expr(_) = first {
        return evaluate(&first);
    }
    let v = attr::call(ctx, recv, "_eval_evalf", vec![Value::int(prec)])?;
    match &v {
        Value::None => Ok(recv.clone()),
        Value::Expr(e) if e.is_number() => evaluate(&v),
        _ => Ok(v),
    }
}

pub static MINMAX_EVALF: Op = Op::method(
    "MinMaxBase.evalf",
    "sympy.functions.elementary.miscellaneous.MinMaxBase.evalf",
    "MinMaxBase",
    &[
        pos("self", Ty::Basic),
        opt("n", Ty::Any, Lit::Int(15)),
        varkw("options"),
    ],
    Ty::Any,
    minmax_evalf,
);
pub static MINMAX_N: Op = Op::method(
    "MinMaxBase.n",
    "sympy.functions.elementary.miscellaneous.MinMaxBase.n",
    "MinMaxBase",
    &[
        pos("self", Ty::Basic),
        crate::op::varargs("args", Ty::Any),
        varkw("kwargs"),
    ],
    Ty::Any,
    minmax_n,
);

/// Select the builtin public override, not the explicitly unbound mixin.
/// Host/user overrides are still resolved by the normal method-call path.
fn public_evalf_op(value: &Value) -> &'static Op {
    if matches!(value, Value::Expr(e) if matches!(e.node(), Node::Func(bela_core::Func::Min | bela_core::Func::Max, _)))
    {
        &MINMAX_EVALF
    } else {
        &EVALF
    }
}

/// `MinMaxBase.evalf(n=15, **options)`: `self.func(*[a.evalf(n,
/// **options) for a in self.args])`.
fn minmax_evalf(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = a.value(0);
    let n = a.value(1);
    let kw: Vec<(&str, Value)> = a
        .varkw
        .iter()
        .map(|(k, v)| (k.as_str(), v.clone()))
        .collect();
    let args = ctx
        .convert(&m)?
        .args()
        .iter()
        .map(|x| {
            crate::bind::call_method(
                ctx,
                public_evalf_op(&Value::Expr(x.clone())),
                Value::Expr(x.clone()),
                vec![n.clone()],
                kw.clone(),
            )
        })
        .collect::<Result<Vec<_>>>()?;
    ctx.host.rebuild(ctx.core, &m, args)
}

/// `MinMaxBase.n(*args, **kwargs)`: `self.evalf(*args, **kwargs)`.
fn minmax_n(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let mut pos_args = vec![a.value(0)];
    pos_args.extend(a.varargs.iter().cloned());
    let kw: Vec<(&str, Value)> = a
        .varkw
        .iter()
        .map(|(k, v)| (k.as_str(), v.clone()))
        .collect();
    crate::bind::run_op(ctx, &MINMAX_EVALF, pos_args, kw)
}

/// `N(x, n=15, **options)`: `sympify(x, rational=True).evalf(n, **options)`
/// (so a decimal in a string is exact: `N('2**.5', 30)` is `sqrt(2)`).
fn n_of(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let opts = SympifyOptions {
        rational: true,
        ..SympifyOptions::default()
    };
    let x = match a.value(0) {
        Value::Expr(e) => Value::Expr(e),
        x => ctx.host.sympify_with(ctx.core, &x, &opts)?,
    };
    let n = a.value(1);
    if !matches!(x, Value::Expr(_)) || ctx.host.overrides(&x, "evalf") {
        let kw = a.varkw.clone();
        return ctx.host.call_method(&x, "evalf", vec![n], kw);
    }
    let op = public_evalf_op(&x);
    op.run(ctx, &bind(op, vec![x, n], a.varkw.clone())?)
}
