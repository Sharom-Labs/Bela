//! Parametric differential equations over portable towers and polynomial matrices.
use super::risch_values::{matrix, matrix_value};
use crate::op::{Lit, Ty, opt, pos};
use crate::{Args, Ctx, Op, Result, Value};
use bela_core::{Error, Expr};
use bela_integrals::prde as Q;
#[allow(unused_imports)]
use bela_native_polys::ValueExt as _;
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_polytools::poly::Poly;
use bela_polytools::polymatrix::PolyMatrix;

/// Internal result packaging; each leaf already belongs to the shared model.
enum Val {
    P(Poly),
    E(Expr),
    I(i64),
    Z(bela_core::number::Integer),
    None,
    M(PolyMatrix),
    T(Vec<Val>),
    L(Vec<Val>),
}
impl Val {
    fn into_value(self, core: &bela_core::Context) -> Result<Value> {
        Ok(match self {
            Self::P(p) => Value::poly(p, false),
            Self::E(e) => Value::Expr(e),
            Self::I(i) => Value::int(i),
            Self::Z(i) => Value::Int(i),
            Self::None => Value::None,
            Self::M(m) => matrix_value(core, m),
            Self::T(v) => Value::Tuple(
                v.into_iter()
                    .map(|v| v.into_value(core))
                    .collect::<Result<_>>()?,
            ),
            Self::L(v) => Value::List(
                v.into_iter()
                    .map(|v| v.into_value(core))
                    .collect::<Result<_>>()?,
            ),
        })
    }
}
fn run<T: Send>(
    ctx: &Ctx<'_>,
    value: &Value,
    f: impl FnOnce(&mut bela_integrals::risch::DiffExt) -> bela_integrals::risch::RResult<T> + Send,
    out: impl FnOnce(T) -> Val,
) -> Result<Value> {
    out(super::risch_tower::run(ctx, value, f)?).into_value(ctx.core)
}
fn sequence(ctx: &Ctx<'_>, v: &Value) -> Result<Vec<Value>> {
    match v {
        Value::List(xs) | Value::Tuple(xs) => Ok(xs.clone()),
        _ => ctx
            .host
            .iter_items(v, false)?
            .ok_or_else(|| Error::Type("expected an iterable".into()).into()),
    }
}
fn poly(ctx: &Ctx<'_>, v: &Value) -> Result<Poly> {
    super::risch::poly(ctx, v, "rep")
}
fn poly_list(ctx: &Ctx<'_>, v: &Value) -> Result<Vec<Poly>> {
    sequence(ctx, v)?.iter().map(|p| poly(ctx, p)).collect()
}
fn frac_list(ctx: &Ctx<'_>, v: &Value) -> Result<Vec<(Poly, Poly)>> {
    sequence(ctx, v)?
        .into_iter()
        .map(|v| {
            let parts = sequence(ctx, &v)?;
            if parts.len() != 2 {
                return Err(Error::InvalidArgument("expected a polynomial pair".into()).into());
            }
            Ok((poly(ctx, &parts[0])?, poly(ctx, &parts[1])?))
        })
        .collect()
}
fn frac((a, d): (Poly, Poly)) -> Val {
    Val::T(vec![Val::P(a), Val::P(d)])
}
fn polys(xs: Vec<Poly>) -> Val {
    Val::L(xs.into_iter().map(Val::P).collect())
}
fn fracs(v: Vec<(Poly, Poly)>) -> Val {
    Val::L(v.into_iter().map(frac).collect())
}
fn expr_pairs(v: Vec<(Expr, Expr)>) -> Val {
    Val::L(
        v.into_iter()
            .map(|(a, b)| Val::T(vec![Val::E(a), Val::E(b)]))
            .collect(),
    )
}
fn h_and_matrix((h, m): (Vec<Poly>, PolyMatrix)) -> Val {
    Val::T(vec![polys(h), Val::M(m)])
}
fn triple(r: Option<Q::logderiv::ParametricLogDerivative>) -> Val {
    use Q::logderiv::ParametricLogDerivative;
    match r {
        None => Val::None,
        Some(ParametricLogDerivative::General(a, b, c)) => {
            Val::T(vec![Val::E(a), Val::E(b), Val::E(c)])
        }
        Some(ParametricLogDerivative::Rational(a, b, c)) => {
            Val::T(vec![Val::Z(a), Val::Z(b), Val::P(c)])
        }
    }
}

fn prde_normal_denom(ctx: &Ctx<'_>, args: &Args) -> Result<Value> {
    let (fa, fd, g) = (
        poly(ctx, &args.value(0))?,
        poly(ctx, &args.value(1))?,
        frac_list(ctx, &args.value(2))?,
    );
    let c = ctx.core;
    run(
        ctx,
        &args.value(3),
        |de| Q::denom::prde_normal_denom(c, &fa, &fd, &g, de),
        |(a, b, g, h)| Val::T(vec![Val::P(a), frac(b), fracs(g), Val::P(h)]),
    )
}

pub static PRDE_NORMAL_DENOM: Op = Op::function(
    "prde.prde_normal_denom",
    "sympy.integrals.prde.prde_normal_denom",
    &[
        pos("fa", Ty::Any),
        pos("fd", Ty::Any),
        pos("G", Ty::Any),
        pos("DE", Ty::Any),
    ],
    Ty::Any,
    prde_normal_denom,
);

fn prde_special_denom(ctx: &Ctx<'_>, args: &Args) -> Result<Value> {
    let (a, ba, bd, g) = (
        poly(ctx, &args.value(0))?,
        poly(ctx, &args.value(1))?,
        poly(ctx, &args.value(2))?,
        frac_list(ctx, &args.value(3))?,
    );
    let c = ctx.core;
    let case = ctx
        .string_value(&args.value(5))
        .ok_or_else(|| Error::Type("case must be a string".into()))?;
    run(
        ctx,
        &args.value(4),
        |de| Q::denom::prde_special_denom(c, &a, &ba, &bd, &g, de, Some(&case)),
        |(a, b, g, h)| Val::T(vec![Val::P(a), Val::P(b), fracs(g), Val::P(h)]),
    )
}

pub static PRDE_SPECIAL_DENOM: Op = Op::function(
    "prde.prde_special_denom",
    "sympy.integrals.prde.prde_special_denom",
    &[
        pos("a", Ty::Any),
        pos("ba", Ty::Any),
        pos("bd", Ty::Any),
        pos("G", Ty::Any),
        pos("DE", Ty::Any),
        opt("case", Ty::Any, Lit::Str("auto")),
    ],
    Ty::Any,
    prde_special_denom,
);

fn prde_linear_constraints(ctx: &Ctx<'_>, args: &Args) -> Result<Value> {
    let (a, b, g) = (
        poly(ctx, &args.value(0))?,
        poly(ctx, &args.value(1))?,
        frac_list(ctx, &args.value(2))?,
    );
    let c = ctx.core;
    run(
        ctx,
        &args.value(3),
        |de| Q::constraints::prde_linear_constraints(c, &a, &b, &g, de),
        |(q, m)| Val::T(vec![Val::T(q.into_iter().map(Val::P).collect()), Val::M(m)]),
    )
}

pub static PRDE_LINEAR_CONSTRAINTS: Op = Op::function(
    "prde.prde_linear_constraints",
    "sympy.integrals.prde.prde_linear_constraints",
    &[
        pos("a", Ty::Any),
        pos("b", Ty::Any),
        pos("G", Ty::Any),
        pos("DE", Ty::Any),
    ],
    Ty::Any,
    prde_linear_constraints,
);

fn poly_linear_constraints(ctx: &Ctx<'_>, args: &Args) -> Result<Value> {
    let (p, d) = (poly_list(ctx, &args.value(0))?, poly(ctx, &args.value(1))?);
    let r = ctx.detached(|| Q::constraints::poly_linear_constraints(ctx.core, &p, &d))?;
    Val::T(vec![
        Val::T(r.0.into_iter().map(Val::P).collect()),
        Val::M(r.1),
    ])
    .into_value(ctx.core)
}

pub static POLY_LINEAR_CONSTRAINTS: Op = Op::function(
    "prde.poly_linear_constraints",
    "sympy.integrals.prde.poly_linear_constraints",
    &[pos("p", Ty::Any), pos("d", Ty::Any)],
    Ty::Any,
    poly_linear_constraints,
);

fn constant_system(ctx: &Ctx<'_>, args: &Args) -> Result<Value> {
    let (a, u) = (matrix(ctx, &args.value(0))?, matrix(ctx, &args.value(1))?);
    let c = ctx.core;
    run(
        ctx,
        &args.value(2),
        |de| Q::constraints::constant_system(c, &a, &u, de),
        |(a, u)| Val::T(vec![Val::M(a), Val::M(u)]),
    )
}

pub static CONSTANT_SYSTEM: Op = Op::function(
    "prde.constant_system",
    "sympy.integrals.prde.constant_system",
    &[pos("A", Ty::Any), pos("u", Ty::Any), pos("DE", Ty::Any)],
    Ty::Any,
    constant_system,
);

fn prde_spde(ctx: &Ctx<'_>, args: &Args) -> Result<Value> {
    let (a, b, q, n) = (
        poly(ctx, &args.value(0))?,
        poly(ctx, &args.value(1))?,
        poly_list(ctx, &args.value(2))?,
        ctx.sympify_expr(&args.value(3))?,
    );
    let c = ctx.core;
    run(
        ctx,
        &args.value(4),
        |de| Q::poly::prde_spde(c, &a, &b, &q, &n, de),
        |(a, b, qq, r, n1)| Val::T(vec![Val::P(a), Val::P(b), polys(qq), polys(r), Val::E(n1)]),
    )
}

pub static PRDE_SPDE: Op = Op::function(
    "prde.prde_spde",
    "sympy.integrals.prde.prde_spde",
    &[
        pos("a", Ty::Any),
        pos("b", Ty::Any),
        pos("Q", Ty::Any),
        pos("n", Ty::Int),
        pos("DE", Ty::Any),
    ],
    Ty::Any,
    prde_spde,
);

fn prde_no_cancel_b_large(ctx: &Ctx<'_>, args: &Args) -> Result<Value> {
    let (b, q, n) = (
        poly(ctx, &args.value(0))?,
        poly_list(ctx, &args.value(1))?,
        ctx.sympify_expr(&args.value(2))?,
    );
    let c = ctx.core;
    run(
        ctx,
        &args.value(3),
        |de| Q::poly::prde_no_cancel_b_large(c, &b, q, &n, de),
        h_and_matrix,
    )
}

pub static PRDE_NO_CANCEL_B_LARGE: Op = Op::function(
    "prde.prde_no_cancel_b_large",
    "sympy.integrals.prde.prde_no_cancel_b_large",
    &[
        pos("b", Ty::Any),
        pos("Q", Ty::Any),
        pos("n", Ty::Int),
        pos("DE", Ty::Any),
    ],
    Ty::Any,
    prde_no_cancel_b_large,
);

fn prde_no_cancel_b_small(ctx: &Ctx<'_>, args: &Args) -> Result<Value> {
    let (b, q, n) = (
        poly(ctx, &args.value(0))?,
        poly_list(ctx, &args.value(1))?,
        ctx.sympify_expr(&args.value(2))?,
    );
    let c = ctx.core;
    run(
        ctx,
        &args.value(3),
        |de| Q::poly::prde_no_cancel_b_small(c, &b, q, &n, de),
        h_and_matrix,
    )
}

pub static PRDE_NO_CANCEL_B_SMALL: Op = Op::function(
    "prde.prde_no_cancel_b_small",
    "sympy.integrals.prde.prde_no_cancel_b_small",
    &[
        pos("b", Ty::Any),
        pos("Q", Ty::Any),
        pos("n", Ty::Int),
        pos("DE", Ty::Any),
    ],
    Ty::Any,
    prde_no_cancel_b_small,
);

fn prde_cancel_liouvillian(ctx: &Ctx<'_>, args: &Args) -> Result<Value> {
    let (b, q, n) = (
        poly(ctx, &args.value(0))?,
        poly_list(ctx, &args.value(1))?,
        ctx.sympify_expr(&args.value(2))?,
    );
    let c = ctx.core;
    run(
        ctx,
        &args.value(3),
        |de| Q::poly::prde_cancel_liouvillian(c, &b, q, &n, de),
        h_and_matrix,
    )
}

pub static PRDE_CANCEL_LIOUVILLIAN: Op = Op::function(
    "prde.prde_cancel_liouvillian",
    "sympy.integrals.prde.prde_cancel_liouvillian",
    &[
        pos("b", Ty::Any),
        pos("Q", Ty::Any),
        pos("n", Ty::Int),
        pos("DE", Ty::Any),
    ],
    Ty::Any,
    prde_cancel_liouvillian,
);

fn param_poly_risch_de(ctx: &Ctx<'_>, args: &Args) -> Result<Value> {
    let (a, b, q, n) = (
        poly(ctx, &args.value(0))?,
        poly(ctx, &args.value(1))?,
        poly_list(ctx, &args.value(2))?,
        ctx.sympify_expr(&args.value(3))?,
    );
    let c = ctx.core;
    run(
        ctx,
        &args.value(4),
        |de| Q::poly::param_poly_risch_de(c, &a, &b, &q, &n, de),
        h_and_matrix,
    )
}

pub static PARAM_POLY_RISCHDE: Op = Op::function(
    "prde.param_poly_rischDE",
    "sympy.integrals.prde.param_poly_rischDE",
    &[
        pos("a", Ty::Any),
        pos("b", Ty::Any),
        pos("q", Ty::Any),
        pos("n", Ty::Int),
        pos("DE", Ty::Any),
    ],
    Ty::Any,
    param_poly_risch_de,
);

fn param_risch_de(ctx: &Ctx<'_>, args: &Args) -> Result<Value> {
    let (fa, fd, g) = (
        poly(ctx, &args.value(0))?,
        poly(ctx, &args.value(1))?,
        frac_list(ctx, &args.value(2))?,
    );
    let c = ctx.core;
    run(
        ctx,
        &args.value(3),
        |de| Q::param::param_risch_de(c, &fa, &fd, &g, de),
        |(h, m)| Val::T(vec![fracs(h), Val::M(m)]),
    )
}

pub static PARAM_RISCHDE: Op = Op::function(
    "prde.param_rischDE",
    "sympy.integrals.prde.param_rischDE",
    &[
        pos("fa", Ty::Any),
        pos("fd", Ty::Any),
        pos("G", Ty::Any),
        pos("DE", Ty::Any),
    ],
    Ty::Any,
    param_risch_de,
);

fn limited_integrate_reduce(ctx: &Ctx<'_>, args: &Args) -> Result<Value> {
    let (fa, fd, g) = (
        poly(ctx, &args.value(0))?,
        poly(ctx, &args.value(1))?,
        frac_list(ctx, &args.value(2))?,
    );
    let c = ctx.core;
    run(
        ctx,
        &args.value(3),
        |de| Q::limited::limited_integrate_reduce(c, &fa, &fd, &g, de),
        |(a, b, h, n, gg, v)| {
            Val::T(vec![
                Val::P(a),
                Val::P(b),
                Val::P(h),
                Val::I(n),
                frac(gg),
                fracs(v),
            ])
        },
    )
}

pub static LIMITED_INTEGRATE_REDUCE: Op = Op::function(
    "prde.limited_integrate_reduce",
    "sympy.integrals.prde.limited_integrate_reduce",
    &[
        pos("fa", Ty::Any),
        pos("fd", Ty::Any),
        pos("G", Ty::Any),
        pos("DE", Ty::Any),
    ],
    Ty::Any,
    limited_integrate_reduce,
);

fn limited_integrate(ctx: &Ctx<'_>, args: &Args) -> Result<Value> {
    let (fa, fd, g) = (
        poly(ctx, &args.value(0))?,
        poly(ctx, &args.value(1))?,
        frac_list(ctx, &args.value(2))?,
    );
    let c = ctx.core;
    run(
        ctx,
        &args.value(3),
        |de| Q::limited::limited_integrate(c, &fa, &fd, &g, de),
        |r| match r {
            None => Val::None,
            Some((y, cs)) => Val::T(vec![frac(y), polys(cs)]),
        },
    )
}

pub static LIMITED_INTEGRATE: Op = Op::function(
    "prde.limited_integrate",
    "sympy.integrals.prde.limited_integrate",
    &[
        pos("fa", Ty::Any),
        pos("fd", Ty::Any),
        pos("G", Ty::Any),
        pos("DE", Ty::Any),
    ],
    Ty::Any,
    limited_integrate,
);

fn parametric_log_deriv_heu(ctx: &Ctx<'_>, args: &Args) -> Result<Value> {
    let (fa, fd, wa, wd) = (
        poly(ctx, &args.value(0))?,
        poly(ctx, &args.value(1))?,
        poly(ctx, &args.value(2))?,
        poly(ctx, &args.value(3))?,
    );
    let c = ctx.core;
    run(
        ctx,
        &args.value(4),
        |de| Q::logderiv::parametric_log_deriv_heu(c, &fa, &fd, &wa, &wd, de),
        triple,
    )
}

pub static PARAMETRIC_LOG_DERIV_HEU: Op = Op::function(
    "prde.parametric_log_deriv_heu",
    "sympy.integrals.prde.parametric_log_deriv_heu",
    &[
        pos("fa", Ty::Any),
        pos("fd", Ty::Any),
        pos("wa", Ty::Any),
        pos("wd", Ty::Any),
        pos("DE", Ty::Any),
        opt("c1", Ty::Any, Lit::None),
    ],
    Ty::Any,
    parametric_log_deriv_heu,
);

fn is_deriv_k(ctx: &Ctx<'_>, args: &Args) -> Result<Value> {
    let (fa, fd) = (poly(ctx, &args.value(0))?, poly(ctx, &args.value(1))?);
    let c = ctx.core;
    run(
        ctx,
        &args.value(2),
        |de| Q::structure::is_deriv_k(c, &fa, &fd, de),
        |r| match r {
            None => Val::None,
            Some((ans, u, k)) => Val::T(vec![expr_pairs(ans), Val::E(u), Val::E(k)]),
        },
    )
}

pub static IS_DERIV_K: Op = Op::function(
    "prde.is_deriv_k",
    "sympy.integrals.prde.is_deriv_k",
    &[pos("fa", Ty::Any), pos("fd", Ty::Any), pos("DE", Ty::Any)],
    Ty::Any,
    is_deriv_k,
);

fn is_log_deriv_k_t_radical(ctx: &Ctx<'_>, args: &Args) -> Result<Value> {
    let df = args.truthy(ctx, 3)?;

    let (fa, fd) = (poly(ctx, &args.value(0))?, poly(ctx, &args.value(1))?);
    let c = ctx.core;
    run(
        ctx,
        &args.value(2),
        |de| Q::structure::is_log_deriv_k_t_radical(c, &fa, &fd, de, df),
        |r| match r {
            None => Val::None,
            Some((ans, u, n, k)) => Val::T(vec![expr_pairs(ans), Val::E(u), Val::E(n), Val::E(k)]),
        },
    )
}

pub static IS_LOG_DERIV_K_T_RADICAL: Op = Op::function(
    "prde.is_log_deriv_k_t_radical",
    "sympy.integrals.prde.is_log_deriv_k_t_radical",
    &[
        pos("fa", Ty::Any),
        pos("fd", Ty::Any),
        pos("DE", Ty::Any),
        opt("Df", Ty::Truthy, Lit::Bool(true)),
    ],
    Ty::Any,
    is_log_deriv_k_t_radical,
);

fn is_log_deriv_k_t_radical_in_field(ctx: &Ctx<'_>, args: &Args) -> Result<Value> {
    let (fa, fd) = (poly(ctx, &args.value(0))?, poly(ctx, &args.value(1))?);
    let z = super::risch_algorithms::optional_expr(ctx, args, 4)?;
    let c = ctx.core;
    let case = ctx
        .string_value(&args.value(3))
        .ok_or_else(|| Error::Type("case must be a string".into()))?;
    run(
        ctx,
        &args.value(2),
        |de| {
            Q::logderiv::is_log_deriv_k_t_radical_in_field(c, &fa, &fd, de, Some(&case), z.as_ref())
        },
        |r| match r {
            None => Val::None,
            Some((n, u)) => Val::T(vec![Val::E(n), Val::E(u)]),
        },
    )
}

pub static IS_LOG_DERIV_K_T_RADICAL_IN_FIELD: Op = Op::function(
    "prde.is_log_deriv_k_t_radical_in_field",
    "sympy.integrals.prde.is_log_deriv_k_t_radical_in_field",
    &[
        pos("fa", Ty::Any),
        pos("fd", Ty::Any),
        pos("DE", Ty::Any),
        opt("case", Ty::Any, Lit::Str("auto")),
        opt("z", Ty::Any, Lit::None),
    ],
    Ty::Any,
    is_log_deriv_k_t_radical_in_field,
);

pub static PARAMETRIC_LOG_DERIV: Op = Op::function(
    "prde.parametric_log_deriv",
    "sympy.integrals.prde.parametric_log_deriv",
    &[
        pos("fa", Ty::Any),
        pos("fd", Ty::Any),
        pos("wa", Ty::Any),
        pos("wd", Ty::Any),
        pos("DE", Ty::Any),
    ],
    Ty::Any,
    parametric_log_deriv_heu,
);
