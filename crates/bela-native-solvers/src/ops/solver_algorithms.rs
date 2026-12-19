//! Riccati, polynomial-system and linear-programming algorithms.
use super::polys::options::Options;
use super::solver_helpers::{e, es, items, list, poly};
use crate::bind::Args;
use crate::error::Result;
use crate::op::{Lit, Op, Ty, kwonly, opt, pos, varargs, varkw};
use crate::{Ctx, Value};
use bela_core::Error;
use bela_core::Expr;
use bela_core::Special;
#[allow(unused_imports)]
use bela_native_polys::ValueExt as _;
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_ode::ode::riccati as rc;
use bela_polytools::poly::Poly;
use bela_polytools::prelude::PolyApiRepresentationContext as _;
use bela_polytools::prelude::PolyFactorizationContext as _;
use bela_polytools::prelude::PolytoolsDegreeContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;
use bela_solvers::prelude::BivariateApiContext as _;
use bela_solvers::prelude::PolysysContext as _;
use bela_solvers::prelude::PolysysFactorSystemContext as _;
use bela_solvers::prelude::PolysysTriangulatedContext as _;
use bela_solvers::prelude::SimplexLpContext as _;
#[allow(unused_imports)]
use bela_solvers::prelude::*;
fn rc_result<T>(result: bela_core::Result<T>) -> Result<T> {
    match result {
        Err(Error::Key(k)) => match k.parse::<i64>() {
            Ok(key) => Err(crate::NativeError::Key {
                key: Value::int(key),
                message: key.to_string(),
            }),
            Err(_) => Err(Error::Key(k).into()),
        },
        result => Ok(result?),
    }
}
fn rows(xs: Vec<Vec<Expr>>) -> Value {
    Value::List(xs.into_iter().map(list).collect())
}
fn choices(xs: Vec<Vec<Expr>>) -> Value {
    if xs.len() == 1 {
        list(xs.into_iter().next().unwrap())
    } else {
        rows(xs)
    }
}
fn series(ctx: &Ctx<'_>, v: &Value) -> Result<Vec<(i64, Expr)>> {
    let pairs = match ctx.items(v)? {
        Some(crate::context::Items::Mapping(kv)) => kv,
        _ => return Err(Error::Type("expected a mapping of Laurent coefficients".into()).into()),
    };
    pairs
        .iter()
        .map(|(k, v)| Ok((ctx.index(k, "key")?, ctx.sympify_expr(v)?)))
        .collect()
}
fn riccati_normal(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(Value::Expr(rc::riccati_normal(
        ctx.core,
        &e(ctx, a, 0)?,
        &e(ctx, a, 1)?,
        &e(ctx, a, 2)?,
        &e(ctx, a, 3)?,
    )?))
}
fn riccati_inverse_normal(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let bp = if a.value(4).is_none() {
        None
    } else {
        Some(e(ctx, a, 4)?)
    };
    Ok(Value::Expr(rc::riccati_inverse_normal(
        ctx.core,
        &e(ctx, a, 0)?,
        &e(ctx, a, 1)?,
        &e(ctx, a, 2)?,
        &e(ctx, a, 3)?,
        bp.as_ref(),
    )?))
}
fn val_at_inf(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let num = poly(ctx, &a.value(0))?;
    let den = poly(ctx, &a.value(1))?;
    let x = e(ctx, a, 2)?;
    let nd = ctx
        .core
        .poly_degree(&num, ctx.core.poly_gen_level(&num, &x)?);
    let dd = ctx
        .core
        .poly_degree(&den, ctx.core.poly_gen_level(&den, &x)?);
    Ok(match (dd, nd) {
        (Some(d), Some(n)) => Value::int(d - n),
        (Some(_), None) => Value::Expr(ctx.core.special(Special::Infinity)),
        (None, Some(_)) => Value::Expr(ctx.core.special(Special::NegativeInfinity)),
        _ => Value::Expr(ctx.core.special(Special::NaN)),
    })
}
fn inverse_transform_poly(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (n, d) = rc::inverse_transform_poly(
        ctx.core,
        &poly(ctx, &a.value(0))?,
        &poly(ctx, &a.value(1))?,
        &e(ctx, a, 2)?,
    )?;
    let pure = ctx
        .poly_of(&a.value(0))?
        .map(|(_, pure)| pure)
        .unwrap_or(false);
    Ok(Value::Tuple(vec![
        Value::poly(n, pure),
        Value::poly(d, pure),
    ]))
}
fn limit_at_inf(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let r = rc::limit_at_inf(
        ctx.core,
        &poly(ctx, &a.value(0))?,
        &poly(ctx, &a.value(1))?,
        &e(ctx, a, 2)?,
    )?;
    // Only the lower-degree branch is zero, and SymPy returns it as the
    // Python int `0` (a ratio of leading coefficients is never zero).
    Ok(if r.is_zero() {
        Value::int(0)
    } else {
        Value::Expr(r)
    })
}
fn construct_c_case_1(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(rows(rc::construct_c_case_1(
        ctx.core,
        &poly(ctx, &a.value(0))?,
        &poly(ctx, &a.value(1))?,
        &e(ctx, a, 2)?,
        &e(ctx, a, 3)?,
    )?))
}
fn construct_c_case_2(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(choices(rc::construct_c_case_2(
        ctx.core,
        &poly(ctx, &a.value(0))?,
        &poly(ctx, &a.value(1))?,
        &e(ctx, a, 2)?,
        &e(ctx, a, 3)?,
        a.int(ctx, 4)?,
    )?))
}
fn construct_c(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let num = poly(ctx, &a.value(0))?;
    let den = poly(ctx, &a.value(1))?;
    let x = e(ctx, a, 2)?;
    let poles = es(ctx, &a.value(3))?;
    let muls = items(ctx, &a.value(4))?;
    let mut result = vec![];
    for (pole, mul) in poles.iter().zip(&muls) {
        let mul = ctx.index(mul, "mul")?;
        let v = match mul {
            1 => vec![Value::List(vec![Value::int(1)])],
            2 => match rows(rc::construct_c_case_1(ctx.core, &num, &den, &x, pole)?) {
                Value::List(v) => v,
                _ => unreachable!(),
            },
            _ => match choices(rc::construct_c_case_2(ctx.core, &num, &den, &x, pole, mul)?) {
                Value::List(v) => v,
                _ => unreachable!(),
            },
        };
        result.push(Value::List(v));
    }
    Ok(Value::List(result))
}
fn construct_d_case_4(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(choices(rc_result(rc::construct_d_case_4(
        ctx.core,
        &series(ctx, &a.value(0))?,
        a.int(ctx, 1)?,
    ))?))
}
fn construct_d_case_5(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(choices(rc_result(rc::construct_d_case_5(
        ctx.core,
        &series(ctx, &a.value(0))?,
    ))?))
}
fn construct_d_case_6(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(rows(rc::construct_d_case_6(
        ctx.core,
        &poly(ctx, &a.value(0))?,
        &poly(ctx, &a.value(1))?,
        &e(ctx, a, 2)?,
    )?))
}
fn construct_d(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let n = poly(ctx, &a.value(0))?;
    let d = poly(ctx, &a.value(1))?;
    let x = e(ctx, a, 2)?;
    let val = a.int(ctx, 3)?;
    let mul = if val < 0 { -val } else { 0 };
    let ser = rc::rational_laurent_series(ctx.core, &n, &d, &x, None, mul, 1)?;
    Ok(if val < 0 {
        choices(rc_result(rc::construct_d_case_4(ctx.core, &ser, -val / 2))?)
    } else if val == 0 {
        choices(rc_result(rc::construct_d_case_5(ctx.core, &ser))?)
    } else {
        rows(rc::construct_d_case_6(ctx.core, &n, &d, &x)?)
    })
}
fn rational_laurent_series(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let r = e(ctx, a, 3)?;
    let r = if matches!(r.node(), bela_core::Node::Special(Special::Infinity)) {
        None
    } else {
        Some(r)
    };
    let n = a.int(ctx, 5)?;
    let ser = rc::rational_laurent_series(
        ctx.core,
        &poly(ctx, &a.value(0))?,
        &poly(ctx, &a.value(1))?,
        &e(ctx, a, 2)?,
        r.as_ref(),
        a.int(ctx, 4)?,
        n.max(0) as usize,
    )?;
    Ok(Value::Dict(
        ser.into_iter()
            .map(|(k, v)| (Value::int(k), Value::Expr(v)))
            .collect(),
    ))
}
fn solve_riccati(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (f, x, b0, b1, b2) = (
        e(ctx, a, 0)?,
        e(ctx, a, 1)?,
        e(ctx, a, 2)?,
        e(ctx, a, 3)?,
        e(ctx, a, 4)?,
    );
    let general = a.truthy(ctx, 5)?;
    Ok(list(ctx.detached(|| {
        rc::solve_riccati(ctx.core, &f, &x, &b0, &b1, &b2, general)
    })?))
}
fn expr_values(ctx: &Ctx<'_>, v: &Value) -> Result<Vec<Expr>> {
    items(ctx, v)?
        .iter()
        .map(|v| {
            if let Some((p, _)) = ctx.poly_of(v)? {
                Ok(ctx.core.poly_as_expr(&p))
            } else {
                ctx.sympify_expr(v)
            }
        })
        .collect()
}
fn factor(ctx: &Ctx<'_>, a: &Args, kind: u8) -> Result<Value> {
    let eqs = expr_values(ctx, &a.value(0))?;
    let gens = items(ctx, &a.value(1))?;
    let opts = Options::build(ctx, &gens, &a.varkw)?.poly_opts();
    let (ps, only_numbers) = ctx.detached(|| ctx.core.factor_system_parallel_polys(&eqs, &opts))?;
    Ok(match kind {
        0 => rows(ctx.detached(|| ctx.core.factor_system_exprs(&ps, only_numbers))?),
        1 => rows(ctx.detached(|| ctx.core.factor_system_cond_polys(&ps, only_numbers))?),
        _ => Value::Expr(ctx.detached(|| ctx.core.factor_system_bool(&ps, only_numbers))?),
    })
}
fn factor_system(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    factor(ctx, a, 0)
}
fn factor_system_cond(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    factor(ctx, a, 1)
}
fn factor_system_bool(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    factor(ctx, a, 2)
}
fn factor_system_poly(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let mut ps = vec![];
    for value in items(ctx, &a.value(0))? {
        let Some((p, _)) = ctx.poly_of(&value)? else {
            return Err(Error::Type("polys should be a list of Poly instances".into()).into());
        };
        ps.push(p);
    }
    let out = ctx.detached(|| ctx.core.factor_system_poly(&ps))?;
    Ok(Value::List(
        out.into_iter()
            .map(|row| Value::List(row.into_iter().map(|p| Value::poly(p, false)).collect()))
            .collect(),
    ))
}
fn solution_tuples(out: Option<Vec<Vec<Expr>>>) -> Value {
    out.map(|rows| {
        Value::List(
            rows.into_iter()
                .map(|row| Value::Tuple(row.into_iter().map(Value::Expr).collect()))
                .collect(),
        )
    })
    .unwrap_or(Value::None)
}
fn solve_poly_system(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let values = items(ctx, &a.value(0))?;
    let mut options = Options::build(ctx, &a.varargs, &a.varkw)?;
    let ps = match super::polys::polify::parallel_poly_from_expr(ctx, &values, &mut options)? {
        Ok(ps) => ps.into_iter().map(|(p, _)| p).collect::<Vec<Poly>>(),
        Err(f) => {
            return Err(super::polys::polify::computation_failed(
                ctx,
                "solve_poly_system",
                values.len(),
                &f,
            ));
        }
    };
    let strict = a.truthy(ctx, 2)?;
    Ok(solution_tuples(ctx.detached(|| {
        ctx.core.solve_poly_system_polys(&ps, strict)
    })?))
}
fn solve_triangulated(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let opts = Options::build(ctx, &a.varargs, &a.varkw)?.poly_opts();
    let polys = expr_values(ctx, &a.value(0))?;
    let gens = a
        .varargs
        .iter()
        .map(|v| ctx.sympify_expr(v))
        .collect::<Result<Vec<_>>>()?;
    let ext = a
        .varkw
        .iter()
        .find(|(k, _)| k == "extension")
        .map(|(_, v)| ctx.truthy(v))
        .transpose()?
        .unwrap_or(false);
    Ok(solution_tuples(Some(ctx.detached(|| {
        ctx.core
            .solve_triangulated(&polys, &gens, opts.domain.as_ref(), ext)
    })?)))
}
pub static CONSTRUCT_C: Op = Op::function(
    "construct_c",
    "sympy.solvers.ode.riccati.construct_c",
    &[
        pos("num", Ty::Any),
        pos("den", Ty::Any),
        pos("x", Ty::Any),
        pos("poles", Ty::Any),
        pos("muls", Ty::Any),
    ],
    Ty::Any,
    construct_c,
);

pub static CONSTRUCT_C_CASE_1: Op = Op::function(
    "construct_c_case_1",
    "sympy.solvers.ode.riccati.construct_c_case_1",
    &[
        pos("num", Ty::Any),
        pos("den", Ty::Any),
        pos("x", Ty::Any),
        pos("pole", Ty::Any),
    ],
    Ty::Any,
    construct_c_case_1,
);

pub static CONSTRUCT_C_CASE_2: Op = Op::function(
    "construct_c_case_2",
    "sympy.solvers.ode.riccati.construct_c_case_2",
    &[
        pos("num", Ty::Any),
        pos("den", Ty::Any),
        pos("x", Ty::Any),
        pos("pole", Ty::Any),
        pos("mul", Ty::Any),
    ],
    Ty::Any,
    construct_c_case_2,
);

pub static CONSTRUCT_D: Op = Op::function(
    "construct_d",
    "sympy.solvers.ode.riccati.construct_d",
    &[
        pos("num", Ty::Any),
        pos("den", Ty::Any),
        pos("x", Ty::Any),
        pos("val_inf", Ty::Any),
    ],
    Ty::Any,
    construct_d,
);

pub static CONSTRUCT_D_CASE_4: Op = Op::function(
    "construct_d_case_4",
    "sympy.solvers.ode.riccati.construct_d_case_4",
    &[pos("ser", Ty::Any), pos("N", Ty::Any)],
    Ty::Any,
    construct_d_case_4,
);

pub static CONSTRUCT_D_CASE_5: Op = Op::function(
    "construct_d_case_5",
    "sympy.solvers.ode.riccati.construct_d_case_5",
    &[pos("ser", Ty::Any)],
    Ty::Any,
    construct_d_case_5,
);

pub static CONSTRUCT_D_CASE_6: Op = Op::function(
    "construct_d_case_6",
    "sympy.solvers.ode.riccati.construct_d_case_6",
    &[pos("num", Ty::Any), pos("den", Ty::Any), pos("x", Ty::Any)],
    Ty::Any,
    construct_d_case_6,
);

pub static INVERSE_TRANSFORM_POLY: Op = Op::function(
    "inverse_transform_poly",
    "sympy.solvers.ode.riccati.inverse_transform_poly",
    &[pos("num", Ty::Any), pos("den", Ty::Any), pos("x", Ty::Any)],
    Ty::Any,
    inverse_transform_poly,
);

pub static LIMIT_AT_INF: Op = Op::function(
    "limit_at_inf",
    "sympy.solvers.ode.riccati.limit_at_inf",
    &[pos("num", Ty::Any), pos("den", Ty::Any), pos("x", Ty::Any)],
    Ty::Any,
    limit_at_inf,
);

pub static RATIONAL_LAURENT_SERIES: Op = Op::function(
    "rational_laurent_series",
    "sympy.solvers.ode.riccati.rational_laurent_series",
    &[
        pos("num", Ty::Any),
        pos("den", Ty::Any),
        pos("x", Ty::Any),
        pos("r", Ty::Any),
        pos("m", Ty::Any),
        pos("n", Ty::Any),
    ],
    Ty::Any,
    rational_laurent_series,
);

pub static RICCATI_INVERSE_NORMAL: Op = Op::function(
    "riccati_inverse_normal",
    "sympy.solvers.ode.riccati.riccati_inverse_normal",
    &[
        pos("y", Ty::Any),
        pos("x", Ty::Any),
        pos("b1", Ty::Any),
        pos("b2", Ty::Any),
        opt("bp", Ty::Any, Lit::None),
    ],
    Ty::Any,
    riccati_inverse_normal,
);

pub static RICCATI_NORMAL: Op = Op::function(
    "riccati_normal",
    "sympy.solvers.ode.riccati.riccati_normal",
    &[
        pos("w", Ty::Any),
        pos("x", Ty::Any),
        pos("b1", Ty::Any),
        pos("b2", Ty::Any),
    ],
    Ty::Any,
    riccati_normal,
);

pub static SOLVE_RICCATI: Op = Op::function(
    "solve_riccati",
    "sympy.solvers.ode.riccati.solve_riccati",
    &[
        pos("fx", Ty::Any),
        pos("x", Ty::Any),
        pos("b0", Ty::Any),
        pos("b1", Ty::Any),
        pos("b2", Ty::Any),
        opt("gensol", Ty::Any, Lit::Bool(false)),
    ],
    Ty::Any,
    solve_riccati,
);

pub static VAL_AT_INF: Op = Op::function(
    "val_at_inf",
    "sympy.solvers.ode.riccati.val_at_inf",
    &[pos("num", Ty::Any), pos("den", Ty::Any), pos("x", Ty::Any)],
    Ty::Any,
    val_at_inf,
);

pub static FACTOR_SYSTEM: Op = Op::function(
    "factor_system",
    "sympy.solvers.polysys.factor_system",
    &[
        pos("eqs", Ty::Any),
        opt("gens", Ty::Any, Lit::EmptyTuple),
        varkw("kwargs"),
    ],
    Ty::Any,
    factor_system,
);

pub static FACTOR_SYSTEM_BOOL: Op = Op::function(
    "factor_system_bool",
    "sympy.solvers.polysys.factor_system_bool",
    &[
        pos("eqs", Ty::Any),
        opt("gens", Ty::Any, Lit::EmptyTuple),
        varkw("kwargs"),
    ],
    Ty::Any,
    factor_system_bool,
);

pub static FACTOR_SYSTEM_COND: Op = Op::function(
    "factor_system_cond",
    "sympy.solvers.polysys.factor_system_cond",
    &[
        pos("eqs", Ty::Any),
        opt("gens", Ty::Any, Lit::EmptyTuple),
        varkw("kwargs"),
    ],
    Ty::Any,
    factor_system_cond,
);

pub static FACTOR_SYSTEM_POLY: Op = Op::function(
    "factor_system_poly",
    "sympy.solvers.polysys.factor_system_poly",
    &[pos("polys", Ty::Any)],
    Ty::Any,
    factor_system_poly,
);

pub static SOLVE_POLY_SYSTEM: Op = Op::function(
    "solve_poly_system",
    "sympy.solvers.polysys.solve_poly_system",
    &[
        pos("seq", Ty::Any),
        varargs("gens", Ty::Any),
        kwonly("strict", Ty::Any, Lit::Bool(false)),
        varkw("args"),
    ],
    Ty::Any,
    solve_poly_system,
);

pub static SOLVE_TRIANGULATED: Op = Op::function(
    "solve_triangulated",
    "sympy.solvers.polysys.solve_triangulated",
    &[
        pos("polys", Ty::Any),
        varargs("gens", Ty::Any),
        varkw("args"),
    ],
    Ty::Any,
    solve_triangulated,
);

pub static CONSTRUCT_C_CASE_3: Op = Op::function(
    "construct_c_case_3",
    "sympy.solvers.ode.riccati.construct_c_case_3",
    &[],
    Ty::Any,
    |_ctx, _a| Ok(Value::List(vec![Value::List(vec![Value::int(1)])])),
);
pub static CHECK_NECESSARY_CONDS: Op = Op::function(
    "check_necessary_conds",
    "sympy.solvers.ode.riccati.check_necessary_conds",
    &[pos("val_inf", Ty::Any), pos("muls", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let c = ctx.core;
        let val = e(ctx, a, 0)?;
        let ge = |x: &Expr, y: i64| -> Result<bool> {
            ctx.host.truthy(&Value::Expr(c.relational(
                bela_core::Compound::GreaterThan,
                x,
                &c.integer(y),
            )?))
        };
        let even = |x: &Expr| -> bela_core::Result<bool> {
            Ok(c.func(bela_core::Func::Mod, &[x.clone(), c.integer(2)])?
                .is_zero())
        };
        // `(val_inf >= 2 or (val_inf <= 0 and val_inf % 2 == 0)) and all(...)`
        // with Python's `or`/`and`, which return an operand: SymPy's
        // `false` for a SymPy number, a `bool` for a Python one.
        let raw = a.value(0);
        let python_number = matches!(raw, Value::Int(_) | Value::Float(_) | Value::Bool(_));
        let compare = |kind, bound: i64| -> Result<(Value, bool)> {
            let r = c.relational(kind, &val, &c.integer(bound))?;
            let truth = ctx.host.truthy(&Value::Expr(r.clone()))?;
            Ok(if python_number {
                (Value::Bool(truth), truth)
            } else {
                (Value::Expr(r), truth)
            })
        };
        let (first, truth) = compare(bela_core::Compound::GreaterThan, 2)?;
        let (left, truth) = if truth {
            (first, true)
        } else {
            let (second, truth) = compare(bela_core::Compound::LessThan, 0)?;
            if truth {
                let e = even(&val)?;
                (Value::Bool(e), e)
            } else {
                (second, false)
            }
        };
        if !truth {
            return Ok(left);
        }
        for mul in items(ctx, &a.value(1))? {
            let mul = ctx.sympify_expr(&mul)?;
            if !mul.is_one() && !(even(&mul)? && ge(&mul, 2)?) {
                return Ok(Value::Bool(false));
            }
        }
        Ok(Value::Bool(true))
    },
);
fn riccati_match_entry(ctx: &Ctx<'_>, a: &Args, reduce: bool) -> Result<Value> {
    let eq = e(ctx, a, 0)?;
    let f = ctx
        .host
        .function_reference(&a.value(1))?
        .ok_or_else(|| Error::Type("expected a function class".into()))?;
    let bela_core::raw::FunctionRef::Head(f) = f else {
        return Err(Error::Type("expected an undefined function".into()).into());
    };
    let x = e(ctx, a, 2)?;
    ctx.detached(|| -> Result<Value> {
        if reduce {
            Ok(rc::riccati_reduced(ctx.core, &eq, &f, &x)?.map_or(Value::Bool(false), Value::Expr))
        } else {
            Ok(match rc::match_riccati(ctx.core, &eq, &f, &x)? {
                Some(v) => Value::Tuple(vec![Value::Bool(true), list(v.into_iter().collect())]),
                None => Value::Tuple(vec![Value::Bool(false), Value::List(vec![])]),
            })
        }
    })
}
macro_rules! riccati_match_shape {
    ($id:ident, $name:literal, $reduce:literal) => {
        pub static $id: Op = Op::function(
            $name,
            concat!("sympy.solvers.ode.riccati.", $name),
            &[pos("eq", Ty::Any), pos("f", Ty::Any), pos("x", Ty::Any)],
            Ty::Any,
            |ctx, a| riccati_match_entry(ctx, a, $reduce),
        );
    };
}
riccati_match_shape!(MATCH_RICCATI, "match_riccati", false);
riccati_match_shape!(RICCATI_REDUCED, "riccati_reduced", true);

fn compute_m_ybar(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let choices = items(ctx, &a.value(2))?
        .iter()
        .map(|row| es(ctx, row))
        .collect::<Result<Vec<_>>>()?;
    let (m, y) = rc::compute_m_ybar(
        ctx.core,
        &e(ctx, a, 0)?,
        &es(ctx, &a.value(1))?,
        &choices,
        a.int(ctx, 3)?,
    )?;
    Ok(Value::Tuple(vec![Value::Expr(m), Value::Expr(y)]))
}
fn linsolve_dict(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let op = &super::linsolve::LINSOLVE;
    let bound = crate::bind(
        op,
        vec![a.value(0), a.value(1)],
        std::iter::empty::<(&str, Value)>(),
    )?;
    let result = op.run(ctx, &bound)?;
    if matches!(&result, Value::Expr(e) if matches!(e.node(), bela_core::Node::Compound(bela_core::Compound::EmptySet, _)))
        || !ctx.truthy(&result)?
    {
        return Ok(Value::Dict(vec![]));
    }
    let solutions = items(ctx, &result)?;
    let Some(first) = solutions.first() else {
        return Ok(Value::Dict(vec![]));
    };
    let keys = items(ctx, &a.value(1))?;
    let values = items(ctx, first)?;
    Ok(Value::Dict(keys.into_iter().zip(values).collect()))
}
fn remove_redundant_sols(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(
        rc::remove_redundant_sols(ctx.core, &e(ctx, a, 0)?, &e(ctx, a, 1)?, &e(ctx, a, 2)?)?
            .map(Value::Expr)
            .unwrap_or(Value::None),
    )
}
pub static COMPUTE_M_YBAR: Op = Op::function(
    "compute_m_ybar",
    "sympy.solvers.ode.riccati.compute_m_ybar",
    &[
        pos("x", Ty::Expr),
        pos("poles", Ty::Any),
        pos("choice", Ty::Any),
        pos("N", Ty::Any),
    ],
    Ty::Any,
    compute_m_ybar,
);
pub static LINSOLVE_DICT: Op = Op::function(
    "linsolve_dict",
    "sympy.solvers.ode.riccati.linsolve_dict",
    &[pos("eq", Ty::Any), pos("syms", Ty::Any)],
    Ty::Any,
    linsolve_dict,
);
pub static REMOVE_REDUNDANT_SOLS: Op = Op::function(
    "remove_redundant_sols",
    "sympy.solvers.ode.riccati.remove_redundant_sols",
    &[
        pos("sol1", Ty::Any),
        pos("sol2", Ty::Any),
        pos("x", Ty::Expr),
    ],
    Ty::Any,
    remove_redundant_sols,
);

pub static GET_GEN_SOL_FROM_PART_SOL: Op = Op::function(
    "get_gen_sol_from_part_sol",
    "sympy.solvers.ode.riccati.get_gen_sol_from_part_sol",
    &[
        pos("part_sols", Ty::Any),
        pos("a", Ty::Expr),
        pos("x", Ty::Expr),
    ],
    Ty::Any,
    |ctx, a| {
        let raw = items(ctx, &a.value(0))?;
        if raw.is_empty() {
            return Ok(Value::List(vec![]));
        }
        let part = raw
            .iter()
            .take(3)
            .map(|v| ctx.sympify_expr(v))
            .collect::<Result<Vec<_>>>()?;
        // SymPy never inspects these arguments in the larger branches.
        let coefficient = if part.len() == 1 {
            e(ctx, a, 1)?
        } else {
            ctx.core.zero()
        };
        let x = if part.len() <= 2 {
            e(ctx, a, 2)?
        } else {
            ctx.core.zero()
        };
        let r = rc::get_gen_sol_from_part_sol(ctx.core, &part, &coefficient, &x)?;
        // One solution with `a == 0 or z == 0` is `y1` as given (a Python
        // int stays an int).
        if part.len() == 1 && r.as_ref() == Some(&part[0]) {
            return Ok(raw[0].clone());
        }
        Ok(r.map(Value::Expr).unwrap_or(Value::List(vec![])))
    },
);

macro_rules! linear_program_shape {
    ($id:ident, $name:literal, $mode:literal) => {
        pub static $id: Op = Op::function(
            $name,
            concat!("sympy.solvers.simplex.", $name),
            &[pos("f", Ty::Expr), pos("constr", Ty::Any)],
            Ty::Any,
            |ctx, a| {
                let f = e(ctx, a, 0)?;
                let constraints = es(ctx, &a.value(1))?;
                // `_lp`'s `linear_eq_to_matrix` raises NonlinearError.
                let (optimum, point) = ctx
                    .detached(|| ctx.core.lp($mode, &f, &constraints))
                    .map_err(|e| match e {
                        bela_core::Error::InvalidArgument(m)
                            if m.trim_start_matches('\n').starts_with("nonlinear") =>
                        {
                            bela_core::Error::InvalidArgument(format!(
                                "{}{m}",
                                bela_solvers::NONLINEAR_ERROR
                            ))
                        }
                        e => e,
                    })?;
                Ok(Value::Tuple(vec![
                    Value::Expr(optimum),
                    Value::Dict(
                        point
                            .into_iter()
                            .map(|(k, v)| (Value::Expr(k), Value::Expr(v)))
                            .collect(),
                    ),
                ]))
            },
        );
    };
}
linear_program_shape!(LPMIN, "lpmin", "min");
linear_program_shape!(LPMAX, "lpmax", "max");

pub static BIVARIATE_TYPE: Op = Op::function(
    "bivariate_type",
    "sympy.solvers.bivariate.bivariate_type",
    &[
        pos("f", Ty::Any),
        pos("x", Ty::Any),
        pos("y", Ty::Any),
        kwonly("first", Ty::Any, Lit::Bool(true)),
    ],
    Ty::Any,
    |ctx, a| {
        let first = a.truthy(ctx, 3)?;
        let polynomial = ctx.poly_of(&a.value(0))?;
        if !first && polynomial.is_none() && !matches!(a.value(0), Value::Expr(_)) {
            return Err(Error::Attribute(format!(
                "'{}' object has no attribute 'as_expr'",
                ctx.host.type_name(&a.value(0))
            ))
            .into());
        }
        let is_poly = polynomial.is_some();
        let f = match polynomial {
            Some((p, _)) => ctx.core.poly_as_expr(&p),
            None => e(ctx, a, 0)?,
        };
        let (x, y) = (e(ctx, a, 1)?, e(ctx, a, 2)?);
        Ok(
            match ctx.detached(|| ctx.core.bivariate_type_mode_pub(&f, &x, &y, first, is_poly))? {
                Some((g, p, u)) => {
                    Value::Tuple(vec![Value::Expr(g), Value::Expr(p), Value::Expr(u)])
                }
                None => Value::None,
            },
        )
    },
);
