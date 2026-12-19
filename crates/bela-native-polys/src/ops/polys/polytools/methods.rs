//! Methods of `sympy.polys.polytools.Poly` (installed on `Poly` and so
//! inherited by `PurePoly`): SymPy's method bodies, `f.rep` being the
//! engine's poly and `f.per` a poly of the receiver's class.
#[allow(unused_imports)]
use crate::ValueExt as _;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_polytools::prelude::OptionsConstructContext as _;
use bela_polytools::prelude::PolyApiArithmeticContext as _;
use bela_polytools::prelude::PolyApiDivisionContext as _;
use bela_polytools::prelude::PolyApiFactorizationContext as _;
use bela_polytools::prelude::PolyApiGcdContext as _;
use bela_polytools::prelude::PolyApiRepresentationContext as _;
use bela_polytools::prelude::PolyApiResultantsContext as _;
use bela_polytools::prelude::PolyApiTransformsContext as _;
use bela_polytools::prelude::PolyMoreContext as _;
use bela_polytools::prelude::PolytoolsAlgebraicContext as _;
use bela_polytools::prelude::PolytoolsDegreeContext as _;
use bela_polytools::prelude::PolytoolsFactorContext as _;
use bela_polytools::prelude::PolytoolsRootsContext as _;
use bela_polytools::prelude::PolytoolsSequencesContext as _;
use bela_polytools::prelude::RootsNumericalContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use bela_core::Error;
use bela_core::Expr;
use bela_core::Special;
use bela_polytools::options::PolyOpts;
use bela_polytools::poly::Poly;

use super::lead::terms;
use super::options::Order;
use crate::bind::Args;
use crate::context::Ctx;
use crate::error::{NativeError, Result};
use crate::op::{Kernel, Lit, Op, Param, Ty, opt, pos};
use crate::value::Value;

const fn method(
    name: &'static str,
    sympy: &'static str,
    params: &'static [Param],
    k: Kernel,
) -> Op {
    Op::method(name, sympy, "Poly", params, Ty::Any, k)
}

const SELF_F: &[Param] = &[pos("f", Ty::Any)];
const F_G: &[Param] = &[pos("f", Ty::Any), pos("g", Ty::Expr)];
const F_ORDER: &[Param] = &[pos("f", Ty::Any), opt("order", Ty::Any, Lit::None)];
const F_COEFF: &[Param] = &[pos("f", Ty::Any), pos("coeff", Ty::Expr)];
const F_G_AUTO: &[Param] = &[
    pos("f", Ty::Any),
    pos("g", Ty::Expr),
    opt("auto", Ty::Truthy, Lit::Bool(true)),
];

macro_rules! poly_method {
    ($stat:ident, $name:literal, $params:expr, $kernel:ident) => {
        pub static $stat: Op = method(
            concat!("Poly.", $name),
            concat!("sympy.polys.polytools.Poly.", $name),
            $params,
            $kernel,
        );
    };
}

poly_method!(TO_RING, "to_ring", SELF_F, to_ring);
poly_method!(TO_FIELD, "to_field", SELF_F, to_field);
poly_method!(TO_EXACT, "to_exact", SELF_F, to_exact);
poly_method!(SQR, "sqr", SELF_F, sqr);
poly_method!(ABS, "abs", SELF_F, abs);
poly_method!(NEG, "neg", SELF_F, neg);
poly_method!(SQF_PART, "sqf_part", SELF_F, sqf_part);
poly_method!(TC, "TC", SELF_F, tc);
poly_method!(MAX_NORM, "max_norm", SELF_F, max_norm);
poly_method!(L1_NORM, "l1_norm", SELF_F, l1_norm);
poly_method!(CONTENT, "content", SELF_F, content);
poly_method!(LC, "LC", F_ORDER, lc);
poly_method!(EC, "EC", F_ORDER, ec);
poly_method!(COEFFS, "coeffs", F_ORDER, coeffs);
poly_method!(MONOMS, "monoms", F_ORDER, monoms);
poly_method!(TERMS, "terms", F_ORDER, terms_m);
poly_method!(ALL_COEFFS, "all_coeffs", SELF_F, all_coeffs);
poly_method!(ALL_MONOMS, "all_monoms", SELF_F, all_monoms);
poly_method!(ALL_TERMS, "all_terms", SELF_F, all_terms);
poly_method!(LENGTH, "length", SELF_F, length);
poly_method!(
    DEGREE,
    "degree",
    &[pos("f", Ty::Any), opt("gen", Ty::Any, Lit::Int(0))],
    degree
);
poly_method!(DEGREE_LIST, "degree_list", SELF_F, degree_list);
poly_method!(TOTAL_DEGREE, "total_degree", SELF_F, total_degree);
poly_method!(
    HOMOGENEOUS_ORDER,
    "homogeneous_order",
    SELF_F,
    homogeneous_order
);
poly_method!(DEFLATE, "deflate", SELF_F, deflate);
poly_method!(TERMS_GCD, "terms_gcd", SELF_F, terms_gcd);
poly_method!(PRIMITIVE, "primitive", SELF_F, primitive);
poly_method!(
    MONIC,
    "monic",
    &[
        pos("self", Ty::Any),
        opt("auto", Ty::Truthy, Lit::Bool(true))
    ],
    monic
);
poly_method!(
    CLEAR_DENOMS,
    "clear_denoms",
    &[
        pos("self", Ty::Any),
        opt("convert", Ty::Truthy, Lit::Bool(false))
    ],
    clear_denoms
);
poly_method!(DISCRIMINANT, "discriminant", SELF_F, discriminant);
poly_method!(DECOMPOSE, "decompose", SELF_F, decompose);
poly_method!(GFF_LIST, "gff_list", SELF_F, gff_list);
poly_method!(SQF_NORM, "sqf_norm", SELF_F, sqf_norm);
poly_method!(FACTOR_LIST, "factor_list", SELF_F, factor_list);
poly_method!(
    SQF_LIST,
    "sqf_list",
    &[pos("f", Ty::Any), opt("all", Ty::Truthy, Lit::Bool(false))],
    sqf_list
);
poly_method!(
    SHIFT,
    "shift",
    &[pos("f", Ty::Any), pos("a", Ty::Expr)],
    shift
);
poly_method!(
    TRUNC,
    "trunc",
    &[pos("f", Ty::Any), pos("p", Ty::Expr)],
    trunc
);
poly_method!(
    REVERT,
    "revert",
    &[pos("f", Ty::Any), pos("n", Ty::Int)],
    revert
);
poly_method!(POW, "pow", &[pos("f", Ty::Any), pos("n", Ty::Int)], pow);
poly_method!(ADD_GROUND, "add_ground", F_COEFF, add_ground);
poly_method!(SUB_GROUND, "sub_ground", F_COEFF, sub_ground);
poly_method!(MUL_GROUND, "mul_ground", F_COEFF, mul_ground);
poly_method!(QUO_GROUND, "quo_ground", F_COEFF, quo_ground);
poly_method!(EXQUO_GROUND, "exquo_ground", F_COEFF, exquo_ground);
poly_method!(ADD, "add", F_G, add);
poly_method!(SUB, "sub", F_G, sub);
poly_method!(MUL, "mul", F_G, mul);
poly_method!(DIV, "div", F_G_AUTO, div);
poly_method!(REM, "rem", F_G_AUTO, rem);
poly_method!(QUO, "quo", F_G_AUTO, quo);
poly_method!(EXQUO, "exquo", F_G_AUTO, exquo);
poly_method!(PDIV, "pdiv", F_G, pdiv);
poly_method!(PREM, "prem", F_G, prem);
poly_method!(PQUO, "pquo", F_G, pquo);
poly_method!(PEXQUO, "pexquo", F_G, pexquo);
poly_method!(GCD, "gcd", F_G, gcd);
poly_method!(LCM, "lcm", F_G, lcm);
poly_method!(COFACTORS, "cofactors", F_G, cofactors);
poly_method!(GCDEX, "gcdex", F_G_AUTO, gcdex);
poly_method!(HALF_GCDEX, "half_gcdex", F_G_AUTO, half_gcdex);
poly_method!(INVERT, "invert", F_G_AUTO, invert);
poly_method!(SUBRESULTANTS, "subresultants", F_G, subresultants);
poly_method!(COMPOSE, "compose", F_G, compose);
poly_method!(
    RESULTANT,
    "resultant",
    &[
        pos("f", Ty::Any),
        pos("g", Ty::Expr),
        opt("includePRS", Ty::Truthy, Lit::Bool(false)),
    ],
    resultant
);
poly_method!(UNIFY, "unify", F_G, unify_m);
poly_method!(
    NROOTS,
    "nroots",
    &[
        pos("f", Ty::Any),
        opt("n", Ty::Int, Lit::Int(15)),
        opt("maxsteps", Ty::Int, Lit::Int(50)),
        opt("cleanup", Ty::Truthy, Lit::Bool(true)),
    ],
    nroots
);
poly_method!(GROUND_ROOTS, "ground_roots", SELF_F, ground_roots);
poly_method!(
    NTH_POWER_ROOTS_POLY,
    "nth_power_roots_poly",
    &[pos("f", Ty::Any), pos("n", Ty::Expr)],
    nth_power_roots_poly
);

/// The receiver: its poly and whether it is a `PurePoly`.
pub fn recv(ctx: &Ctx<'_>, a: &Args) -> Result<(Poly, bool)> {
    match ctx.poly_of(&a.value(0))? {
        Some(p) => Ok(p),
        None => Err(NativeError::Core(Error::Type(format!(
            "descriptor requires a 'Poly' object but received a '{}'",
            ctx.host.type_name(&a.value(0))
        )))),
    }
}

pub fn wrap(p: Poly, pure: bool) -> Value {
    Value::poly(p, pure)
}

fn unary(
    ctx: &Ctx<'_>,
    a: &Args,
    f: impl FnOnce(&Poly) -> bela_core::Result<Poly>,
) -> Result<Value> {
    let (p, pure) = recv(ctx, a)?;
    Ok(wrap(f(&p)?, pure))
}

fn to_ring(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    unary(ctx, a, |p| ctx.core.poly_to_ring(p))
}
fn to_field(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    unary(ctx, a, |p| ctx.core.poly_to_field(p))
}
fn to_exact(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    unary(ctx, a, |p| ctx.core.poly_to_exact(p))
}
fn sqr(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    unary(ctx, a, |p| Ok(ctx.core.poly_sqr(p)))
}
fn abs(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    unary(ctx, a, |p| Ok(ctx.core.poly_abs(p)))
}
fn neg(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    unary(ctx, a, |p| Ok(ctx.core.poly_neg(p)))
}
fn sqf_part(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    unary(ctx, a, |p| ctx.core.poly_sqf_part(p))
}

fn tc(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(Value::Expr(ctx.core.poly_tc(&recv(ctx, a)?.0)))
}
fn max_norm(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(Value::Expr(ctx.core.poly_max_norm(&recv(ctx, a)?.0)))
}
fn l1_norm(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(Value::Expr(ctx.core.poly_l1_norm(&recv(ctx, a)?.0)))
}
fn content(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(Value::Expr(ctx.core.poly_content(&recv(ctx, a)?.0)))
}

/// `monomial_key(order)` of an `order` argument (`None`: `lex`).
fn order_arg(ctx: &Ctx<'_>, v: &Value) -> Result<Order> {
    if v.is_none() {
        return Ok(Order::Builtin(bela_polys::orderings::MonomialOrder::Lex));
    }
    let o = super::options::Options::build(ctx, &[], &[("order".to_string(), v.clone())])?;
    Ok(o.order())
}

fn ordered_terms(ctx: &Ctx<'_>, a: &Args) -> Result<Vec<(Vec<usize>, Expr)>> {
    let (p, _) = recv(ctx, a)?;
    let order = order_arg(ctx, &a.value(1))?;
    terms(ctx, &p, &order)
}

fn monom_value(m: &[usize]) -> Value {
    Value::Tuple(m.iter().map(|&e| Value::int(e as i64)).collect())
}

fn lc(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    if a.value(1).is_none() {
        return Ok(Value::Expr(ctx.core.poly_lc(&recv(ctx, a)?.0)));
    }
    let ts = ordered_terms(ctx, a)?;
    Ok(Value::Expr(ts.into_iter().next().expect("a term").1))
}

fn ec(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let ts = ordered_terms(ctx, a)?;
    Ok(Value::Expr(ts.into_iter().last().expect("a term").1))
}

fn coeffs(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let ts = ordered_terms(ctx, a)?;
    Ok(Value::List(
        ts.into_iter().map(|(_, c)| Value::Expr(c)).collect(),
    ))
}

fn monoms(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let ts = ordered_terms(ctx, a)?;
    Ok(Value::List(
        ts.iter().map(|(m, _)| monom_value(m)).collect(),
    ))
}

fn terms_m(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let ts = ordered_terms(ctx, a)?;
    Ok(Value::List(
        ts.into_iter()
            .map(|(m, c)| Value::Tuple(vec![monom_value(&m), Value::Expr(c)]))
            .collect(),
    ))
}

fn multivariate(ctx: &Ctx<'_>, p: &Poly) -> NativeError {
    let _ = (ctx, p);
    NativeError::Core(Error::Polynomial(
        "multivariate polynomials not supported".into(),
    ))
}

fn all_coeffs(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (p, _) = recv(ctx, a)?;
    if p.gens.len() > 1 {
        return Err(multivariate(ctx, &p));
    }
    // This is a fresh mutable list even for a nested metadata call that
    // has not crossed an adapter/export boundary yet.
    Ok(Value::Shared(
        crate::object::list::new(
            ctx.core
                .poly_all_coeffs(&p)?
                .into_iter()
                .map(Value::Expr)
                .collect(),
        )
        .object(),
    ))
}

fn all_monoms(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (p, _) = recv(ctx, a)?;
    if p.gens.len() > 1 {
        return Err(multivariate(ctx, &p));
    }
    let n = ctx.core.poly_degree(&p, 0).unwrap_or(0).max(0) as usize;
    Ok(Value::List(
        (0..=n).map(|i| monom_value(&[n - i])).collect(),
    ))
}

fn all_terms(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (p, _) = recv(ctx, a)?;
    if p.gens.len() > 1 {
        return Err(multivariate(ctx, &p));
    }
    let n = ctx.core.poly_degree(&p, 0).unwrap_or(0).max(0) as usize;
    let cs = ctx.core.poly_all_coeffs(&p)?;
    Ok(Value::List(
        cs.into_iter()
            .enumerate()
            .map(|(i, c)| Value::Tuple(vec![monom_value(&[n - i]), Value::Expr(c)]))
            .collect(),
    ))
}

fn length(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (p, _) = recv(ctx, a)?;
    Ok(Value::int(ctx.core.poly_as_dict(&p).len() as i64))
}

/// A degree as `Poly.degree` returns it: an int, `-oo` for zero.
fn deg_value(ctx: &Ctx<'_>, d: Option<i64>) -> Value {
    match d {
        Some(d) => Value::int(d),
        None => Value::Expr(ctx.core.special(Special::NegativeInfinity)),
    }
}

fn degree(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (p, _) = recv(ctx, a)?;
    let g = match a.value(1) {
        Value::Int(i) => ctx.core.integer(i),
        v => ctx.sympify_expr(&v)?,
    };
    let j = ctx.core.poly_gen_level(&p, &g)?;
    Ok(deg_value(ctx, ctx.core.poly_degree(&p, j)))
}

fn degree_list(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (p, _) = recv(ctx, a)?;
    let degs = (0..p.gens.len())
        .map(|i| match ctx.core.poly_degree(&p, i) {
            Some(d) => Value::int(d),
            None => Value::Float(f64::NEG_INFINITY),
        })
        .collect();
    Ok(Value::Tuple(degs))
}

fn total_degree(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (p, _) = recv(ctx, a)?;
    if ctx.core.poly_is_zero(&p) {
        return Ok(Value::Expr(ctx.core.special(Special::NegativeInfinity)));
    }
    let d = ctx
        .core
        .poly_terms(&p)
        .iter()
        .map(|(m, _)| m.iter().sum::<usize>())
        .max()
        .unwrap_or(0);
    Ok(Value::int(d as i64))
}

fn homogeneous_order(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (p, _) = recv(ctx, a)?;
    if ctx.core.poly_is_zero(&p) {
        return Ok(Value::Expr(ctx.core.special(Special::NegativeInfinity)));
    }
    let ts = ctx.core.poly_terms(&p);
    let tdeg: usize = ts[0].0.iter().sum();
    if ts.iter().any(|(m, _)| m.iter().sum::<usize>() != tdeg) {
        return Ok(Value::None);
    }
    Ok(Value::int(tdeg as i64))
}

fn exps(m: Vec<usize>) -> Value {
    Value::Tuple(m.into_iter().map(|e| Value::int(e as i64)).collect())
}

fn deflate(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (p, pure) = recv(ctx, a)?;
    let (j, g) = ctx.core.poly_deflate(&p);
    Ok(Value::Tuple(vec![exps(j), wrap(g, pure)]))
}

fn terms_gcd(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (p, pure) = recv(ctx, a)?;
    let (j, g) = ctx.core.poly_terms_gcd(&p);
    Ok(Value::Tuple(vec![exps(j), wrap(g, pure)]))
}

fn primitive(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (p, pure) = recv(ctx, a)?;
    let (c, g) = ctx.core.poly_primitive(&p)?;
    Ok(Value::Tuple(vec![Value::Expr(c), wrap(g, pure)]))
}

fn monic(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (p, pure) = recv(ctx, a)?;
    let r = if a.truthy(ctx, 1)? {
        ctx.core.poly_monic(&p)?
    } else {
        ctx.core.poly_monic_in_domain(&p)?
    };
    Ok(wrap(r, pure))
}

fn clear_denoms(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (p, pure) = recv(ctx, a)?;
    let convert = a.truthy(ctx, 1)?;
    let (c, g) = ctx.core.poly_clear_denoms(&p, convert)?;
    Ok(Value::Tuple(vec![Value::Expr(c), wrap(g, pure)]))
}

fn discriminant(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (p, pure) = recv(ctx, a)?;
    Ok(match ctx.core.poly_discriminant(&p)? {
        Ok(r) => wrap(r, pure),
        Err(e) => Value::Expr(e),
    })
}

fn decompose(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (p, pure) = recv(ctx, a)?;
    Ok(Value::List(
        ctx.core
            .poly_decompose(&p)?
            .into_iter()
            .map(|g| wrap(g, pure))
            .collect(),
    ))
}

fn gff_list(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (p, pure) = recv(ctx, a)?;
    Ok(Value::List(
        ctx.core
            .poly_gff_list(&p)?
            .into_iter()
            .map(|(g, k)| Value::Tuple(vec![wrap(g, pure), Value::int(k as i64)]))
            .collect(),
    ))
}

fn sqf_norm(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (p, pure) = recv(ctx, a)?;
    let (s, g, r) = ctx.core.poly_sqf_norm(&p)?;
    let s = s.into_iter().map(Value::int).collect();
    Ok(Value::Tuple(vec![
        Value::List(s),
        wrap(g, pure),
        wrap(r, pure),
    ]))
}

fn factors(fs: Vec<(Poly, usize)>, pure: bool) -> Value {
    Value::List(
        fs.into_iter()
            .map(|(g, k)| Value::Tuple(vec![wrap(g, pure), Value::int(k as i64)]))
            .collect(),
    )
}

fn factor_list(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (p, pure) = recv(ctx, a)?;
    let core = ctx.core;
    let (c, fs) = ctx.detached(|| core.poly_factor_list_pub(&p))?;
    Ok(Value::Tuple(vec![Value::Expr(c), factors(fs, pure)]))
}

fn sqf_list(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (p, pure) = recv(ctx, a)?;
    if a.truthy(ctx, 1)? {
        return Err(NativeError::Core(Error::NotImplemented(
            "sqf_list(all=True)".into(),
        )));
    }
    let (c, fs) = ctx.core.poly_sqf_list_pub(&p)?;
    Ok(Value::Tuple(vec![Value::Expr(c), factors(fs, pure)]))
}

fn shift(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (p, pure) = recv(ctx, a)?;
    let x = ctx.sympify_expr(&a.value(1))?;
    Ok(wrap(ctx.core.poly_shift(&p, &x)?, pure))
}

fn trunc(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (p, pure) = recv(ctx, a)?;
    let m = ctx.sympify_expr(&a.value(1))?;
    Ok(wrap(ctx.core.poly_trunc(&p, &m)?, pure))
}

fn revert(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (p, pure) = recv(ctx, a)?;
    let n = a.int(ctx, 1)?;
    Ok(wrap(ctx.core.poly_revert(&p, n.max(0) as usize)?, pure))
}

fn pow(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (p, pure) = recv(ctx, a)?;
    let n = a.int(ctx, 1)?;
    if n < 0 {
        return Err(NativeError::Core(Error::InvalidArgument(
            "Cannot raise polynomial to a negative power".into(),
        )));
    }
    Ok(wrap(ctx.core.poly_pow(&p, n as usize), pure))
}

fn ground(ctx: &Ctx<'_>, a: &Args, op: &str) -> Result<Value> {
    let (p, pure) = recv(ctx, a)?;
    let c = ctx.sympify_expr(&a.value(1))?;
    Ok(wrap(ctx.core.poly_ground_op(&p, op, &c)?, pure))
}
fn add_ground(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    ground(ctx, a, "add")
}
fn sub_ground(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    ground(ctx, a, "sub")
}
fn mul_ground(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    ground(ctx, a, "mul")
}
fn quo_ground(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    ground(ctx, a, "quo")
}
fn exquo_ground(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    ground(ctx, a, "exquo")
}

/// `f._unify(g)`: both as polys over the unified generators and domain
/// (a non-poly `g` must be an element of `f`'s domain).
fn unify(ctx: &Ctx<'_>, a: &Args) -> Result<(Poly, Poly, bool)> {
    unify_values(ctx, &a.value(0), &a.value(1))
}

/// `f._unify(g)` of a receiver `fv` and an argument `g`.
pub fn unify_values(ctx: &Ctx<'_>, fv: &Value, g: &Value) -> Result<(Poly, Poly, bool)> {
    let (f, pure) = match ctx.poly_of(fv)? {
        Some(p) => p,
        None => {
            return Err(NativeError::Core(Error::Type(format!(
                "descriptor requires a 'Poly' object but received a '{}'",
                ctx.host.type_name(fv)
            ))));
        }
    };
    let gv = ctx.sympify(g)?;
    if let Some((g, _)) = ctx.poly_of(&gv)? {
        let (f, g) = ctx.core.poly_unify(&f, &g)?;
        return Ok((f, g, pure));
    }
    let failed = || -> Result<NativeError> {
        Ok(NativeError::Core(Error::Polynomial(format!(
            "UnificationFailed: Cannot unify {} with {}",
            ctx.host.to_str(fv)?,
            ctx.host.to_str(&gv)?
        ))))
    };
    let Some(e) = gv.to_expr() else {
        return Err(failed()?);
    };
    if bela_polytools::bridge::from_sympy(&e, &f.dom).is_err() {
        return Err(failed()?);
    }
    let o = PolyOpts {
        domain: Some(f.dom.clone()),
        ..PolyOpts::with_gens(&f.gens)
    };
    let g = ctx.core.poly_new_opts(&e, &o)?;
    Ok((f, g, pure))
}

fn binary(
    ctx: &Ctx<'_>,
    a: &Args,
    op: impl FnOnce(&Poly, &Poly) -> bela_core::Result<Vec<Poly>>,
) -> Result<Value> {
    let (f, g, pure) = unify(ctx, a)?;
    let mut rs = op(&f, &g)?;
    if rs.len() == 1 {
        return Ok(wrap(rs.pop().expect("one"), pure));
    }
    Ok(Value::Tuple(
        rs.into_iter().map(|r| wrap(r, pure)).collect(),
    ))
}

/// `add`, `sub`, `mul`: a non-poly `g` is a ground element.
fn arith(ctx: &Ctx<'_>, a: &Args, op: &str) -> Result<Value> {
    let gv = ctx.sympify(&a.value(1))?;
    if ctx.poly_of(&gv)?.is_none() {
        return ground(ctx, a, op);
    }
    binary(ctx, a, |f, g| {
        Ok(vec![match op {
            "add" => ctx.core.poly_add(f, g)?,
            "sub" => ctx.core.poly_sub(f, g)?,
            _ => ctx.core.poly_mul2(f, g)?,
        }])
    })
}
fn add(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    arith(ctx, a, "add")
}
fn sub(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    arith(ctx, a, "sub")
}
fn mul(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    arith(ctx, a, "mul")
}

/// `div`/`rem`/`quo`/`exquo` (`which` 0..3) with `auto`.
fn division(ctx: &Ctx<'_>, a: &Args, which: u8) -> Result<Value> {
    let auto = a.truthy(ctx, 2)?;
    binary(ctx, a, |f, g| {
        if !auto {
            return ctx.core.poly_div_in_domain(f, g, which);
        }
        Ok(match which {
            0 => {
                let (q, r) = ctx.core.poly_div(f, g)?;
                vec![q, r]
            }
            1 => vec![ctx.core.poly_rem(f, g)?],
            2 => vec![ctx.core.poly_quo(f, g)?],
            _ => vec![ctx.core.poly_exquo(f, g)?],
        })
    })
}
fn div(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    division(ctx, a, 0)
}
fn rem(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    division(ctx, a, 1)
}
fn quo(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    division(ctx, a, 2)
}
fn exquo(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    division(ctx, a, 3)
}

fn pdiv(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    binary(ctx, a, |f, g| {
        let (q, r) = ctx.core.poly_pdiv(f, g)?;
        Ok(vec![q, r])
    })
}
fn prem(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    binary(ctx, a, |f, g| Ok(vec![ctx.core.poly_prem(f, g)?]))
}
fn pquo(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    binary(ctx, a, |f, g| Ok(vec![ctx.core.poly_pquo(f, g)?]))
}
fn pexquo(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    binary(ctx, a, |f, g| Ok(vec![ctx.core.poly_pexquo(f, g)?]))
}
fn gcd(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    binary(ctx, a, |f, g| Ok(vec![ctx.core.poly_gcd2(f, g)?]))
}
fn lcm(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    binary(ctx, a, |f, g| Ok(vec![ctx.core.poly_lcm2(f, g)?]))
}
fn cofactors(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    binary(ctx, a, |f, g| {
        let (h, x, y) = ctx.core.poly_cofactors(f, g)?;
        Ok(vec![h, x, y])
    })
}
fn compose(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    binary(ctx, a, |f, g| Ok(vec![ctx.core.poly_compose(f, g)?]))
}
fn gcdex_family(ctx: &Ctx<'_>, a: &Args, which: u8) -> Result<Value> {
    let auto = a.truthy(ctx, 2)?;
    binary(ctx, a, |f, g| ctx.core.poly_gcdex_auto(f, g, auto, which))
}
fn gcdex(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    gcdex_family(ctx, a, 0)
}
fn half_gcdex(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    gcdex_family(ctx, a, 1)
}
fn invert(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    gcdex_family(ctx, a, 2)
}

fn subresultants(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (f, g, pure) = unify(ctx, a)?;
    Ok(Value::List(
        ctx.core
            .poly_subresultants(&f, &g)?
            .into_iter()
            .map(|r| wrap(r, pure))
            .collect(),
    ))
}

fn resultant(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let include = a.truthy(ctx, 2)?;
    let (f, g, pure) = unify(ctx, a)?;
    let either = |r: std::result::Result<Poly, Expr>| match r {
        Ok(p) => wrap(p, pure),
        Err(e) => Value::Expr(e),
    };
    if include {
        let (res, prs) = ctx.core.poly_resultant_prs(&f, &g)?;
        return Ok(Value::Tuple(vec![
            either(res),
            Value::List(prs.into_iter().map(|r| wrap(r, pure)).collect()),
        ]));
    }
    Ok(either(ctx.core.poly_resultant(&f, &g)?))
}

fn unify_m(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (f, g, pure) = unify(ctx, a)?;
    Ok(Value::Tuple(vec![wrap(f, pure), wrap(g, pure)]))
}

fn nroots(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (p, _) = recv(ctx, a)?;
    let n = a.int(ctx, 1)?;
    let maxsteps = a.int(ctx, 2)?;
    let cleanup = a.truthy(ctx, 3)?;
    let core = ctx.core;
    let rs = ctx.detached(|| core.poly_nroots(&p, n, maxsteps.max(0) as usize, cleanup))?;
    Ok(Value::List(rs.into_iter().map(Value::Expr).collect()))
}

fn ground_roots(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (f, _) = recv(ctx, a)?;
    let c = ctx.core;
    if f.gens.len() > 1 {
        return Err(NativeError::Core(Error::Polynomial(format!(
            "MultivariatePolynomialError: Cannot compute ground roots of {}",
            ctx.host.to_str(&a.value(0))?
        ))));
    }
    let (_, fs) = c.poly_factor_list_pub(&f)?;
    let mut roots: Vec<(Expr, Value)> = vec![];
    for (g, k) in fs {
        if c.poly_degree(&g, 0) == Some(1) {
            let cs = c.poly_all_coeffs(&g)?;
            let r = c.div(&c.mul([c.integer(-1), cs[1].clone()])?, &cs[0])?;
            let k = Value::int(k as i64);
            match roots.iter_mut().find(|(s, _)| *s == r) {
                Some(slot) => slot.1 = k,
                None => roots.push((r, k)),
            }
        }
    }
    Ok(Value::Dict(
        roots
            .into_iter()
            .map(|(r, k)| (Value::Expr(r), k))
            .collect(),
    ))
}

fn nth_power_roots_poly(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (p, pure) = recv(ctx, a)?;
    let n = ctx.sympify_expr(&a.value(1))?;
    Ok(wrap(ctx.core.poly_nth_power_roots_poly(&p, &n)?, pure))
}

poly_method!(
    ROOT,
    "root",
    &[
        pos("f", Ty::Any),
        pos("index", Ty::Any),
        opt("radicals", Ty::Truthy, Lit::Bool(true))
    ],
    root
);
fn root(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    super::polyroots::crootof(
        ctx,
        &a.value(0),
        ctx.sympify_expr(&a.value(1))?,
        Value::None,
        a.truthy(ctx, 2)?,
    )
}
