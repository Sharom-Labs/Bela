//! Integral descriptors formerly colocated with Sum/Product. Exact kernels and
//! descriptor contents preserved; shared limits construction has its own owner.
use crate::context::options::option;
use crate::op::{Lit, Ty, kwonly, pos, varargs, varkw};
use crate::{Args, Ctx, Items, NativeError, Op, Result, Value};
use bela_core::{Compound, Error, Expr, Node};
use bela_integrals::prelude::*;
use bela_integrals::{Conds, IntegralHints};
use bela_native_concrete_support::{integral_new, limits, limits_new};
#[allow(unused_imports)]
use bela_native_polys::ValueExt as _;
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_polytools::prelude::*;

pub static INTEGRATE: Op = Op::function(
    "integrate",
    "sympy.integrals.integrals.integrate",
    &[
        varargs("args", Ty::Any),
        kwonly("meijerg", Ty::Any, Lit::None),
        kwonly("conds", Ty::Any, Lit::Str("piecewise")),
        kwonly("risch", Ty::Any, Lit::None),
        kwonly("heurisch", Ty::Any, Lit::None),
        kwonly("manual", Ty::Any, Lit::None),
        varkw("kwargs"),
    ],
    Ty::Any,
    integrate,
);
pub static INTEGRATE_MANY: Op = Op::function(
    "integrate_many",
    "sympy_bela.integrate_many",
    &[
        pos("items", Ty::Any),
        varargs("args", Ty::Any),
        varkw("kwargs"),
    ],
    Ty::Any,
    integrate_many,
)
.source_documentation(bela_native_base::independent_call_documentation!(
    "integrate",
    ">>> from sympy_bela import integrate_many\n\
     >>> from sympy_bela.sympy import cos, symbols\n\
     >>> x, y = symbols(\"x y\")\n\
     >>> integrate_many([x, cos(x)], x)\n\
     [x**2/2, sin(x)]\n\
     >>> integrate_many([(x, x), (y, (y, 0, 1))])\n\
     [x**2/2, 1/2]\n"
));
crate::register_ops! { INTEGRATE_MANY }
pub static EXPR_INTEGRATE: Op = Op::method(
    "Expr.integrate",
    "sympy.core.expr.Expr.integrate",
    "Expr",
    &[
        pos("self", Ty::Basic),
        varargs("args", Ty::Any),
        varkw("kwargs"),
    ],
    Ty::Any,
    expr_integrate,
);
pub static EQ_INTEGRATE: Op = Op::alias(
    &EXPR_INTEGRATE,
    "Equality.integrate",
    "sympy.core.relational.Equality.integrate",
    "Equality",
);
pub static INTEGRAL_DOIT: Op = Op::method(
    "Integral.doit",
    "sympy.integrals.integrals.Integral.doit",
    "Integral",
    &[pos("self", Ty::Basic), varkw("hints")],
    Ty::Any,
    integral_doit,
);
fn is_kind(v: &Value, kind: Compound) -> bool {
    matches!(v, Value::Expr(e) if matches!(e.node(), Node::Compound(k, _) if *k == kind))
}

/// The flag for `bela={"effort": "max"}`. No hint of SymPy's has such a name.
const EFFORT: &str = "bela effort";

/// The options of `integrate` in `bela=`: whether it asks for the highest effort.
fn highest_effort(ctx: &Ctx<'_>, options: &Value) -> Result<bool> {
    let Some(Items::Mapping(items)) = ctx.host.items(options)? else {
        return Err(Error::Type("bela must be a mapping of options".into()).into());
    };
    let invalid = |message: &str| NativeError::Core(Error::InvalidArgument(message.into()));
    let mut highest = false;
    for (name, value) in items {
        if ctx.string_value(&name).as_deref() != Some("effort") {
            return Err(invalid("unknown bela integrate option"));
        }
        if ctx.string_value(&value).as_deref() != Some("max") {
            return Err(invalid("bela option 'effort' must be \"max\""));
        }
        highest = true;
    }
    Ok(highest)
}

/// `Integral.doit(**hints)`'s options.
fn integral_hints(ctx: &Ctx<'_>, hints: &[(String, Value)]) -> Result<IntegralHints> {
    let flag = |name: &str| -> Result<Option<bool>> {
        match option(hints, name) {
            None | Some(Value::None) => Ok(None),
            Some(v) => ctx.truthy(v).map(Some),
        }
    };
    let truth = |name: &str| -> Result<bool> {
        match option(hints, name) {
            None => Ok(true),
            Some(v) => ctx.truthy(v),
        }
    };
    let (meijerg, risch, manual, heurisch) = (
        flag("meijerg")?,
        flag("risch")?,
        flag("manual")?,
        flag("heurisch")?,
    );
    let given = [manual, meijerg, risch, heurisch];
    if given.iter().filter(|f| **f == Some(true)).count() > 1 {
        return Err(NativeError::Core(Error::InvalidArgument(
            "At most one of manual, meijerg, risch, heurisch can be True".into(),
        )));
    }
    let conds = match option(hints, "conds") {
        None => Conds::from_name("piecewise").expect("a mode"),
        Some(v) => {
            let name = match v {
                Value::Str(s) => Some(s.to_string()),
                v => ctx.host.str_arg(v),
            };
            match name.as_deref().and_then(Conds::from_name) {
                Some(c) => c,
                None => {
                    return Err(NativeError::Core(Error::InvalidArgument(format!(
                        "conds must be one of \"separate\", \"piecewise\", \"none\", got: {}",
                        ctx.host.to_str(v)?
                    ))));
                }
            }
        }
    };
    Ok(IntegralHints {
        deep: truth("deep")?,
        meijerg,
        risch,
        manual,
        heurisch,
        conds,
        final_: truth("final")?,
        integrals: truth("integrals")?,
    })
}

/// The integral `e` done with `hints` (a `(result, conditions)` tuple for
/// `conds='separate'`).
fn doit_integral(ctx: &Ctx<'_>, e: &Expr, flags: &[(String, Value)]) -> Result<Value> {
    let hints = integral_hints(ctx, flags)?;
    if !hints.integrals {
        return Ok(Value::Expr(e.clone()));
    }
    bela_integrals::clear_stale_errors();
    let c = ctx.core;
    if hints.conds == Conds::Piecewise
        && [hints.manual, hints.meijerg, hints.risch, hints.heurisch]
            .iter()
            .all(Option::is_none)
        && let Some(primitive) = ctx.detached(|| bela_integrals::principal_integral(c, e))?
    {
        return Ok(Value::Expr(primitive));
    }
    let facts = ctx.host.global_assumptions().unwrap_or_default();
    let r = ctx.detached(|| {
        bela_integrals::integral::with_assumptions(&facts, c, || {
            let highest = option(flags, EFFORT).is_some();
            let value = if highest {
                bela_integrals::integral::with_highest_effort(c, e, &hints)?
            } else {
                c.integral_doit(e, &hints)?
            };
            bela_integrals::stated(c, value, &hints, highest)
        })
    })?;
    if hints.conds == Conds::Separate
        && let Node::Compound(Compound::Tuple, args) = r.node()
        && args.len() == 2
    {
        return Ok(Value::Tuple(vec![
            Value::Expr(args[0].clone()),
            Value::Expr(args[1].clone()),
        ]));
    }
    Ok(Value::Expr(r))
}

fn integral_doit(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = a.basic(ctx, 0)?;
    let mut flags = a.varkw.clone();
    if let Some(options) = option(&a.varkw, "bela")
        && highest_effort(ctx, options)?
    {
        flags.push((EFFORT.to_owned(), Value::Bool(true)));
    }
    doit_integral(ctx, &e, &flags)
}

/// SymPy's `integrate(*args, meijerg, conds, risch, heurisch, manual,
/// **kwargs)` on positional `args`.
fn integrate_values(
    ctx: &Ctx<'_>,
    args: &[Value],
    flags: Vec<(String, Value)>,
    kwargs: Vec<(String, Value)>,
) -> Result<Value> {
    let Some((f, symbols)) = args.split_first() else {
        return Err(NativeError::Core(Error::Type(
            "Integral.__new__() missing 1 required positional argument: 'function'".into(),
        )));
    };
    if let Some(p) = bela_native_polys::models::transport::poly(&(f)) {
        return integrate_poly(ctx, p, symbols, flags, kwargs);
    }
    let integral = integral_new(ctx, Compound::Integral, f.clone(), symbols, kwargs)?;
    match &integral {
        Value::Expr(e) if is_kind(&integral, Compound::Integral) => doit_integral(ctx, e, &flags),
        Value::Expr(e) => {
            let new_args = e
                .args()
                .iter()
                .map(|a| match a.node() {
                    Node::Compound(Compound::Integral, _) => {
                        ctx.convert(&doit_integral(ctx, a, &flags)?)
                    }
                    _ => Ok(a.clone()),
                })
                .collect::<Result<Vec<_>>>()?;
            Ok(Value::Expr(ctx.core.rebuild(e.node(), new_args)?))
        }
        _ => Ok(integral),
    }
}

/// The deprecated `integrate(Poly, ...)`: a Poly in the generators that
/// aren't integrated over a definite range.
fn integrate_poly(
    ctx: &Ctx<'_>,
    p: &crate::value::PolyValue,
    symbols: &[Value],
    flags: Vec<(String, Value)>,
    kwargs: Vec<(String, Value)>,
) -> Result<Value> {
    limits::warn_poly(ctx, 2)?;
    let expr = Value::Expr(ctx.core.poly_as_expr(&p.poly));
    let integral = limits_new(ctx, Compound::Integral, expr, symbols)?;
    let _ = kwargs;
    let mut gens = p.poly.gens.clone();
    let res = match &integral {
        Value::Expr(e) if is_kind(&integral, Compound::Integral) => {
            for xab in e.args().iter().skip(1) {
                let l = xab.args();
                if l.len() > 1
                    && let Some(i) = gens.iter().position(|g| *g == l[0])
                {
                    gens.remove(i);
                }
            }
            doit_integral(ctx, e, &flags)?
        }
        _ => integral,
    };
    let res = ctx.convert(&res)?;
    let gens: Vec<Value> = gens.into_iter().map(Value::Expr).collect();
    let mut opt = crate::ops::polys::options::Options::build(ctx, &gens, &[])?;
    let res = Value::Expr(res);
    match crate::ops::polys::polify::poly_from_expr(ctx, &res, &mut opt)? {
        Ok((p, _)) => Ok(Value::poly(p, false)),
        Err(_) => {
            let mut args = vec![res];
            args.extend(gens);
            ctx.host
                .call_function("sympy_bela.polys", "Poly", args, vec![])
        }
    }
}

fn integrate(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let mut flags = vec![("deep".to_owned(), Value::Bool(false))];
    for (i, name) in [
        (1, "meijerg"),
        (2, "conds"),
        (3, "risch"),
        (4, "heurisch"),
        (5, "manual"),
    ] {
        flags.push((name.to_owned(), a.value(i)));
    }
    let mut kwargs = Vec::new();
    for (name, value) in &a.varkw {
        if name == "bela" {
            if highest_effort(ctx, value)? {
                flags.push((EFFORT.to_owned(), Value::Bool(true)));
            }
        } else {
            kwargs.push((name.clone(), value.clone()));
        }
    }
    integrate_values(ctx, &a.varargs, flags, kwargs)
}

// Only prepare plain engine expressions and limits speculatively. All other
// input, including objects with an Integral construction hook, uses the scalar
// descriptor at its position in the loop.
fn batch_request(ctx: &Ctx<'_>, args: &[Value]) -> Option<bela_integrals::batch::IntegralRequest> {
    let plain = |v: &Value| match v {
        Value::Expr(e)
            if ctx.core.owns(e)
                && matches!(
                    e.node(),
                    Node::Number(_)
                        | Node::Symbol(_)
                        | Node::Add(_)
                        | Node::Mul(_)
                        | Node::Pow(_)
                        | Node::Func(..)
                        | Node::Special(_)
                )
                && !e.needs_host() =>
        {
            Some(e.clone())
        }
        Value::Int(i) => Some(ctx.core.integer(i.clone())),
        _ => None,
    };
    let (f, limits) = args.split_first()?;
    let integrand = plain(f)?;
    if ctx.host.has_class_member(f, "_eval_Integral").ok()? {
        return None;
    }
    let limit = |values: &[Value]| {
        let ([Value::Expr(x)] | [Value::Expr(x), _, _]) = values else {
            return None;
        };
        if !matches!(x.node(), Node::Symbol(_)) {
            return None;
        }
        values.iter().map(plain).collect::<Option<Vec<_>>>()
    };
    let limits = limits
        .iter()
        .map(|v| match v {
            Value::List(xs) | Value::Tuple(xs) => limit(xs),
            _ => limit(std::slice::from_ref(v)),
        })
        .collect::<Option<_>>()?;
    Some(bela_integrals::batch::IntegralRequest { integrand, limits })
}

fn batch_hints(ctx: &Ctx<'_>, kwargs: &[(String, Value)]) -> Option<IntegralHints> {
    let mut flags = vec![("deep".into(), Value::Bool(false))];
    for (name, value) in kwargs {
        match (name.as_str(), value) {
            ("conds", Value::Str(_))
            | ("manual" | "heurisch" | "risch" | "meijerg", Value::None | Value::Bool(_)) => {
                flags.push((name.clone(), value.clone()));
            }
            ("bela", Value::Dict(kv)) if kv.is_empty() => (),
            _ => return None,
        }
    }
    integral_hints(ctx, &flags).ok()
}

fn integral_value(e: Expr, conds: Conds) -> Value {
    if conds == Conds::Separate
        && let Node::Compound(Compound::Tuple, args) = e.node()
        && args.len() == 2
    {
        Value::Tuple(args.iter().cloned().map(Value::Expr).collect())
    } else {
        Value::Expr(e)
    }
}

fn integrate_many(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    bela_native_base::independent_calls::run(
        ctx,
        a,
        &INTEGRATE_MANY,
        &INTEGRATE,
        || batch_hints(ctx, &a.varkw),
        |args| {
            let request = batch_request(ctx, args)?;
            (!request.needs_caller()).then_some(request)
        },
        |hints, requests| {
            if !bela_integrals::batch::worth_parallelizing(requests)
                || !ctx
                    .host
                    .global_assumptions()
                    .is_ok_and(|facts| facts.is_empty())
            {
                return Ok(None);
            }
            bela_native_base::par::prepare_workers();
            let c = ctx.core;
            let values =
                ctx.detached(|| bela_integrals::batch::try_integrate_many(c, requests, hints))?;
            Ok(Some(
                values
                    .into_iter()
                    .map(|value| {
                        value.map(|candidate| candidate.map(|e| integral_value(e, hints.conds)))
                    })
                    .collect(),
            ))
        },
    )
}

/// `Expr.integrate(self, *args, **kwargs)`: `integrate(self, *args,
/// **kwargs)`.
fn expr_integrate(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let mut positional = vec![a.value(0)];
    positional.extend(a.varargs.iter().cloned());
    let bound = crate::bind::bind(&INTEGRATE, positional, a.varkw.clone())?;
    INTEGRATE.run(ctx, &bound)
}
