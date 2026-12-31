//! The root functions of `sympy.polys.polytools`: `count_roots`,
//! `real_roots`, `all_roots`, `nroots`, `refine_root`, `ground_roots`
//! and `nth_power_roots_poly`, each `Poly(f, greedy=False)` (or
//! `poly_from_expr`) and the `Poly` method on the engine.
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_polytools::prelude::IsolateApiContext as _;
use bela_polytools::prelude::OptionsConstructContext as _;
use bela_polytools::prelude::PolyApiFactorizationContext as _;
use bela_polytools::prelude::PolyApiRepresentationContext as _;
use bela_polytools::prelude::PolyFactorizationContext as _;
use bela_polytools::prelude::PolytoolsRootsContext as _;
use bela_polytools::prelude::RootofRootsContext as _;
use bela_polytools::prelude::RootsNumericalContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use num_rational::BigRational;
use bela_core::Error;
use bela_core::Expr;
use bela_core::Node;
use bela_core::Number;
use bela_core::Special;
use bela_polytools::isolate_api::Bound;
use bela_polytools::options::PolyOpts;
use bela_polytools::poly::Poly;

use super::polify::{out, polify};
use crate::bind::Args;
use crate::context::Ctx;
use crate::error::{NativeError, Result};
use crate::op::{Lit, Op, Ty, opt, pos, varargs, varkw};
use crate::value::Value;

pub static COUNT_ROOTS: Op = Op::function(
    "count_roots",
    "sympy.polys.polytools.count_roots",
    &[
        pos("f", Ty::Expr),
        opt("inf", Ty::Expr, Lit::None),
        opt("sup", Ty::Expr, Lit::None),
    ],
    Ty::Any,
    count_roots,
);
pub static REAL_ROOTS: Op = Op::function(
    "real_roots",
    "sympy.polys.polytools.real_roots",
    &[
        pos("f", Ty::Expr),
        opt("multiple", Ty::Truthy, Lit::Bool(true)),
        opt("radicals", Ty::Truthy, Lit::Bool(true)),
        opt("extension", Ty::Truthy, Lit::Bool(false)),
    ],
    Ty::Any,
    real_roots,
);
pub static ALL_ROOTS: Op = Op::function(
    "all_roots",
    "sympy.polys.polytools.all_roots",
    &[
        pos("f", Ty::Expr),
        opt("multiple", Ty::Truthy, Lit::Bool(true)),
        opt("radicals", Ty::Truthy, Lit::Bool(true)),
        opt("extension", Ty::Truthy, Lit::Bool(false)),
    ],
    Ty::Any,
    all_roots,
);
pub static NROOTS: Op = Op::function(
    "nroots",
    "sympy.polys.polytools.nroots",
    &[
        pos("f", Ty::Expr),
        opt("n", Ty::Int, Lit::Int(15)),
        opt("maxsteps", Ty::Int, Lit::Int(50)),
        opt("cleanup", Ty::Truthy, Lit::Bool(true)),
    ],
    Ty::Any,
    nroots,
);
pub static REFINE_ROOT: Op = Op::function(
    "refine_root",
    "sympy.polys.polytools.refine_root",
    &[
        pos("f", Ty::Expr),
        pos("s", Ty::Expr),
        pos("t", Ty::Expr),
        opt("eps", Ty::Expr, Lit::None),
        opt("steps", Ty::Int, Lit::None),
        opt("fast", Ty::Truthy, Lit::Bool(false)),
        opt("check_sqf", Ty::Truthy, Lit::Bool(false)),
    ],
    Ty::Any,
    refine_root,
);
pub static GROUND_ROOTS: Op = Op::function(
    "ground_roots",
    "sympy.polys.polytools.ground_roots",
    &[pos("f", Ty::Expr), varargs("gens", Ty::Expr), varkw("args")],
    Ty::Any,
    ground_roots,
);
pub static NTH_POWER_ROOTS_POLY: Op = Op::function(
    "nth_power_roots_poly",
    "sympy.polys.polytools.nth_power_roots_poly",
    &[
        pos("f", Ty::Expr),
        pos("n", Ty::Expr),
        varargs("gens", Ty::Expr),
        varkw("args"),
    ],
    Ty::Any,
    nth_power_roots_poly,
);

fn poly_error(msg: impl Into<String>) -> NativeError {
    NativeError::Core(Error::Polynomial(msg.into()))
}

fn is_symbol(e: &Expr) -> bool {
    matches!(e.node(), Node::Symbol(_))
}

/// `Poly(f, greedy=False)` (with `extension=True` when `extension`), a
/// poly as it is, its generator a Symbol unless `f` was a poly;
/// `GeneratorsNeeded` as `"Cannot <what> of f, not a polynomial"`.
fn poly_greedy_false(ctx: &Ctx<'_>, f: &Value, what: &str, extension: bool) -> Result<Poly> {
    if let Some((p, _)) = ctx.poly_of(f)? {
        if extension && !matches!(p.dom, bela_polys::domain::Dom::Alg(_)) {
            let e = ctx.core.poly_as_expr(&p);
            let o = PolyOpts {
                extension: true,
                ..PolyOpts::default()
            };
            return Ok(ctx.core.poly_new_opts(&e, &o)?);
        }
        return Ok(p);
    }
    let e = ctx.sympify_expr(f)?;
    let o = if extension {
        PolyOpts {
            extension: true,
            ..PolyOpts::default()
        }
    } else {
        PolyOpts {
            greedy: Some(false),
            ..PolyOpts::default()
        }
    };
    let core = ctx.core;
    let p = match ctx.detached(|| core.poly_new_opts(&e, &o)) {
        Ok(p) => p,
        Err(Error::Polynomial(m)) if m.starts_with("GeneratorsNeeded") => {
            return Err(poly_error(format!(
                "Cannot {what} of {}, not a polynomial",
                ctx.host.to_str(f)?
            )));
        }
        Err(e) => return Err(e.into()),
    };
    if !is_symbol(&p.gens[0]) {
        return Err(poly_error("generator must be a Symbol"));
    }
    Ok(p)
}

/// `QQ.convert(v)` of a number.
pub fn rational(ctx: &Ctx<'_>, v: &Value) -> Result<BigRational> {
    let e = match v {
        Value::Float(x) => {
            return bela_core::number::Float::new(*x)
                .and_then(|f| f.to_big_rational())
                .ok_or_else(|| {
                    NativeError::Core(Error::Polynomial(format!(
                        "CoercionFailed: Cannot convert {x} to QQ"
                    )))
                });
        }
        v => ctx.sympify_expr(v)?,
    };
    match e.as_number() {
        Some(Number::Float(f)) => Ok(f
            .to_big_rational()
            .ok_or_else(bela_core::number::too_large)?),
        Some(n) => Ok(n.to_big_rational().expect("rational")),
        None => Err(NativeError::Core(Error::Polynomial(format!(
            "CoercionFailed: expected an object convertible to QQ, got {}",
            bela_core::display::to_str(&e)
        )))),
    }
}

/// A bound of `count_roots`: None for None and the infinities, a point
/// `(re, im)` when it is not real.
pub fn bound(ctx: &Ctx<'_>, v: &Value) -> Result<Option<Bound>> {
    if v.is_none() {
        return Ok(None);
    }
    let e = ctx.sympify_expr(v)?;
    if matches!(
        e.node(),
        Node::Special(Special::Infinity | Special::NegativeInfinity)
    ) {
        return Ok(None);
    }
    let (re, im) = ctx.core.as_real_imag_pub(&e)?;
    let re = rational(ctx, &Value::Expr(re))?;
    Ok(Some(if im.is_zero() {
        (re, None)
    } else {
        (re, Some(rational(ctx, &Value::Expr(im))?))
    }))
}

fn count_roots(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let f = poly_greedy_false(ctx, &a.value(0), "count roots", false)?;
    let inf = bound(ctx, &a.value(1))?;
    let sup = bound(ctx, &a.value(2))?;
    let n = ctx.core.poly_count_roots(&f, inf.as_ref(), sup.as_ref())?;
    Ok(Value::Expr(ctx.core.integer(n)))
}

/// `[(root, multiplicity), ...]` of consecutive equal roots.
pub fn group(roots: Vec<Expr>) -> Vec<Value> {
    let mut groups: Vec<(Expr, i64)> = vec![];
    for r in roots {
        match groups.last_mut() {
            Some((s, k)) if *s == r => *k += 1,
            _ => groups.push((r, 1)),
        }
    }
    groups
        .into_iter()
        .map(|(r, k)| Value::Tuple(vec![Value::Expr(r), Value::int(k)]))
        .collect()
}

fn roots_of(ctx: &Ctx<'_>, a: &Args, real: bool) -> Result<Value> {
    let multiple = a.truthy(ctx, 1)?;
    let radicals = a.truthy(ctx, 2)?;
    let extension = a.truthy(ctx, 3)?;
    let what = if real {
        "compute real roots"
    } else {
        "compute all roots"
    };
    let f = poly_greedy_false(ctx, &a.value(0), what, extension)?;
    let core = ctx.core;
    let roots = ctx.detached(|| {
        if real {
            core.rootof_real_roots(&f, radicals)
        } else {
            core.rootof_all_roots(&f, radicals)
        }
    })?;
    Ok(Value::List(if multiple {
        roots.into_iter().map(Value::Expr).collect()
    } else {
        group(roots)
    }))
}

fn real_roots(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    roots_of(ctx, a, true)
}

fn all_roots(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    roots_of(ctx, a, false)
}

fn nroots(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let f = poly_greedy_false(ctx, &a.value(0), "compute numerical roots", false)?;
    let n = a.int(ctx, 1)?;
    let maxsteps = a.int(ctx, 2)?;
    let cleanup = a.truthy(ctx, 3)?;
    let core = ctx.core;
    let rs = ctx.detached(|| core.poly_nroots(&f, n, maxsteps.max(0) as usize, cleanup))?;
    Ok(Value::List(rs.into_iter().map(Value::Expr).collect()))
}

fn refine_root(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let f = poly_greedy_false(ctx, &a.value(0), "refine a root", false)?;
    let check_sqf = a.truthy(ctx, 6)?;
    if check_sqf && !ctx.core.poly_is_sqf(&f)? {
        return Err(poly_error("only square-free polynomials supported"));
    }
    let s = rational(ctx, &a.value(1))?;
    let t = rational(ctx, &a.value(2))?;
    let eps = match a.value(3) {
        Value::None => None,
        v => {
            let q = rational(ctx, &v)?;
            if q <= BigRational::from_integer(0.into()) {
                return Err(NativeError::Core(Error::InvalidArgument(
                    "'eps' must be a positive rational".into(),
                )));
            }
            Some(q)
        }
    };
    let steps = match a.value(4) {
        Value::None if eps.is_none() => Some(1),
        Value::None => None,
        _ => Some(a.int(ctx, 4)?.max(0) as usize),
    };
    let fast = a.truthy(ctx, 5)?;
    let (x, y) = ctx
        .core
        .poly_refine_root(&f, &s, &t, eps.as_ref(), steps, fast)?;
    Ok(Value::Tuple(vec![Value::Expr(x), Value::Expr(y)]))
}

fn ground_roots(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (ps, _) = polify(ctx, a, "ground_roots", 1, &[])?;
    let f = &ps[0].0;
    if ctx.poly_of(&a.value(0))?.is_none() && !is_symbol(&f.gens[0]) {
        return Err(poly_error("generator must be a Symbol"));
    }
    let c = ctx.core;
    if f.gens.len() > 1 {
        return Err(poly_error(format!(
            "MultivariatePolynomialError: Cannot compute ground roots of {}",
            c.poly_str(f)
        )));
    }
    let (_, fs) = c.poly_factor_list_pub(f)?;
    let mut roots: Vec<(Expr, Value)> = vec![];
    for (g, k) in fs {
        if c.poly_degree(&g, 0) == Some(1) {
            let cs = c.poly_all_coeffs(&g)?;
            let r = c.div(&c.mul([c.integer(-1), cs[1].clone()])?, &cs[0])?;
            let k = Value::int_u64(k as u64);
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
    let (ps, opt) = polify(ctx, a, "nth_power_roots_poly", 1, &[])?;
    let (f, pure) = &ps[0];
    if ctx.poly_of(&a.value(0))?.is_none() && !is_symbol(&f.gens[0]) {
        return Err(poly_error("generator must be a Symbol"));
    }
    let n = ctx.sympify_expr(&a.value(1))?;
    let r = ctx.core.poly_nth_power_roots_poly(f, &n)?;
    Ok(out(ctx, r, *pure, opt.polys() == Some(true)))
}
