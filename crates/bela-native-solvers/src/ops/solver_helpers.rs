//! Scalar solver and inequality helpers over shared values.
use crate::bind::Args;
pub use crate::context::expression_args::{e, es, items, list};
use crate::error::Result;
use crate::op::{Lit, Op, Ty, kwonly, opt, pos, varargs, varkw};
use crate::payload::Attempt;
use crate::registry::{LegacyRoute, RuntimeExtensions};
use crate::{Ctx, Value};
use bela_core::build::inequality_types::RatItem;
use bela_core::{Compound, Error, Expr, Node};
#[allow(unused_imports)]
use bela_native_matrix_support as matrix_owner;
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_ode::ode;
use bela_polytools::poly::Poly;
use bela_polytools::prelude::InequalitiesPolynomialContext as _;
use bela_polytools::prelude::InequalitiesRationalContext;
#[allow(unused_imports)]
use bela_polytools::prelude::*;
use bela_sets::prelude::InequalitiesAbsoluteContext as _;
use bela_sets::prelude::InequalitiesContext as _;
#[allow(unused_imports)]
use bela_sets::prelude::*;
use bela_solvers::prelude::LinsolveContext as _;
use bela_solvers::prelude::RecurrContext as _;
use bela_solvers::prelude::SolveLinearContext as _;
use bela_solvers::prelude::SolvesetCheckContext as _;
use bela_solvers::prelude::SolvesetDecompositionContext as _;
use bela_solvers::prelude::SolvesetInvertContext as _;
use bela_solvers::prelude::SolvesetSolvifyContext as _;
use bela_solvers::prelude::UnradContext as _;
#[allow(unused_imports)]
use bela_solvers::prelude::*;
fn pair(a: Expr, b: Expr) -> Value {
    Value::Tuple(vec![Value::Expr(a), Value::Expr(b)])
}
fn optional(v: Option<Expr>) -> Value {
    v.map(Value::Expr).unwrap_or(Value::None)
}
pub fn poly(ctx: &Ctx<'_>, v: &Value) -> Result<Poly> {
    ctx.poly_of(v)?.map(|(p, _)| p).ok_or_else(|| {
        Error::Attribute(format!(
            "'{}' object has no attribute '_rep'",
            ctx.host.type_name(v)
        ))
        .into()
    })
}
fn unpack(ctx: &Ctx<'_>, v: &Value, n: usize) -> Result<Vec<Value>> {
    let xs = items(ctx, v)?;
    if xs.len() != n {
        return Err(Error::InvalidArgument(if xs.len() > n {
            format!("too many values to unpack (expected {n})")
        } else {
            format!(
                "not enough values to unpack (expected {n}, got {})",
                xs.len()
            )
        })
        .into());
    }
    Ok(xs)
}
fn decompogen_entry(core: &bela_core::Context, f: &Expr, symbol: &Expr) -> Result<Value> {
    Ok(list(core.decompogen(f, symbol)?))
}
fn decompogen(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let f = e(ctx, a, 0)?;
    let symbol = e(ctx, a, 1)?;
    ctx.detached(|| decompogen_entry(ctx.core, &f, &symbol))
}
fn compogen(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let gs = es(ctx, &a.value(0))?;
    if gs.is_empty() {
        return Err(Error::Index("list index out of range".into()).into());
    }
    Ok(Value::Expr(ctx.core.compogen(&gs, &e(ctx, a, 1)?)?))
}
fn recurrence(ctx: &Ctx<'_>, a: &Args, kind: u8) -> Result<Value> {
    let cs = es(ctx, &a.value(0))?;
    let f = e(ctx, a, 1)?;
    let n = e(ctx, a, 2)?;
    let shift = if kind == 0 {
        ctx.index(&a.value(3), "shift")?
    } else {
        0
    };
    let hints = &a.varkw;
    let symbols = hints
        .iter()
        .find(|(k, _)| k == "symbols")
        .map(|(_, v)| ctx.truthy(v))
        .transpose()?
        .unwrap_or(false);
    let result = ctx.detached(|| match kind {
        0 => ctx.core.rsolve_poly(&cs, &f, &n, shift),
        1 => ctx.core.rsolve_ratio(&cs, &f, &n),
        _ => ctx.core.rsolve_hyper(&cs, &f, &n),
    })?;
    Ok(match result {
        None => Value::None,
        Some((f, cs)) => {
            if symbols {
                Value::Tuple(vec![Value::Expr(f), list(cs)])
            } else {
                Value::Expr(f)
            }
        }
    })
}
fn rsolve_poly(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    recurrence(ctx, a, 0)
}
fn rsolve_ratio(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    recurrence(ctx, a, 1)
}
fn rsolve_hyper(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    recurrence(ctx, a, 2)
}
fn solve_poly_inequality(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    if ctx.poly_of(&a.value(0))?.is_none() {
        return Err(Error::InvalidArgument(
            "For efficiency reasons, `poly` should be a Poly instance".into(),
        )
        .into());
    }
    Ok(list(ctx.core.solve_poly_inequality(
        &poly(ctx, &a.value(0))?,
        &ctx.string(&a.value(1), "rel")?,
    )?))
}
fn solve_poly_inequalities(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let ps = items(ctx, &a.value(0))?
        .iter()
        .map(|v| {
            let p = unpack(ctx, v, 2)?;
            Ok((poly(ctx, &p[0])?, ctx.string(&p[1], "rel")?))
        })
        .collect::<Result<Vec<_>>>()?;
    Ok(Value::Expr(ctx.core.solve_poly_inequalities(&ps)?))
}
fn solve_rational_inequalities(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let mut groups = vec![];
    for group in items(ctx, &a.value(0))? {
        let mut row = vec![];
        for item in items(ctx, &group)? {
            let p = unpack(ctx, &item, 2)?;
            let nd = unpack(ctx, &p[0], 2)?;
            row.push((
                (poly(ctx, &nd[0])?, poly(ctx, &nd[1])?),
                ctx.string(&p[1], "rel")?,
            ));
        }
        groups.push(row);
    }
    Ok(Value::Expr(ctx.core.solve_rational_inequalities(&groups)?))
}
fn reduce_rational_inequalities(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let mut groups = vec![];
    for group in items(ctx, &a.value(0))? {
        let mut row = vec![];
        for item in items(ctx, &group)? {
            row.push(match item {
                Value::Tuple(ref v) => {
                    let p = unpack(ctx, &Value::Tuple(v.clone()), 2)?;
                    RatItem::Pair(ctx.sympify_expr(&p[0])?, ctx.string(&p[1], "rel")?)
                }
                Value::Bool(_) => {
                    return Err(Error::Attribute(
                        "'bool' object has no attribute 'is_Relational'".into(),
                    )
                    .into());
                }
                v => RatItem::Expr(ctx.sympify_expr(&v)?),
            });
        }
        groups.push(row);
    }
    Ok(Value::Expr(ctx.core.reduce_rational_inequalities(
        &groups,
        &e(ctx, a, 1)?,
        a.truthy(ctx, 2)?,
    )?))
}
/// The expression-only callers encode relation strings as Symbols. Decode
/// just these operands, leaving the typed descriptors strict about strings.
fn legacy_inequality_arg(_: &Ctx<'_>, op: &Op, index: usize, e: &Expr) -> Result<Attempt<Value>> {
    let relation = |e: &Expr| match e.node() {
        Node::Symbol(s) => Value::str(s.name()),
        _ => Value::Expr(e.clone()),
    };
    Ok(match (op.name, index, e.node()) {
        ("reduce_abs_inequality", 1, _) => Attempt::Handled(relation(e)),
        ("reduce_abs_inequalities", 0, Node::Compound(Compound::Tuple, pairs)) => {
            Attempt::Handled(Value::Tuple(
                pairs
                    .iter()
                    .map(|pair| match pair.node() {
                        Node::Compound(Compound::Tuple, args) if args.len() == 2 => {
                            Value::Tuple(vec![Value::Expr(args[0].clone()), relation(&args[1])])
                        }
                        _ => Value::Expr(pair.clone()),
                    })
                    .collect(),
            ))
        }
        // A symbolic Boolean is a valid inequality; a builtin bool is not.
        ("solve_univariate_inequality", 0, Node::Special(s)) if s.is_boolean() => {
            Attempt::Handled(Value::Expr(e.clone()))
        }
        _ => Attempt::Declined,
    })
}

static INEQUALITY_CODEC: RuntimeExtensions = RuntimeExtensions {
    legacy_routes: &[LegacyRoute {
        key: "solver.inequality_arguments",
        decode: legacy_inequality_arg,
        project: |_, _| Ok(Attempt::Declined),
    }],
    ..RuntimeExtensions::EMPTY
};
crate::register_runtime_extensions! { INEQUALITY_CODEC }

fn reduce_abs_inequality(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(Value::Expr(ctx.core.reduce_abs_inequality(
        &e(ctx, a, 0)?,
        &ctx.string(&a.value(1), "rel")?,
        &e(ctx, a, 2)?,
    )?))
}
fn reduce_abs_inequalities(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let pairs = items(ctx, &a.value(0))?
        .iter()
        .map(|p| {
            let p = unpack(ctx, p, 2)?;
            Ok((ctx.sympify_expr(&p[0])?, ctx.string(&p[1], "rel")?))
        })
        .collect::<Result<Vec<_>>>()?;
    Ok(Value::Expr(
        ctx.core.reduce_abs_inequalities(&pairs, &e(ctx, a, 1)?)?,
    ))
}
fn domain(ctx: &Ctx<'_>, v: &Value) -> Result<Expr> {
    match v {
        Value::Builtin("Reals") => Ok(ctx.core.set_singleton(Compound::Reals)),
        _ => ctx.sympify_expr(v),
    }
}
fn solve_univariate_inequality(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let g = e(ctx, a, 1)?;
    let d = domain(ctx, &a.value(3))?;
    if matches!(a.value(0), Value::Bool(_))
        && d == ctx.core.set_singleton(Compound::Reals)
        && bela_core::assume::facts(&g).extended_real() != Some(false)
    {
        let real = bela_core::assume::facts(&g).extended_real();
        return Err(Error::Attribute(format!(
            "'bool' object has no attribute '{}'",
            if real == Some(true) {
                "lhs"
            } else {
                "xreplace"
            }
        ))
        .into());
    }
    Ok(Value::Expr(ctx.core.solve_univariate_inequality_full(
        &e(ctx, a, 0)?,
        &g,
        a.truthy(ctx, 2)?,
        &d,
        a.truthy(ctx, 4)?,
    )?))
}
fn singleton_or_items(ctx: &Ctx<'_>, v: &Value) -> Result<Vec<Expr>> {
    if ctx.host.iterable(v)? {
        es(ctx, v)
    } else {
        Ok(vec![ctx.sympify_expr(v)?])
    }
}
fn reduce_inequalities(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let expr = singleton_or_items(ctx, &a.value(0))?;
    let syms = singleton_or_items(ctx, &a.value(1))?;
    Ok(Value::Expr(ctx.core.reduce_inequalities(&expr, &syms)?))
}
fn invert_real(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (p, q) = ctx.core.invert_dom(
        &e(ctx, a, 0)?,
        &e(ctx, a, 1)?,
        &e(ctx, a, 2)?,
        &ctx.core.set_singleton(Compound::Reals),
    )?;
    Ok(pair(p, q))
}
fn domain_check(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(Value::Bool(ctx.core.domain_check(
        &e(ctx, a, 0)?,
        &e(ctx, a, 1)?,
        &e(ctx, a, 2)?,
    )?))
}
fn solve_decomposition(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(Value::Expr(ctx.core.solve_decomposition(
        &e(ctx, a, 0)?,
        &e(ctx, a, 1)?,
        &domain(ctx, &a.value(2))?,
    )?))
}
fn solvify(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(ctx
        .core
        .solvify_full(&e(ctx, a, 0)?, &e(ctx, a, 1)?, &domain(ctx, &a.value(2))?)?
        .map(list)
        .unwrap_or(Value::None))
}
fn syms(ctx: &Ctx<'_>, a: &Args, _i: usize, flatten: bool) -> Result<Vec<Expr>> {
    let v = &a.varargs;
    if flatten && v.len() == 1 && ctx.host.iterable(&v[0])? {
        es(ctx, &v[0])
    } else {
        v.iter().map(|x| ctx.sympify_expr(x)).collect()
    }
}
fn linear_dicts(
    ctx: &Ctx<'_>,
    eqs: &[Expr],
    syms: &[Expr],
) -> Result<Vec<bela_solvers::linsolve::LinDict>> {
    match ctx.core.linear_eq_to_dict(eqs, syms) {
        Err(Error::InvalidArgument(m)) if m.trim_start_matches('\n').starts_with("nonlinear") => {
            Err(Error::InvalidArgument(format!("{}{m}", bela_solvers::NONLINEAR_ERROR)).into())
        }
        r => Ok(r?),
    }
}
fn duplicate(xs: &[Expr]) -> bool {
    xs.iter().enumerate().any(|(i, e)| xs[..i].contains(e))
}
fn linear_coeffs(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let ss = &a.varargs;
    if ss.len() == 1 && ctx.host.iterable(&ss[0])? {
        return Err(Error::InvalidArgument("expecting unpacked symbols, *syms".into()).into());
    }
    let syms = syms(ctx, a, 1, false)?;
    if duplicate(&syms) {
        return Err(Error::InvalidArgument("duplicate symbols given".into()).into());
    }
    let eq = ctx.strict_sympify(&a.value(0))?;
    let mut result = linear_dicts(ctx, &[eq], &syms)?;
    let (c, d) = result.remove(0);
    if a.truthy(ctx, 2)? {
        let mut d = d
            .into_iter()
            .map(|(k, v)| (Value::Expr(k), Value::Expr(v)))
            .collect::<Vec<_>>();
        if !c.is_zero() {
            d.push((Value::Expr(ctx.core.one()), Value::Expr(c)));
        }
        Ok(Value::Dict(d))
    } else {
        let mut values = syms
            .iter()
            .map(|s| {
                d.iter()
                    .find(|(k, _)| k == s)
                    .map(|(_, v)| v.clone())
                    .unwrap_or_else(|| ctx.core.zero())
            })
            .collect::<Vec<_>>();
        values.push(c);
        Ok(list(values))
    }
}
fn linear_eq_to_matrix(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    if a.varargs.is_empty() {
        return Err(Error::InvalidArgument(
            "Symbols must be given, for which coefficients are to be found.".into(),
        )
        .into());
    }
    if a.varargs
        .first()
        .is_some_and(|v| matches!(v, Value::Set(_)))
        || a.varargs
            .first()
            .map(|v| {
                ctx.host
                    .instance_of(v, &Value::Class("builtins.set".into()))
            })
            .transpose()?
            .unwrap_or(false)
    {
        return Err(Error::Type(
            "Unordered 'set' type is not supported as input for symbols.".into(),
        )
        .into());
    }
    let syms = syms(ctx, a, 1, true)?;
    if duplicate(&syms) {
        return Err(Error::InvalidArgument("Symbols must be unique".into()).into());
    }
    let raw = a.value(0);
    if (match &(raw) {
        Value::Bool(_) => true,
        Value::Set(_) => true,
        Value::FrozenSet(_) => true,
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
        Value::None => true,
        _ => false,
    }) || ctx
        .host
        .instance_of(&raw, &Value::Class("builtins.set".into()))?
        || matches!(&raw,Value::Expr(e) if matches!(e.node(),bela_core::Node::Special(bela_core::Special::True|bela_core::Special::False)|bela_core::Node::Compound(Compound::FiniteSet,_)))
    {
        return Err(Error::InvalidArgument(
            "\nEquation(s) must be given as a sequence, Expr, Eq or Matrix.".into(),
        )
        .into());
    }
    let eqs = singleton_or_items(ctx, &raw)?;
    let dicts = linear_dicts(ctx, &eqs, &syms)?;
    let mut data = vec![];
    let mut rhs = vec![];
    for (c, d) in &dicts {
        for s in &syms {
            data.push(
                d.iter()
                    .find(|(k, _)| k == s)
                    .map(|(_, v)| v.clone())
                    .unwrap_or_else(|| ctx.core.zero()),
            );
        }
        rhs.push(ctx.core.neg(c)?);
    }
    let matrix = |r, c, d| {
        matrix_owner::values::from_arc(std::sync::Arc::new((
            bela_core::matrix_data::Matrix::new(r, c, d),
            matrix_owner::MatrixClass::MutableDense,
        )))
    };
    Ok(Value::Tuple(vec![
        matrix(dicts.len(), syms.len(), data),
        matrix(dicts.len(), 1, rhs),
    ]))
}
fn constantsimp_one(ctx: &Ctx<'_>, v: &Value, cs: &bela_core::hash::ExprSet) -> Result<Value> {
    match v {
        Value::List(xs) | Value::Tuple(xs) | Value::Set(xs) => {
            let out = xs
                .iter()
                .map(|x| constantsimp_one(ctx, x, cs))
                .collect::<Result<Vec<_>>>()?;
            Ok(match v {
                Value::List(_) => Value::List(out),
                Value::Set(_) => Value::Set(out),
                _ => Value::Tuple(out),
            })
        }
        _ => Ok(Value::Expr(ode::constantsimp(
            ctx.core,
            &ctx.sympify_expr(v)?,
            cs,
        )?)),
    }
}
fn constantsimp(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    constantsimp_one(
        ctx,
        &a.value(0),
        &es(ctx, &a.value(1))?.into_iter().collect(),
    )
}
fn constant_renumber(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let raw = a.value(0);
    let v = a.value(1);
    let n = a.value(2);
    let vs = if v.is_none() {
        None
    } else {
        Some(es(ctx, &v)?.into_iter().collect())
    };
    let value = if matches!(raw, Value::List(_) | Value::Tuple(_) | Value::Set(_)) {
        ctx.core.tuple(&es(ctx, &raw)?)?
    } else {
        ctx.sympify_expr(&raw)?
    };
    let result = if n.is_none() {
        ode::constant_renumber(ctx.core, &value, vs.as_ref(), None)?
    } else {
        let iter = ctx.host.iterator(&n)?;
        let mut next = || {
            ctx.host
                .next_object(&iter)?
                .map(|v| ctx.sympify_expr(&v))
                .transpose()
        };
        ode::constants::constant_renumber_stream(ctx.core, &value, vs.as_ref(), Some(&mut next))?
    };
    Ok(match raw {
        Value::List(_) => list(result.args().to_vec()),
        Value::Tuple(_) => Value::Tuple(result.args().iter().cloned().map(Value::Expr).collect()),
        Value::Set(_) => Value::Set(result.args().iter().cloned().map(Value::Expr).collect()),
        _ => Value::Expr(result),
    })
}
fn homogeneous_order(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(optional(ode::homogeneous_order(
        ctx.core,
        &e(ctx, a, 0)?,
        &syms(ctx, a, 1, false)?,
    )?))
}
fn ode_order(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(Value::int(
        ode::ode_order(&e(ctx, a, 0)?, &e(ctx, a, 1)?) as i64
    ))
}
fn ode_sol_simplicity(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let raw = a.value(0);
    let is_list = matches!(raw, Value::List(_) | Value::Tuple(_) | Value::Set(_));
    let sols = if is_list {
        es(ctx, &raw)?
    } else {
        vec![e(ctx, a, 0)?]
    };
    let f = e(ctx, a, 1)?;
    let mut r = ode::ode_sol_simplicity(ctx.core, &sols, &f, a.truthy(ctx, 2)?)?;
    if is_list && sols.len() == 1 && r != ode::simp::OO {
        r = ode::simp::list_str(&sols).chars().count() as i64;
    }
    Ok(if r == ode::simp::OO {
        Value::Expr(ctx.core.special(bela_core::Special::Infinity))
    } else {
        Value::int(r)
    })
}
fn sub_func_doit(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(Value::Expr(ode::sub_func_doit(
        ctx.core,
        &e(ctx, a, 0)?,
        &e(ctx, a, 1)?,
        &e(ctx, a, 2)?,
    )?))
}
fn solve_linear(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (p, q) = ctx.core.solve_linear(
        &e(ctx, a, 0)?,
        &e(ctx, a, 1)?,
        &es(ctx, &a.value(2))?,
        &es(ctx, &a.value(3))?,
    )?;
    Ok(pair(p, q))
}
fn denoms(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(Value::Set(
        ctx.core
            .denoms_of(&e(ctx, a, 0)?, &syms(ctx, a, 1, true)?)
            .into_iter()
            .map(Value::Expr)
            .collect(),
    ))
}
fn unrad(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let reverse = a
        .varkw
        .iter()
        .find(|(k, _)| k == "_reverse")
        .map(|(_, v)| ctx.truthy(v))
        .transpose()?
        .unwrap_or(false);
    Ok(
        match ctx
            .core
            .unrad_reverse(&e(ctx, a, 0)?, &syms(ctx, a, 1, false)?, reverse)?
        {
            None => Value::None,
            Some(result) => Value::Tuple(vec![
                Value::Expr(result.eq),
                list(result.cov.into_iter().flat_map(|(p, q)| [p, q]).collect()),
            ]),
        },
    )
}

pub static DECOMPOGEN: Op = Op::function(
    "decompogen",
    "sympy.solvers.decompogen.decompogen",
    &[pos("f", Ty::Any), pos("symbol", Ty::Any)],
    Ty::Any,
    decompogen,
)
.fast(crate::Fast::ExprPair(decompogen_entry));

pub static COMPOGEN: Op = Op::function(
    "compogen",
    "sympy.solvers.decompogen.compogen",
    &[pos("g_s", Ty::Any), pos("symbol", Ty::Any)],
    Ty::Any,
    compogen,
);

pub static RSOLVE_POLY: Op = Op::function(
    "rsolve_poly",
    "sympy.solvers.recurr.rsolve_poly",
    &[
        pos("coeffs", Ty::Any),
        pos("f", Ty::Any),
        pos("n", Ty::Any),
        opt("shift", Ty::Any, Lit::Int(0)),
        varkw("hints"),
    ],
    Ty::Any,
    rsolve_poly,
);

pub static RSOLVE_RATIO: Op = Op::function(
    "rsolve_ratio",
    "sympy.solvers.recurr.rsolve_ratio",
    &[
        pos("coeffs", Ty::Any),
        pos("f", Ty::Any),
        pos("n", Ty::Any),
        varkw("hints"),
    ],
    Ty::Any,
    rsolve_ratio,
);

pub static RSOLVE_HYPER: Op = Op::function(
    "rsolve_hyper",
    "sympy.solvers.recurr.rsolve_hyper",
    &[
        pos("coeffs", Ty::Any),
        pos("f", Ty::Any),
        pos("n", Ty::Any),
        varkw("hints"),
    ],
    Ty::Any,
    rsolve_hyper,
);

pub static SOLVE_POLY_INEQUALITY: Op = Op::function(
    "solve_poly_inequality",
    "sympy.solvers.inequalities.solve_poly_inequality",
    &[pos("poly", Ty::Any), pos("rel", Ty::Any)],
    Ty::Any,
    solve_poly_inequality,
);

pub static SOLVE_POLY_INEQUALITIES: Op = Op::function(
    "solve_poly_inequalities",
    "sympy.solvers.inequalities.solve_poly_inequalities",
    &[pos("polys", Ty::Any)],
    Ty::Any,
    solve_poly_inequalities,
);

pub static SOLVE_RATIONAL_INEQUALITIES: Op = Op::function(
    "solve_rational_inequalities",
    "sympy.solvers.inequalities.solve_rational_inequalities",
    &[pos("eqs", Ty::Any)],
    Ty::Any,
    solve_rational_inequalities,
);

pub static REDUCE_RATIONAL_INEQUALITIES: Op = Op::function(
    "reduce_rational_inequalities",
    "sympy.solvers.inequalities.reduce_rational_inequalities",
    &[
        pos("exprs", Ty::Any),
        pos("gen", Ty::Any),
        opt("relational", Ty::Any, Lit::Bool(true)),
    ],
    Ty::Any,
    reduce_rational_inequalities,
);

pub static REDUCE_ABS_INEQUALITY: Op = Op::function(
    "reduce_abs_inequality",
    "sympy.solvers.inequalities.reduce_abs_inequality",
    &[
        pos("expr", Ty::Any),
        pos("rel", Ty::Any),
        pos("gen", Ty::Any),
    ],
    Ty::Any,
    reduce_abs_inequality,
);

pub static REDUCE_ABS_INEQUALITIES: Op = Op::function(
    "reduce_abs_inequalities",
    "sympy.solvers.inequalities.reduce_abs_inequalities",
    &[pos("exprs", Ty::Any), pos("gen", Ty::Any)],
    Ty::Any,
    reduce_abs_inequalities,
);

pub static SOLVE_UNIVARIATE_INEQUALITY: Op = Op::function(
    "solve_univariate_inequality",
    "sympy.solvers.inequalities.solve_univariate_inequality",
    &[
        pos("expr", Ty::Any),
        pos("gen", Ty::Any),
        opt("relational", Ty::Any, Lit::Bool(true)),
        opt("domain", Ty::Any, Lit::Name("Reals")),
        opt("continuous", Ty::Any, Lit::Bool(false)),
    ],
    Ty::Any,
    solve_univariate_inequality,
);

pub static REDUCE_INEQUALITIES: Op = Op::function(
    "reduce_inequalities",
    "sympy.solvers.inequalities.reduce_inequalities",
    &[
        pos("inequalities", Ty::Any),
        opt("symbols", Ty::Any, Lit::EmptyList),
    ],
    Ty::Any,
    reduce_inequalities,
);

pub static INVERT_REAL: Op = Op::function(
    "invert_real",
    "sympy.solvers.solveset.invert_real",
    &[pos("f_x", Ty::Any), pos("y", Ty::Any), pos("x", Ty::Any)],
    Ty::Any,
    invert_real,
);

pub static LINEAR_EQ_TO_MATRIX: Op = Op::function(
    "linear_eq_to_matrix",
    "sympy.solvers.solveset.linear_eq_to_matrix",
    &[pos("equations", Ty::Any), varargs("symbols", Ty::Any)],
    Ty::Any,
    linear_eq_to_matrix,
);

pub static DOMAIN_CHECK: Op = Op::function(
    "domain_check",
    "sympy.solvers.solveset.domain_check",
    &[pos("f", Ty::Any), pos("symbol", Ty::Any), pos("p", Ty::Any)],
    Ty::Any,
    domain_check,
);

pub static LINEAR_COEFFS: Op = Op::function(
    "linear_coeffs",
    "sympy.solvers.solveset.linear_coeffs",
    &[
        pos("eq", Ty::Any),
        varargs("syms", Ty::Any),
        kwonly("dict", Ty::Any, Lit::Bool(false)),
    ],
    Ty::Any,
    linear_coeffs,
);

pub static SOLVIFY: Op = Op::function(
    "solvify",
    "sympy.solvers.solveset.solvify",
    &[
        pos("f", Ty::Any),
        pos("symbol", Ty::Any),
        pos("domain", Ty::Any),
    ],
    Ty::Any,
    solvify,
);

pub static SOLVE_DECOMPOSITION: Op = Op::function(
    "solve_decomposition",
    "sympy.solvers.solveset.solve_decomposition",
    &[
        pos("f", Ty::Any),
        pos("symbol", Ty::Any),
        pos("domain", Ty::Any),
    ],
    Ty::Any,
    solve_decomposition,
);

pub static CONSTANT_RENUMBER: Op = Op::function(
    "constant_renumber",
    "sympy.solvers.ode.ode.constant_renumber",
    &[
        pos("expr", Ty::Any),
        opt("variables", Ty::Any, Lit::None),
        opt("newconstants", Ty::Any, Lit::None),
    ],
    Ty::Any,
    constant_renumber,
);

pub static CONSTANTSIMP: Op = Op::function(
    "constantsimp",
    "sympy.solvers.ode.ode.constantsimp",
    &[pos("expr", Ty::Any), pos("constants", Ty::Any)],
    Ty::Any,
    constantsimp,
);

pub static HOMOGENEOUS_ORDER: Op = Op::function(
    "homogeneous_order",
    "sympy.solvers.ode.ode.homogeneous_order",
    &[pos("eq", Ty::Any), varargs("symbols", Ty::Any)],
    Ty::Any,
    homogeneous_order,
);

pub static ODE_ORDER: Op = Op::function(
    "ode_order",
    "sympy.solvers.deutils.ode_order",
    &[pos("expr", Ty::Any), pos("func", Ty::Any)],
    Ty::Any,
    ode_order,
);

pub static ODE_SOL_SIMPLICITY: Op = Op::function(
    "ode_sol_simplicity",
    "sympy.solvers.ode.ode.ode_sol_simplicity",
    &[
        pos("sol", Ty::Any),
        pos("func", Ty::Any),
        opt("trysolving", Ty::Any, Lit::Bool(true)),
    ],
    Ty::Any,
    ode_sol_simplicity,
);

pub static SUB_FUNC_DOIT: Op = Op::function(
    "sub_func_doit",
    "sympy.solvers.ode.subscheck.sub_func_doit",
    &[
        pos("eq", Ty::Any),
        pos("func", Ty::Any),
        pos("new", Ty::Any),
    ],
    Ty::Any,
    sub_func_doit,
);

pub static SOLVE_LINEAR: Op = Op::function(
    "solve_linear",
    "sympy.solvers.solvers.solve_linear",
    &[
        pos("lhs", Ty::Any),
        opt("rhs", Ty::Any, Lit::Int(0)),
        opt("symbols", Ty::Any, Lit::EmptyList),
        opt("exclude", Ty::Any, Lit::EmptyList),
    ],
    Ty::Any,
    solve_linear,
);

pub static DENOMS: Op = Op::function(
    "denoms",
    "sympy.solvers.solvers.denoms",
    &[pos("eq", Ty::Any), varargs("symbols", Ty::Any)],
    Ty::Any,
    denoms,
);

pub static UNRAD: Op = Op::function(
    "unrad",
    "sympy.solvers.solvers.unrad",
    &[pos("eq", Ty::Any), varargs("syms", Ty::Any), varkw("flags")],
    Ty::Any,
    unrad,
);
