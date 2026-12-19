//! Rational differential equations over a shared differential tower.
use super::risch_algorithms::{optional_expr, pair, poly};
use super::risch_tower::run;
use crate::op::{Lit, Ty, opt, pos};
use crate::{Args, Ctx, Op, Result, Value};
use bela_integrals::rde as D;
#[allow(unused_imports)]
use bela_native_polys::ValueExt as _;
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_polytools::poly::Poly;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

fn seq(ctx: &Ctx<'_>, v: &Value) -> Result<Vec<Value>> {
    match v {
        Value::List(xs) | Value::Tuple(xs) => Ok(xs.clone()),
        _ => ctx.host.iter_items(v, false)?.ok_or_else(|| {
            bela_core::Error::Type(format!(
                "'{}' object is not iterable",
                ctx.host.type_name(v)
            ))
            .into()
        }),
    }
}
fn polys(ctx: &Ctx<'_>, v: &Value) -> Result<Vec<Poly>> {
    seq(ctx, v)?
        .iter()
        .map(|p| super::risch::poly(ctx, p, "rep"))
        .collect()
}
fn weak_normalizer(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (p, d, z) = (
        poly(ctx, a, 0)?,
        poly(ctx, a, 1)?,
        optional_expr(ctx, a, 3)?,
    );
    let (q, f) = run(ctx, &a.value(2), |de| {
        D::normal::weak_normalizer(ctx.core, &p, &d, de, z.as_ref())
    })?;
    Ok(Value::Tuple(vec![Value::poly(q, false), pair(f)]))
}
fn normal_denom(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (fa, fd, ga, gd) = (
        poly(ctx, a, 0)?,
        poly(ctx, a, 1)?,
        poly(ctx, a, 2)?,
        poly(ctx, a, 3)?,
    );
    let (p, b, c, h) = run(ctx, &a.value(4), |de| {
        D::normal::normal_denom(ctx.core, &fa, &fd, &ga, &gd, de)
    })?;
    Ok(Value::Tuple(vec![
        Value::poly(p, false),
        pair(b),
        pair(c),
        Value::poly(h, false),
    ]))
}
fn special_denom(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (p, ba, bd, ca, cd) = (
        poly(ctx, a, 0)?,
        poly(ctx, a, 1)?,
        poly(ctx, a, 2)?,
        poly(ctx, a, 3)?,
        poly(ctx, a, 4)?,
    );
    let case = ctx
        .string_value(&a.value(6))
        .ok_or_else(|| bela_core::Error::Type("case must be a string".into()))?;
    let (p, b, c, h) = run(ctx, &a.value(5), |de| {
        D::special::special_denom(ctx.core, &p, &ba, &bd, &ca, &cd, de, Some(&case))
    })?;
    Ok(Value::Tuple(vec![
        Value::poly(p, false),
        Value::poly(b, false),
        Value::poly(c, false),
        Value::poly(h, false),
    ]))
}
fn bound_degree(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (p, b) = (poly(ctx, a, 0)?, poly(ctx, a, 1)?);
    let parametric = a.truthy(ctx, 5)?;
    let cq = if parametric {
        polys(ctx, &a.value(2))?
    } else {
        vec![poly(ctx, a, 2)?]
    };
    let case = ctx
        .string_value(&a.value(4))
        .ok_or_else(|| bela_core::Error::Type("case must be a string".into()))?;
    let (value, literal) = run(ctx, &a.value(3), |de| {
        D::bound::bound_degree_with_kind(ctx.core, &p, &b, &cq, de, Some(&case), parametric)
    })?;
    Ok(if literal {
        match value.as_number() {
            Some(bela_core::number::Number::Integer(i)) => Value::Int(i.clone()),
            _ => unreachable!("literal degree bound"),
        }
    } else {
        Value::Expr(value)
    })
}
fn spde(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (p, b, c, n) = (
        poly(ctx, a, 0)?,
        poly(ctx, a, 1)?,
        poly(ctx, a, 2)?,
        ctx.sympify_expr(&a.value(3))?,
    );
    let (b, c, m, al, be) = run(ctx, &a.value(4), |de| {
        D::spde::spde(ctx.core, &p, &b, &c, &n, de)
    })?;
    // SymPy returns the literal `0` when c vanishes, and otherwise `n`
    // reduced by integer degrees, an `int` exactly when `n` was one.
    let m = match m.as_number() {
        Some(bela_core::number::Number::Integer(i))
            if ctx.core.poly_is_zero(&c) || matches!(a.value(3), Value::Int(_)) =>
        {
            Value::Int(i.clone())
        }
        _ => Value::Expr(m),
    };
    Ok(Value::Tuple(vec![
        Value::poly(b, false),
        Value::poly(c, false),
        m,
        Value::poly(al, false),
        Value::poly(be, false),
    ]))
}
macro_rules! polynomial_solution {
    ($name:ident,$module:ident,$kernel:ident) => {
        fn $name(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
            let (b, c, n) = (
                poly(ctx, a, 0)?,
                poly(ctx, a, 1)?,
                ctx.sympify_expr(&a.value(2))?,
            );
            Ok(Value::poly(
                run(ctx, &a.value(3), |de| {
                    D::$module::$kernel(ctx.core, &b, &c, &n, de)
                })?,
                false,
            ))
        }
    };
}
polynomial_solution!(solve_poly_rde, solve, solve_poly_rde);
polynomial_solution!(no_cancel_b_large, nocancel, no_cancel_b_large);
polynomial_solution!(cancel_primitive, cancel, cancel_primitive);
polynomial_solution!(cancel_exp, cancel, cancel_exp);
fn no_cancel_b_small(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (b, c, n) = (
        poly(ctx, a, 0)?,
        poly(ctx, a, 1)?,
        ctx.sympify_expr(&a.value(2))?,
    );
    Ok(
        match run(ctx, &a.value(3), |de| {
            D::nocancel::no_cancel_b_small(ctx.core, &b, &c, &n, de)
        })? {
            D::nocancel::Small::Done(q) => Value::poly(q, false),
            D::nocancel::Small::Reduce(h, b, c) => Value::Tuple(vec![
                Value::poly(h, false),
                b.map_or(Value::None, |p| Value::poly(p, false)),
                c.map_or(Value::None, |p| Value::poly(p, false)),
            ]),
        },
    )
}
fn no_cancel_equal(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (b, c, n) = (
        poly(ctx, a, 0)?,
        poly(ctx, a, 1)?,
        ctx.sympify_expr(&a.value(2))?,
    );
    Ok(
        match run(ctx, &a.value(3), |de| {
            D::nocancel::no_cancel_equal(ctx.core, &b, &c, &n, de)
        })? {
            D::nocancel::Equal::Done(q) => Value::poly(q, false),
            D::nocancel::Equal::Reduce(h, m, c) => Value::Tuple(vec![
                Value::poly(h, false),
                Value::Expr(ctx.core.integer(m)),
                Value::poly(c, false),
            ]),
        },
    )
}
fn risch_de(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (fa, fd, ga, gd) = (
        poly(ctx, a, 0)?,
        poly(ctx, a, 1)?,
        poly(ctx, a, 2)?,
        poly(ctx, a, 3)?,
    );
    Ok(pair(run(ctx, &a.value(4), |de| {
        D::risch_de(ctx.core, &fa, &fd, &ga, &gd, de)
    })?))
}

pub static WEAK_NORMALIZER: Op = Op::function(
    "rde.weak_normalizer",
    "sympy.integrals.rde.weak_normalizer",
    &[
        pos("a", Ty::Any),
        pos("d", Ty::Any),
        pos("DE", Ty::Any),
        opt("z", Ty::Any, Lit::None),
    ],
    Ty::Any,
    weak_normalizer,
);

pub static NORMAL_DENOM: Op = Op::function(
    "rde.normal_denom",
    "sympy.integrals.rde.normal_denom",
    &[
        pos("fa", Ty::Any),
        pos("fd", Ty::Any),
        pos("ga", Ty::Any),
        pos("gd", Ty::Any),
        pos("DE", Ty::Any),
    ],
    Ty::Any,
    normal_denom,
);

pub static SPECIAL_DENOM: Op = Op::function(
    "rde.special_denom",
    "sympy.integrals.rde.special_denom",
    &[
        pos("a", Ty::Any),
        pos("ba", Ty::Any),
        pos("bd", Ty::Any),
        pos("ca", Ty::Any),
        pos("cd", Ty::Any),
        pos("DE", Ty::Any),
        opt("case", Ty::Any, Lit::Str("auto")),
    ],
    Ty::Any,
    special_denom,
);

pub static BOUND_DEGREE: Op = Op::function(
    "rde.bound_degree",
    "sympy.integrals.rde.bound_degree",
    &[
        pos("a", Ty::Any),
        pos("b", Ty::Any),
        pos("cQ", Ty::Any),
        pos("DE", Ty::Any),
        opt("case", Ty::Any, Lit::Str("auto")),
        opt("parametric", Ty::Truthy, Lit::Bool(false)),
    ],
    Ty::Any,
    bound_degree,
);

pub static SPDE: Op = Op::function(
    "rde.spde",
    "sympy.integrals.rde.spde",
    &[
        pos("a", Ty::Any),
        pos("b", Ty::Any),
        pos("c", Ty::Any),
        pos("n", Ty::Int),
        pos("DE", Ty::Any),
    ],
    Ty::Any,
    spde,
);

pub static NO_CANCEL_B_LARGE: Op = Op::function(
    "rde.no_cancel_b_large",
    "sympy.integrals.rde.no_cancel_b_large",
    &[
        pos("b", Ty::Any),
        pos("c", Ty::Any),
        pos("n", Ty::Int),
        pos("DE", Ty::Any),
    ],
    Ty::Any,
    no_cancel_b_large,
);

pub static NO_CANCEL_B_SMALL: Op = Op::function(
    "rde.no_cancel_b_small",
    "sympy.integrals.rde.no_cancel_b_small",
    &[
        pos("b", Ty::Any),
        pos("c", Ty::Any),
        pos("n", Ty::Int),
        pos("DE", Ty::Any),
    ],
    Ty::Any,
    no_cancel_b_small,
);

pub static NO_CANCEL_EQUAL: Op = Op::function(
    "rde.no_cancel_equal",
    "sympy.integrals.rde.no_cancel_equal",
    &[
        pos("b", Ty::Any),
        pos("c", Ty::Any),
        pos("n", Ty::Int),
        pos("DE", Ty::Any),
    ],
    Ty::Any,
    no_cancel_equal,
);

pub static CANCEL_PRIMITIVE: Op = Op::function(
    "rde.cancel_primitive",
    "sympy.integrals.rde.cancel_primitive",
    &[
        pos("b", Ty::Any),
        pos("c", Ty::Any),
        pos("n", Ty::Int),
        pos("DE", Ty::Any),
    ],
    Ty::Any,
    cancel_primitive,
);

pub static CANCEL_EXP: Op = Op::function(
    "rde.cancel_exp",
    "sympy.integrals.rde.cancel_exp",
    &[
        pos("b", Ty::Any),
        pos("c", Ty::Any),
        pos("n", Ty::Int),
        pos("DE", Ty::Any),
    ],
    Ty::Any,
    cancel_exp,
);

pub static SOLVE_POLY_RDE: Op = Op::function(
    "rde.solve_poly_rde",
    "sympy.integrals.rde.solve_poly_rde",
    &[
        pos("b", Ty::Any),
        pos("cQ", Ty::Any),
        pos("n", Ty::Int),
        pos("DE", Ty::Any),
        opt("parametric", Ty::Truthy, Lit::Bool(false)),
    ],
    Ty::Any,
    solve_poly_rde,
);

pub static RISCHDE: Op = Op::function(
    "rde.rischDE",
    "sympy.integrals.rde.rischDE",
    &[
        pos("fa", Ty::Any),
        pos("fd", Ty::Any),
        pos("ga", Ty::Any),
        pos("gd", Ty::Any),
        pos("DE", Ty::Any),
    ],
    Ty::Any,
    risch_de,
);
