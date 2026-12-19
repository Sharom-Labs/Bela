//! The named polynomial sequences: `sympy.polys.orthopolys`,
//! `sympy.polys.appellseqs` and `sympy.polys.specialpolys`'
//! `cyclotomic_poly`, `swinnerton_dyer_poly` and `symmetric_poly`.
//!
//! Each returns a `Poly` (a `PurePoly` in a new `Dummy('x')` when no
//! generator is given) with `polys=True`, else its expression.
#[allow(unused_imports)]
use crate::ValueExt as _;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_polytools::prelude::NamedOrthopolyContext as _;
use bela_polytools::prelude::PolyFactorizationContext as _;
use bela_polytools::prelude::PolyMoreContext as _;
use bela_polytools::prelude::RootsContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use bela_core::Error;
use bela_core::Expr;
use bela_core::OrthoKind;
use bela_polys::domain::Dom;
use bela_polytools::poly::Poly;

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::{NativeError, Result};
use crate::op::{Lit, Op, Ty, kwonly, opt, pos, varargs};
use crate::value::Value;

macro_rules! named {
    ($stat:ident, $name:literal, $module:literal, $params:expr, $kernel:ident) => {
        pub static $stat: Op = Op::function(
            $name,
            concat!("sympy.polys.", $module, ".", $name),
            $params,
            Ty::Any,
            $kernel,
        );
    };
}

named!(
    RANDOM_POLY,
    "random_poly",
    "specialpolys",
    &[
        pos("x", Ty::Any),
        pos("n", Ty::Any),
        pos("inf", Ty::Any),
        pos("sup", Ty::Any),
        opt("domain", Ty::Any, Lit::Name("ZZ")),
        opt("polys", Ty::Truthy, Lit::Bool(false))
    ],
    random_poly
);
fn random_poly(ctx: &Ctx<'_>, args: &Args) -> Result<Value> {
    let (coefficients, domain) = super::random::coefficients(
        ctx,
        &args.value(1),
        &args.value(2),
        &args.value(3),
        &args.value(4),
    )?;
    if matches!(
        args.value(0),
        Value::Int(_) | Value::Float(_) | Value::Bool(_)
    ) {
        return Err(Error::Attribute(format!(
            "'{}' object has no attribute 'is_commutative'",
            ctx.host.type_name(&args.value(0))
        ))
        .into());
    }
    let x = args.expr(ctx, 0)?;
    let mut poly = ctx.core.poly_new_dom(&ctx.core.zero(), &[x], &domain)?;
    poly.rep = bela_polys::densebasic::Dmp::L(coefficients);
    Ok(result(ctx, poly, false, args.truthy(ctx, 5)?))
}

const N: crate::op::Param = pos("n", Ty::Int);
const X: crate::op::Param = opt("x", Ty::Expr, Lit::None);
const POLYS: crate::op::Param = opt("polys", Ty::Truthy, Lit::Bool(false));

named!(
    JACOBI_POLY,
    "jacobi_poly",
    "orthopolys",
    &[N, pos("a", Ty::Expr), pos("b", Ty::Expr), X, POLYS],
    jacobi_poly
);
named!(
    GEGENBAUER_POLY,
    "gegenbauer_poly",
    "orthopolys",
    &[N, pos("a", Ty::Expr), X, POLYS],
    gegenbauer_poly
);
named!(
    CHEBYSHEVT_POLY,
    "chebyshevt_poly",
    "orthopolys",
    &[N, X, POLYS],
    chebyshevt_poly
);
named!(
    CHEBYSHEVU_POLY,
    "chebyshevu_poly",
    "orthopolys",
    &[N, X, POLYS],
    chebyshevu_poly
);
named!(
    HERMITE_POLY,
    "hermite_poly",
    "orthopolys",
    &[N, X, POLYS],
    hermite_poly
);
named!(
    HERMITE_PROB_POLY,
    "hermite_prob_poly",
    "orthopolys",
    &[N, X, POLYS],
    hermite_prob_poly
);
named!(
    LEGENDRE_POLY,
    "legendre_poly",
    "orthopolys",
    &[N, X, POLYS],
    legendre_poly
);
named!(
    LAGUERRE_POLY,
    "laguerre_poly",
    "orthopolys",
    &[N, X, opt("alpha", Ty::Expr, Lit::Int(0)), POLYS],
    laguerre_poly
);
named!(
    SPHERICAL_BESSEL_FN,
    "spherical_bessel_fn",
    "orthopolys",
    &[N, X, POLYS],
    spherical_bessel_fn
);
named!(
    BERNOULLI_POLY,
    "bernoulli_poly",
    "appellseqs",
    &[N, X, POLYS],
    bernoulli_poly
);
named!(
    BERNOULLI_C_POLY,
    "bernoulli_c_poly",
    "appellseqs",
    &[N, X, POLYS],
    bernoulli_c_poly
);
named!(
    GENOCCHI_POLY,
    "genocchi_poly",
    "appellseqs",
    &[N, X, POLYS],
    genocchi_poly
);
named!(
    EULER_POLY,
    "euler_poly",
    "appellseqs",
    &[N, X, POLYS],
    euler_poly
);
named!(
    ANDRE_POLY,
    "andre_poly",
    "appellseqs",
    &[N, X, POLYS],
    andre_poly
);
named!(
    CYCLOTOMIC_POLY,
    "cyclotomic_poly",
    "specialpolys",
    &[N, X, POLYS],
    cyclotomic_poly
);
named!(
    SWINNERTON_DYER_POLY,
    "swinnerton_dyer_poly",
    "specialpolys",
    &[N, X, POLYS],
    swinnerton_dyer_poly
);
named!(
    SYMMETRIC_POLY,
    "symmetric_poly",
    "specialpolys",
    &[
        N,
        varargs("gens", Ty::Expr),
        kwonly("polys", Ty::Truthy, Lit::Bool(false))
    ],
    symmetric_poly
);

/// The poly, or its expression unless `polys`.
fn result(ctx: &Ctx<'_>, p: Poly, pure: bool, polys: bool) -> Value {
    if polys {
        Value::poly(p, pure)
    } else {
        Value::Expr(ctx.core.poly_as_expr(&p))
    }
}

/// `named_poly(n, f, K, name, (x, *params), polys)` for the sequence
/// `kind`; `params` are the argument indices of its parameters, `x_at`
/// and `polys_at` those of `x` and `polys`.
fn named(
    ctx: &Ctx<'_>,
    a: &Args,
    kind: OrthoKind,
    params: &[usize],
    x_at: usize,
    polys_at: usize,
) -> Result<Value> {
    let nv = a.value(0);
    // `if n < 0: raise ValueError(...)`, showing a Python float as Python
    // prints it (the engine checks SymPy numbers).
    let is_float = matches!(nv, Value::Float(_)) || ctx.host.type_name(&nv) == "float";
    if is_float && ctx.host.float(&nv)? < 0.0 && kind != OrthoKind::SphericalBesselFn {
        return Err(NativeError::Core(Error::InvalidArgument(format!(
            "Cannot generate {} of index {}",
            kind.title(),
            ctx.host.to_str(&nv)?
        ))));
    }
    let n = ctx.sympify_expr(&nv)?;
    let x = a.opt_expr(ctx, x_at)?;
    let params = params
        .iter()
        .map(|&i| a.expr(ctx, i))
        .collect::<Result<Vec<_>>>()?;
    let polys = a.truthy(ctx, polys_at)?;
    // `spherical_bessel_fn` makes its own `Dummy('x')` (a `Poly` in `1/x`).
    let (x, pure) = match (x, kind) {
        (None, OrthoKind::SphericalBesselFn) => {
            (Some(ctx.core.dummy(Some("x"), &[], None)?), false)
        }
        (None, _) => (None, true),
        (x, _) => (x, false),
    };
    let core = ctx.core;
    let p = ctx
        .detached(|| core.named_poly(kind, &n, x.as_ref(), &params))
        .map_err(|error| {
            if kind == OrthoKind::Jacobi
                && matches!(error, Error::ZeroDivision(_))
                && params.iter().all(|p| {
                    matches!(
                        p.as_number(),
                        Some(bela_core::Number::Integer(_) | bela_core::Number::Rational(_))
                    )
                })
                && let Some(message) = ctx.host.rational_ground_zero_division()
            {
                return Error::ZeroDivision(message.into());
            }
            error
        })?;
    Ok(result(ctx, p, pure, polys))
}

fn jacobi_poly(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    named(ctx, a, OrthoKind::Jacobi, &[1, 2], 3, 4)
}
fn gegenbauer_poly(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    named(ctx, a, OrthoKind::Gegenbauer, &[1], 2, 3)
}
fn chebyshevt_poly(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    named(ctx, a, OrthoKind::ChebyshevT, &[], 1, 2)
}
fn chebyshevu_poly(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    named(ctx, a, OrthoKind::ChebyshevU, &[], 1, 2)
}
fn hermite_poly(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    named(ctx, a, OrthoKind::Hermite, &[], 1, 2)
}
fn hermite_prob_poly(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    named(ctx, a, OrthoKind::HermiteProb, &[], 1, 2)
}
fn legendre_poly(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    named(ctx, a, OrthoKind::Legendre, &[], 1, 2)
}
fn laguerre_poly(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    named(ctx, a, OrthoKind::Laguerre, &[2], 1, 3)
}
fn spherical_bessel_fn(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    named(ctx, a, OrthoKind::SphericalBesselFn, &[], 1, 2)
}
fn bernoulli_poly(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    named(ctx, a, OrthoKind::Bernoulli, &[], 1, 2)
}
fn bernoulli_c_poly(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    named(ctx, a, OrthoKind::BernoulliC, &[], 1, 2)
}
fn genocchi_poly(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    named(ctx, a, OrthoKind::Genocchi, &[], 1, 2)
}
fn euler_poly(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    named(ctx, a, OrthoKind::Euler, &[], 1, 2)
}
fn andre_poly(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    named(ctx, a, OrthoKind::Andre, &[], 1, 2)
}

/// `n` for `if n <= 0: raise ValueError(f"... order {n}")`, then
/// `int(n)`.
fn positive_order(
    ctx: &Ctx<'_>,
    v: &Value,
    what: &str,
    huge: impl FnOnce() -> Error,
) -> Result<u64> {
    let nonpositive = match v {
        Value::Int(i) => *i <= bela_core::Integer::from(0i64),
        Value::Float(f) => *f <= 0.0,
        Value::Bool(b) => !b,
        other => {
            let e = ctx.sympify_expr(other)?;
            ctx.host.lt(&e, &ctx.core.one())?
        }
    };
    if nonpositive {
        return Err(NativeError::Core(Error::InvalidArgument(format!(
            "Cannot generate {what} of order {}",
            ctx.host.to_str(v)?
        ))));
    }
    let n = ctx.host.int(v)?;
    n.to_i64()
        .and_then(|n| u64::try_from(n).ok())
        .ok_or_else(|| NativeError::Core(huge()))
}

/// The generator `x`, or a new `Dummy('x')` (and whether it is one).
fn gen_or_dummy(ctx: &Ctx<'_>, a: &Args, i: usize) -> Result<(Expr, bool)> {
    Ok(match a.opt_expr(ctx, i)? {
        Some(x) => (x, false),
        None => (ctx.core.dummy(Some("x"), &[], None)?, true),
    })
}

/// `cyclotomic_poly(n, x=None, polys=False)`.
fn cyclotomic_poly(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    // An order outside the dense implementation's size range cannot
    // be allocated. Keep the public allocation diagnostic.
    let n = positive_order(ctx, &a.value(0), "cyclotomic polynomial", || Error::Memory)?;
    let (x, pure) = gen_or_dummy(ctx, a, 1)?;
    let p = ctx.core.cyclotomic_poly(n, &x)?;
    Ok(result(ctx, p, pure, a.truthy(ctx, 2)?))
}

/// `swinnerton_dyer_poly(n, x=None, polys=False)`: up to `n = 3` a
/// `PurePoly` over `ZZ`, beyond it `minimal_polynomial(..., polys=True)`
/// (a `Poly` over `QQ`).
fn swinnerton_dyer_poly(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let n = positive_order(ctx, &a.value(0), "Swinnerton-Dyer polynomial", || {
        Error::Unsupported("Swinnerton-Dyer polynomial of a huge order".into())
    })?;
    let (x, _) = gen_or_dummy(ctx, a, 1)?;
    let polys = a.truthy(ctx, 2)?;
    let dense = bela_polys::specialpolys::swinnerton_dyer(n as usize);
    let p = Poly {
        rep: bela_polys::densebasic::Dmp::L(dense),
        gens: vec![x],
        dom: Dom::ZZ,
    };
    if n > 3 && polys {
        return Ok(Value::poly(ctx.core.poly_to_field(&p)?, false));
    }
    Ok(result(ctx, p, true, polys))
}

/// `symmetric_poly(n, *gens, polys=False)`.
fn symmetric_poly(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let nv = a.value(0);
    // `_analyze_gens`: one iterable argument holds the generators.
    let gens: Vec<Value> = match a.varargs.as_slice() {
        [one] => match one {
            Value::List(xs) | Value::Tuple(xs) => xs.clone(),
            Value::Expr(_) => vec![one.clone()],
            Value::Payload(__n16_payload_0)
                if crate::models::transport::POLY
                    .borrow(&__n16_payload_0)
                    .is_some_and(|__n16_data| matches!(__n16_data, _)) =>
            {
                let _ = crate::models::transport::POLY
                    .borrow(&__n16_payload_0)
                    .expect("checked descriptor");
                vec![one.clone()]
            }
            other => ctx
                .host
                .iter_items(other, false)?
                .unwrap_or_else(|| vec![other.clone()]),
        },
        many => many.to_vec(),
    };
    let syms = gens
        .iter()
        .map(|g| ctx.sympify_expr(g))
        .collect::<Result<Vec<_>>>()?;
    let n = match &nv {
        Value::Int(i) => i.to_i64(),
        Value::Bool(b) => Some(i64::from(*b)),
        other => Some(ctx.index(other, "n")?),
    };
    let bad = match n {
        Some(n) => n < 0 || n as usize > syms.len() || syms.is_empty(),
        None => true,
    };
    if bad {
        let shown = Value::Tuple(syms.iter().cloned().map(Value::Expr).collect());
        return Err(NativeError::Core(Error::InvalidArgument(format!(
            "Cannot generate symmetric polynomial of order {} for {}",
            ctx.host.to_str(&nv)?,
            shown.py_repr()?
        ))));
    }
    let n = n.unwrap_or(0) as usize;
    let ring = bela_polys::rings::PolyRing::new(
        syms.iter().map(bela_polytools::bridge::expr_gen).collect(),
        Dom::ZZ,
    );
    let rep = bela_polys::rings::symmetric_poly(&ring, n).to_dense();
    let p = Poly {
        rep,
        gens: syms,
        dom: Dom::ZZ,
    };
    Ok(result(ctx, p, false, a.truthy(ctx, 2)?))
}
