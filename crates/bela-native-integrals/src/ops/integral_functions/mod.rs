//! Scalar integration entry policies, using the existing native algorithms.
use crate::bind::Args;
use crate::error::Result;
use crate::op::{Lit, Op, Ty, opt, pos, varargs, varkw};
use crate::{Ctx, Items, Value};
use bela_core::Error;
use bela_core::Expr;
#[allow(unused_imports)]
use bela_integrals::prelude::*;
#[allow(unused_imports)]
use bela_native_polys::ValueExt as _;
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_polytools::poly::Poly;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

fn expr(ctx: &Ctx<'_>, a: &Args, i: usize) -> Result<Expr> {
    ctx.sympify_expr(&a.value(i))
}
fn integral(ctx: &Ctx<'_>, a: &Args) -> Result<Expr> {
    let value = a.value(0);
    let e = ctx.sympify_expr(&value)?;
    if !matches!(
        e.node(),
        bela_core::Node::Compound(
            bela_core::Compound::Integral | bela_core::Compound::NonElementaryIntegral,
            _
        )
    ) {
        return Err(Error::Attribute(format!(
            "'{}' object has no attribute '{}'",
            ctx.host.type_name(&value),
            a.op.name.rsplit('.').next().unwrap()
        ))
        .into());
    }
    Ok(e)
}
fn optional(e: Option<Expr>) -> Value {
    e.map_or(Value::None, Value::Expr)
}
fn sequence(ctx: &Ctx<'_>, v: &Value) -> Result<Vec<Value>> {
    match ctx.items(v)? {
        Some(Items::Sequence(xs) | Items::Set(xs)) => Ok(xs),
        Some(Items::Mapping(xs)) => Ok(xs.into_iter().map(|(k, _)| k).collect()),
        None => {
            if let Value::Str(s) = v {
                return Ok(s
                    .chars()
                    .map(|c| Value::Str(c.to_string().into()))
                    .collect());
            }
            ctx.host.iter_items(v, false)?.ok_or_else(|| {
                Error::Type(format!(
                    "'{}' object is not iterable",
                    ctx.host.type_name(v)
                ))
                .into()
            })
        }
    }
}
fn poly(ctx: &Ctx<'_>, v: &Value, x: Option<&Expr>) -> Result<Poly> {
    if let Some((p, _)) = ctx.poly_of(v)? {
        return Ok(p);
    }
    if let Some(x) = x {
        let e = ctx.sympify_expr(v)?;
        return Ok(ctx.core.poly_new(&e, std::slice::from_ref(x), None)?);
    }
    Err(Error::Type("expected a Poly".into()).into())
}
fn basic_f(ctx: &Ctx<'_>, a: &Args, attr: &str) -> Result<Expr> {
    let value = a.value(0);
    if !(match &(value) {
        Value::Expr(_) => true,
        Value::Payload(__n16_payload_0)
            if bela_native_polys::models::transport::POLY
                .borrow(&__n16_payload_0)
                .is_some_and(|__n16_data| matches!(__n16_data, _)) =>
        {
            let _ = bela_native_polys::models::transport::POLY
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            true
        }
        _ => false,
    }) {
        return Err(Error::Attribute(format!(
            "'{}' object has no attribute '{attr}'",
            ctx.host.type_name(&value)
        ))
        .into());
    }
    ctx.sympify_expr(&value)
}
fn manual_diff(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (f, x) = (basic_f(ctx, a, "args")?, expr(ctx, a, 1)?);
    ctx.detached(|| manual_diff_data(ctx.core, &f, &x))
}
fn manual_diff_data(core: &bela_core::Context, f: &Expr, x: &Expr) -> Result<Value> {
    Ok(Value::Expr(core.manual_diff(f, x)?))
}
fn find_substitutions(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (f, x, u) = (expr(ctx, a, 0)?, expr(ctx, a, 1)?, expr(ctx, a, 2)?);
    Ok(Value::List(
        ctx.detached(|| ctx.core.find_substitutions(&f, &x, &u))?
            .into_iter()
            .map(|(u, c, f)| Value::Tuple(vec![Value::Expr(u), Value::Expr(c), Value::Expr(f)]))
            .collect(),
    ))
}
fn manual_subs(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = expr(ctx, a, 0)?;
    let pairs = match a.varargs.as_slice() {
        [old, new] => vec![(old.clone(), new.clone())],
        [values] => match ctx.items(values)? {
            Some(Items::Mapping(ps)) => ps,
            Some(Items::Sequence(xs)) | Some(Items::Set(xs)) => xs
                .iter()
                .map(|v| {
                    let p = sequence(ctx, v).map_err(|e| match e {
                        crate::error::NativeError::Core(Error::Type(_)) => Error::Type(format!(
                            "cannot unpack non-iterable {} object",
                            ctx.host.type_name(v)
                        ))
                        .into(),
                        e => e,
                    })?;
                    if p.len() != 2 {
                        return Err(Error::Unpack {
                            expected: 2,
                            got: p.len(),
                        }
                        .into());
                    }
                    Ok((p[0].clone(), p[1].clone()))
                })
                .collect::<Result<Vec<_>>>()?,
            _ => {
                return Err(Error::InvalidArgument(
                    "Expected an iterable of (old, new) pairs".into(),
                )
                .into());
            }
        },
        _ => {
            return Err(
                Error::InvalidArgument("subs accepts either 1 or 2 arguments".into()).into(),
            );
        }
    };
    let pairs = pairs
        .iter()
        .map(|(a, b)| Ok((ctx.sympify_expr(a)?, ctx.sympify_expr(b)?)))
        .collect::<Result<Vec<_>>>()?;
    Ok(Value::Expr(
        ctx.detached(|| ctx.core.manual_subs(&e, &pairs))?,
    ))
}
fn components(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (f, x) = (basic_f(ctx, a, "has_free")?, expr(ctx, a, 1)?);
    ctx.detached(|| components_data(ctx.core, &f, &x))
}
fn components_data(core: &bela_core::Context, f: &Expr, x: &Expr) -> Result<Value> {
    Ok(Value::Set(
        core.heurisch_components(f, x)?
            .into_iter()
            .map(Value::Expr)
            .collect(),
    ))
}
fn heuristic(ctx: &Ctx<'_>, a: &Args, wrapper: bool) -> Result<Value> {
    let (f, x) = (expr(ctx, a, 0)?, expr(ctx, a, 1)?);
    if !a.value(4).is_none() {
        return Err(Error::NotImplemented("heurisch with mappings".into()).into());
    }
    let hints = if a.value(3).is_none() {
        None
    } else {
        Some(
            sequence(ctx, &a.value(3))?
                .iter()
                .map(|v| ctx.sympify_expr(v))
                .collect::<Result<Vec<_>>>()?,
        )
    };
    let integer = |i| -> Result<i64> {
        ctx.host
            .int(&a.value(i))?
            .to_i64()
            .ok_or_else(|| Error::Overflow("integer is too large".into()).into())
    };
    let opts = bela_integrals::heurisch::HeurischOpts {
        rewrite: a.truthy(ctx, 2)?,
        hints,
        retries: integer(5)?,
        degree_offset: integer(6)?,
        try_heurisch: matches!(a.value(8), Value::Bool(true)),
    };
    bela_integrals::clear_stale_errors();
    Ok(optional(ctx.detached(|| {
        if wrapper {
            ctx.core.heurisch_wrapper(&f, &x, &opts)
        } else {
            ctx.core.heurisch(&f, &x, &opts)
        }
    })?))
}
fn heurisch(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    heuristic(ctx, a, false)
}
fn heurisch_wrapper(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    heuristic(ctx, a, true)
}
fn change_mul(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (f, x) = (expr(ctx, a, 0)?, expr(ctx, a, 1)?);
    let (d, r) = ctx.detached(|| ctx.core.change_mul(&f, &x))?;
    Ok(Value::Tuple(vec![optional(d), optional(r)]))
}
fn deltaintegrate(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (f, x) = (expr(ctx, a, 0)?, expr(ctx, a, 1)?);
    Ok(optional(ctx.detached(|| ctx.core.deltaintegrate(&f, &x))?))
}
fn singularityintegrate(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (f, x) = (expr(ctx, a, 0)?, expr(ctx, a, 1)?);
    Ok(optional(
        ctx.detached(|| ctx.core.singularityintegrate(&f, &x))?,
    ))
}
fn trigintegrate(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (f, x) = (expr(ctx, a, 0)?, expr(ctx, a, 1)?);
    let method = ctx.host.to_str(&a.value(2))?;
    let conds = bela_integrals::Conds::from_name(&method).ok_or_else(|| {
        Error::InvalidArgument(format!(
            "conds must be one of \"separate\", \"piecewise\", \"none\", got: {method}"
        ))
    })?;
    Ok(optional(
        ctx.detached(|| ctx.core.trigintegrate(&f, &x, conds))?,
    ))
}
fn ratint(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let f = a.value(0);
    let x = expr(ctx, a, 1)?;
    let mut flags = bela_integrals::RatintFlags::default();
    for (name, value) in &a.varkw {
        match name.as_str() {
            "symbol" => {
                flags.symbol = Some(match value {
                    Value::Expr(e) if matches!(e.node(), bela_core::Node::Symbol(_)) => {
                        Ok(e.clone())
                    }
                    _ => Err(ctx.host.to_str(value)?),
                });
            }
            "real" => {
                flags.real = if value.is_none() {
                    None
                } else {
                    Some(ctx.truthy(value)?)
                }
            }
            _ => {}
        }
    }
    let result = if let Value::Tuple(p) = &f {
        if p.len() != 2 {
            return Err(Error::InvalidArgument("expected (p, q)".into()).into());
        }
        let q = ctx.sympify_expr(&p[1])?;
        let p = ctx.sympify_expr(&p[0])?;
        ctx.detached(|| ctx.core.ratint_pq(&p, &q, None, &x, &flags))?
    } else {
        let f = ctx.sympify_expr(&f)?;
        ctx.detached(|| {
            use bela_core::assume::{Fact, ask};
            if f.maybe_nc() && ask(&f, Fact::Commutative) == Some(false) {
                // Match the polynomial conversion used by the public
                // rational helper, without retrying with a constant split.
                // General integration still uses its own constant rules.
                let (p, q) = ctx.core.as_numer_denom(&f);
                ctx.core.ratint_pq(&p, &q, Some(&f), &x, &flags)
            } else {
                ctx.core.ratint(&f, &x, &flags)
            }
        })?
    };
    Ok(Value::Expr(result))
}
fn ratint_ratpart(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let x = expr(ctx, a, 2)?;
    let (f, g) = (
        poly(ctx, &a.value(0), Some(&x))?,
        poly(ctx, &a.value(1), Some(&x))?,
    );
    let (a, b) = ctx.detached(|| ctx.core.ratint_ratpart(&f, &g, &x))?;
    Ok(Value::Tuple(vec![Value::Expr(a), Value::Expr(b)]))
}
fn ratint_logpart(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let x = expr(ctx, a, 2)?;
    let (f, g) = (
        poly(ctx, &a.value(0), Some(&x))?,
        poly(ctx, &a.value(1), Some(&x))?,
    );
    let t = if a.value(3).is_none() {
        None
    } else {
        Some(expr(ctx, a, 3)?)
    };
    Ok(Value::List(
        ctx.detached(|| ctx.core.ratint_logpart(&f, &g, &x, t.as_ref()))?
            .into_iter()
            .map(|(h, q)| Value::Tuple(vec![Value::poly(h, false), Value::poly(q, false)]))
            .collect(),
    ))
}
fn log_to_atan(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (f, g) = (poly(ctx, &a.value(0), None)?, poly(ctx, &a.value(1), None)?);
    Ok(Value::Expr(ctx.detached(|| ctx.core.log_to_atan(&f, &g))?))
}
fn log_to_real(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (h, q) = (poly(ctx, &a.value(0), None)?, poly(ctx, &a.value(1), None)?);
    let (x, t) = (expr(ctx, a, 2)?, expr(ctx, a, 3)?);
    Ok(optional(
        ctx.detached(|| ctx.core.log_to_real(&h, &q, &x, &t))?,
    ))
}
fn integral_as_sum(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = integral(ctx, a)?;
    let n = if a.value(1).is_none() {
        None
    } else {
        Some(expr(ctx, a, 1)?)
    };
    let method = ctx.host.to_str(&a.value(2))?;
    let evaluate = a.truthy(ctx, 3)?;
    Ok(Value::Expr(ctx.detached(|| {
        ctx.core.integral_as_sum(&e, n.as_ref(), &method, evaluate)
    })?))
}
fn integral_principal_value(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = integral(ctx, a)?;
    Ok(Value::Expr(
        ctx.detached(|| ctx.core.integral_principal_value(&e))?,
    ))
}
fn integral_transform(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = integral(ctx, a)?;
    let x = expr(ctx, a, 1)?;
    let u = a.value(2);
    let (u, var) = match ctx.items(&u)? {
        Some(Items::Sequence(xs)) if xs.len() == 2 => {
            (ctx.sympify_expr(&xs[0])?, Some(ctx.sympify_expr(&xs[1])?))
        }
        _ => (ctx.sympify_expr(&u)?, None),
    };
    Ok(Value::Expr(ctx.detached(|| {
        ctx.core.integral_transform(&e, &x, &u, var.as_ref())
    })?))
}
fn line_integrate(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let field = expr(ctx, a, 0)?;
    let curve = expr(ctx, a, 1)
        .map_err(|_| Error::InvalidArgument("Expecting Curve entity as second argument.".into()))?;
    let vars = a.value(2);
    let items = if matches!(vars, Value::Str(_)) {
        None
    } else {
        ctx.items(&vars)?
    };
    let Some(Items::Sequence(vars)) = items else {
        return Err(
            Error::InvalidArgument("Expecting ordered iterable for variables.".into()).into(),
        );
    };
    let vars = vars
        .iter()
        .map(|v| ctx.sympify_expr(v))
        .collect::<Result<Vec<_>>>()?;
    Ok(Value::Expr(ctx.detached(|| {
        ctx.core.line_integrate(&field, &curve, &vars)
    })?))
}
fn meijerint_indefinite(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (f, x) = (expr(ctx, a, 0)?, expr(ctx, a, 1)?);
    bela_integrals::clear_stale_errors();
    Ok(optional(
        ctx.detached(|| ctx.core.meijerint_indefinite(&f, &x))?,
    ))
}
fn meijerint_inversion(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (f, x, t) = (expr(ctx, a, 0)?, expr(ctx, a, 1)?, expr(ctx, a, 2)?);
    bela_integrals::clear_stale_errors();
    Ok(optional(
        ctx.detached(|| ctx.core.meijerint_inversion(&f, &x, &t))?,
    ))
}
fn meijerint_definite(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (f, x, l, r) = (
        expr(ctx, a, 0)?,
        expr(ctx, a, 1)?,
        expr(ctx, a, 2)?,
        expr(ctx, a, 3)?,
    );
    let literal = l == r || f.is_zero();
    bela_integrals::clear_stale_errors();
    Ok(ctx
        .detached(|| ctx.core.meijerint_definite(&f, &x, &l, &r))?
        .map_or(Value::None, |(v, c)| {
            Value::Tuple(vec![
                Value::Expr(v),
                if literal {
                    Value::Bool(true)
                } else {
                    Value::Expr(c)
                },
            ])
        }))
}
fn expand_dirac_delta_data(core: &bela_core::Context, e: &Expr) -> Result<Value> {
    let (c, terms) = core.expand_dirac_delta(e)?;
    Ok(Value::Tuple(vec![
        Value::Expr(c),
        Value::Dict(
            terms
                .into_iter()
                .map(|(d, c)| (Value::Expr(d), Value::Expr(c)))
                .collect(),
        ),
    ]))
}
fn expand_dirac_delta(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    if a.varargs.len() == 1 && a.varkw.is_empty() {
        let e = ctx.sympify_expr(&a.varargs[0])?;
        return ctx.detached(|| expand_dirac_delta_data(ctx.core, &e));
    }
    static BODY: Op = Op::function(
        "expand_dirac_delta",
        "expand_dirac_delta",
        &[pos("expr", Ty::Any)],
        Ty::Any,
        |ctx, a| {
            let e = expr(ctx, a, 0)?;
            ctx.detached(|| expand_dirac_delta_data(ctx.core, &e))
        },
    );
    let bound = crate::bind_with(
        &BODY,
        a.varargs.len(),
        |i| Ok(a.varargs[i].clone()),
        a.varkw.clone(),
    )?;
    BODY.run(ctx, &bound)
}

pub static EXPAND_DIRAC_DELTA: Op = Op::function(
    "expand_dirac_delta",
    "sympy.integrals.laplace.expand_dirac_delta",
    &[varargs("args", Ty::Any), varkw("kwargs")],
    Ty::Any,
    expand_dirac_delta,
);

pub static INTEGRAL_TRANSFORM: Op = Op::method(
    "Integral.transform",
    "sympy.integrals.integrals.Integral.transform",
    "Integral",
    &[pos("self", Ty::Any), pos("x", Ty::Any), pos("u", Ty::Any)],
    Ty::Any,
    integral_transform,
);

pub static INTEGRAL_PRINCIPAL_VALUE: Op = Op::method(
    "Integral.principal_value",
    "sympy.integrals.integrals.Integral.principal_value",
    "Integral",
    &[pos("self", Ty::Any), varkw("kwargs")],
    Ty::Any,
    integral_principal_value,
);

pub static INTEGRAL_AS_SUM: Op = Op::method(
    "Integral.as_sum",
    "sympy.integrals.integrals.Integral.as_sum",
    "Integral",
    &[
        pos("self", Ty::Any),
        opt("n", Ty::Any, Lit::None),
        opt("method", Ty::Any, Lit::Str("midpoint")),
        opt("evaluate", Ty::Any, Lit::Bool(true)),
    ],
    Ty::Any,
    integral_as_sum,
);

pub static LINE_INTEGRATE: Op = Op::function(
    "line_integrate",
    "sympy.integrals.integrals.line_integrate",
    &[
        pos("field", Ty::Any),
        pos("curve", Ty::Any),
        pos("vars", Ty::Any),
    ],
    Ty::Any,
    line_integrate,
);

pub static FIND_SUBSTITUTIONS: Op = Op::function(
    "find_substitutions",
    "sympy.integrals.manualintegrate.find_substitutions",
    &[
        pos("integrand", Ty::Any),
        pos("symbol", Ty::Any),
        pos("u_var", Ty::Any),
    ],
    Ty::Any,
    find_substitutions,
);

pub static MANUAL_SUBS: Op = Op::function(
    "manual_subs",
    "sympy.integrals.manualintegrate.manual_subs",
    &[pos("expr", Ty::Any), varargs("args", Ty::Any)],
    Ty::Any,
    manual_subs,
);

pub static MANUAL_DIFF: Op = Op::function(
    "manual_diff",
    "sympy.integrals.manualintegrate.manual_diff",
    &[pos("f", Ty::Any), pos("symbol", Ty::Any)],
    Ty::Any,
    manual_diff,
)
.fast(crate::Fast::ExprPair(manual_diff_data));

pub static COMPONENTS: Op = Op::function(
    "components",
    "sympy.integrals.heurisch.components",
    &[pos("f", Ty::Any), pos("x", Ty::Any)],
    Ty::Any,
    components,
)
.fast(crate::Fast::ExprPair(components_data));

pub static HEURISCH: Op = Op::function(
    "heurisch",
    "sympy.integrals.heurisch.heurisch",
    &[
        pos("f", Ty::Any),
        pos("x", Ty::Any),
        opt("rewrite", Ty::Any, Lit::Bool(false)),
        opt("hints", Ty::Any, Lit::None),
        opt("mappings", Ty::Any, Lit::None),
        opt("retries", Ty::Any, Lit::Int(3)),
        opt("degree_offset", Ty::Any, Lit::Int(0)),
        opt("unnecessary_permutations", Ty::Any, Lit::None),
        opt("_try_heurisch", Ty::Any, Lit::None),
    ],
    Ty::Any,
    heurisch,
);

pub static HEURISCH_WRAPPER: Op = Op::function(
    "heurisch_wrapper",
    "sympy.integrals.heurisch.heurisch_wrapper",
    &[
        pos("f", Ty::Any),
        pos("x", Ty::Any),
        opt("rewrite", Ty::Any, Lit::Bool(false)),
        opt("hints", Ty::Any, Lit::None),
        opt("mappings", Ty::Any, Lit::None),
        opt("retries", Ty::Any, Lit::Int(3)),
        opt("degree_offset", Ty::Any, Lit::Int(0)),
        opt("unnecessary_permutations", Ty::Any, Lit::None),
        opt("_try_heurisch", Ty::Any, Lit::None),
    ],
    Ty::Any,
    heurisch_wrapper,
);

pub static CHANGE_MUL: Op = Op::function(
    "change_mul",
    "sympy.integrals.deltafunctions.change_mul",
    &[pos("node", Ty::Any), pos("x", Ty::Any)],
    Ty::Any,
    change_mul,
);

pub static DELTAINTEGRATE: Op = Op::function(
    "deltaintegrate",
    "sympy.integrals.deltafunctions.deltaintegrate",
    &[pos("f", Ty::Any), pos("x", Ty::Any)],
    Ty::Any,
    deltaintegrate,
);

pub static SINGULARITYINTEGRATE: Op = Op::function(
    "singularityintegrate",
    "sympy.integrals.singularityfunctions.singularityintegrate",
    &[pos("f", Ty::Any), pos("x", Ty::Any)],
    Ty::Any,
    singularityintegrate,
);

pub static TRIGINTEGRATE: Op = Op::function(
    "trigintegrate",
    "sympy.integrals.trigonometry.trigintegrate",
    &[
        pos("f", Ty::Any),
        pos("x", Ty::Any),
        opt("conds", Ty::Any, Lit::Str("piecewise")),
    ],
    Ty::Any,
    trigintegrate,
);

pub static RATINT: Op = Op::function(
    "ratint",
    "sympy.integrals.rationaltools.ratint",
    &[pos("f", Ty::Any), pos("x", Ty::Any), varkw("flags")],
    Ty::Any,
    ratint,
);

pub static RATINT_RATPART: Op = Op::function(
    "ratint_ratpart",
    "sympy.integrals.rationaltools.ratint_ratpart",
    &[pos("f", Ty::Any), pos("g", Ty::Any), pos("x", Ty::Any)],
    Ty::Any,
    ratint_ratpart,
);

pub static RATINT_LOGPART: Op = Op::function(
    "ratint_logpart",
    "sympy.integrals.rationaltools.ratint_logpart",
    &[
        pos("f", Ty::Any),
        pos("g", Ty::Any),
        pos("x", Ty::Any),
        opt("t", Ty::Any, Lit::None),
    ],
    Ty::Any,
    ratint_logpart,
);

pub static LOG_TO_ATAN: Op = Op::function(
    "log_to_atan",
    "sympy.integrals.rationaltools.log_to_atan",
    &[pos("f", Ty::Any), pos("g", Ty::Any)],
    Ty::Any,
    log_to_atan,
);

pub static LOG_TO_REAL: Op = Op::function(
    "log_to_real",
    "sympy.integrals.rationaltools.log_to_real",
    &[
        pos("h", Ty::Any),
        pos("q", Ty::Any),
        pos("x", Ty::Any),
        pos("t", Ty::Any),
    ],
    Ty::Any,
    log_to_real,
);

pub static MEIJERINT_DEFINITE: Op = Op::function(
    "meijerint_definite",
    "sympy.integrals.meijerint.meijerint_definite",
    &[
        pos("f", Ty::Any),
        pos("x", Ty::Any),
        pos("a", Ty::Any),
        pos("b", Ty::Any),
    ],
    Ty::Any,
    meijerint_definite,
);

pub static MEIJERINT_INDEFINITE: Op = Op::function(
    "meijerint_indefinite",
    "sympy.integrals.meijerint.meijerint_indefinite",
    &[pos("f", Ty::Any), pos("x", Ty::Any)],
    Ty::Any,
    meijerint_indefinite,
);

pub static MEIJERINT_INVERSION: Op = Op::function(
    "meijerint_inversion",
    "sympy.integrals.meijerint.meijerint_inversion",
    &[pos("f", Ty::Any), pos("x", Ty::Any), pos("t", Ty::Any)],
    Ty::Any,
    meijerint_inversion,
);
