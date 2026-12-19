//! The `Poly` idioms of the Risch code: construction from expressions as
//! `Poly(e, *gens)` and `e.as_poly(*gens)` do it, re-generation of a poly
//! (`p.as_poly(*gens)`), and the methods SymPy's code calls on them, with
//! SymPy's automatic domains.
#[allow(unused_imports)]
use crate::prelude::*;
use bela_polytools::prelude::CoefficientDomainContext as _;
use bela_polytools::prelude::OptionsConstructContext as _;
use bela_polytools::prelude::PartfracContext as _;
use bela_polytools::prelude::PolyApiArithmeticContext as _;
use bela_polytools::prelude::PolyApiContext as _;
use bela_polytools::prelude::PolyApiDivisionContext as _;
use bela_polytools::prelude::PolyApiDomainConversionContext as _;
use bela_polytools::prelude::PolyApiGcdContext as _;
use bela_polytools::prelude::PolyApiRepresentationContext as _;
use bela_polytools::prelude::PolyApiResultantsContext as _;
use bela_polytools::prelude::PolyApiTransformsContext as _;
use bela_polytools::prelude::PolyFactorizationContext as _;
use bela_polytools::prelude::PolyMoreContext as _;
use bela_polytools::prelude::PolytoolsFactorContext as _;
use bela_polytools::prelude::RealRootsContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use bela_polys::densebasic as db;
use bela_polys::domain::Dom;

use crate::error::{Error, Result};
use crate::expr::{Context, Expr};
use bela_polytools::poly::Poly;
use bela_polytools::poly::coef_to_expr;
use bela_polytools::poly::poly_err;

/// SymPy's `-oo` as a degree.
pub const NEG_INF: i64 = i64::MIN / 4;

/// `Poly(e, *gens)`: a `PolynomialError` when `e` isn't a polynomial.
pub fn poly(c: &Context, e: &Expr, gens: &[Expr]) -> Result<Poly> {
    validation_poly(c, c.poly_new(e, gens, None)?, false)
}

/// A differential-tower coefficient representation is used only through the
/// original rational-algorithm validation stages. EX storage alone must not
/// authorize coefficient-field cancellation of nonfinite expressions.
fn validation_poly(c: &Context, p: Poly, field: bool) -> Result<Poly> {
    match c.formal_coefficient_validation(std::slice::from_ref(&p), field)? {
        Some(mut polys) => Ok(polys.remove(0)),
        None => Ok(p),
    }
}

/// `Poly(e, *gens, field=True)`.
pub fn poly_field(c: &Context, e: &Expr, gens: &[Expr]) -> Result<Poly> {
    validation_poly(c, c.poly_new_opt(e, gens, None, true)?, true)
}

/// `Poly(e, *gens, domain=dom)`.
pub fn poly_dom(c: &Context, e: &Expr, gens: &[Expr], dom: &Dom) -> Result<Poly> {
    c.poly_new_dom(e, gens, dom)
}

/// `Poly(e, t)` for one generator.
pub fn poly1(c: &Context, e: &Expr, t: &Expr) -> Result<Poly> {
    poly(c, e, std::slice::from_ref(t))
}

/// `Poly(e, t, expand=False)`.
pub fn poly1_noexpand(c: &Context, e: &Expr, t: &Expr) -> Result<Poly> {
    let opts = bela_polytools::options::PolyOpts {
        expand: false,
        ..bela_polytools::options::PolyOpts::with_gens(std::slice::from_ref(t))
    };
    validation_poly(c, c.poly_new_opts(e, &opts)?, false)
}

/// `Poly(n, t)` for an integer.
pub fn poly_int(c: &Context, n: i64, t: &Expr) -> Result<Poly> {
    // Fails only for a generator Poly rejects (SymPy's GeneratorsError for
    // a non-commutative `t`).
    poly1(c, &c.int(n), t)
}

/// `e.as_poly(*gens)`: `None` when `e` isn't a polynomial in `gens`.
pub fn as_poly(c: &Context, e: &Expr, gens: &[Expr]) -> Result<Option<Poly>> {
    match poly(c, e, gens) {
        Ok(p) => Ok(Some(p)),
        Err(Error::Polynomial(_)) => Ok(None),
        Err(e) => Err(e),
    }
}

/// `Poly(p, *gens)` of a poly: reordered when the generators are the same
/// set, rebuilt from its expression otherwise.
pub fn repoly(c: &Context, p: &Poly, gens: &[Expr]) -> Result<Poly> {
    if gens.is_empty() || p.gens.as_slice() == gens {
        return Ok(p.clone());
    }
    let same_set = gens.len() == p.gens.len() && gens.iter().all(|g| p.gens.contains(g));
    if same_set {
        let perm: Vec<usize> = gens
            .iter()
            .map(|g| p.gens.iter().position(|h| h == g).unwrap())
            .collect();
        return Ok(c.poly_reorder(p, &perm));
    }
    poly(c, &c.poly_as_expr(p), gens)
}

/// `p.as_poly(*gens)` of a poly: `None` when it isn't a polynomial there.
pub fn repoly_opt(c: &Context, p: &Poly, gens: &[Expr]) -> Result<Option<Poly>> {
    match repoly(c, p, gens) {
        Ok(p) => Ok(Some(p)),
        Err(Error::Polynomial(_)) => Ok(None),
        Err(e) => Err(e),
    }
}

/// `Poly(p, *gens, field=True)` of a poly.
pub fn repoly_field(c: &Context, p: &Poly, gens: &[Expr]) -> Result<Poly> {
    let same_set = gens.len() == p.gens.len() && gens.iter().all(|g| p.gens.contains(g));
    if gens.is_empty() || same_set {
        let q = repoly(c, p, gens)?;
        return c.poly_to_field(&q);
    }
    poly_field(c, &c.poly_as_expr(p), gens)
}

/// `Poly(p, *gens, domain=dom)` of a poly.
pub fn repoly_dom(c: &Context, p: &Poly, gens: &[Expr], dom: &Dom) -> Result<Poly> {
    let same_set = gens.len() == p.gens.len() && gens.iter().all(|g| p.gens.contains(g));
    if gens.is_empty() || same_set {
        let q = repoly(c, p, gens)?;
        return c.poly_set_domain(&q, dom);
    }
    poly_dom(c, &c.poly_as_expr(p), gens, dom)
}

/// `p.as_expr()`.
pub fn ex(c: &Context, p: &Poly) -> Expr {
    c.poly_as_expr(p)
}

/// `p.degree()` (in the first generator), `NEG_INF` for zero.
pub fn deg(p: &Poly) -> i64 {
    let d = db::dmp_degree_in(&p.rep, 0, p.gens.len() - 1);
    if d < 0 { NEG_INF } else { d as i64 }
}

/// `p.degree(t)`.
pub fn deg_in(p: &Poly, t: &Expr) -> Result<i64> {
    let i = p.gens.iter().position(|g| g == t).ok_or_else(|| {
        Error::Polynomial(format!(
            "a valid generator expected, got {}",
            crate::display::to_str(t)
        ))
    })?;
    let d = db::dmp_degree_in(&p.rep, i, p.gens.len() - 1);
    Ok(if d < 0 { NEG_INF } else { d as i64 })
}

/// `p.LC()`.
pub fn lc(c: &Context, p: &Poly) -> Expr {
    c.poly_lc(p)
}

/// `p.TC()`.
pub fn tc(c: &Context, p: &Poly) -> Expr {
    c.poly_tc(p)
}

/// `p.is_zero`.
pub fn is_zero(c: &Context, p: &Poly) -> bool {
    c.poly_is_zero(p)
}

/// `p.is_one`.
pub fn is_one(p: &Poly) -> bool {
    let u = p.gens.len() - 1;
    db::dmp_one_p(&p.rep, u, &p.dom)
}

/// `p.is_ground`.
pub fn is_ground(p: &Poly) -> bool {
    db::dmp_ground_p(&p.rep, None, p.gens.len() - 1)
}

/// `p.is_monomial`.
pub fn is_monomial(c: &Context, p: &Poly) -> bool {
    is_zero(c, p) || c.poly_terms(p).len() <= 1
}

/// `p.expr.has(*xs)`.
pub fn has_any(c: &Context, p: &Poly, xs: &[Expr]) -> bool {
    let e = ex(c, p);
    xs.iter().any(|x| crate::has(&e, x))
}

/// `p.has(*xs)` (the poly's arguments: its expression and generators).
pub fn has_any_with_gens(c: &Context, p: &Poly, xs: &[Expr]) -> bool {
    has_any(c, p, xs) || p.gens.iter().any(|g| xs.iter().any(|x| crate::has(g, x)))
}

pub fn add(c: &Context, a: &Poly, b: &Poly) -> Result<Poly> {
    c.poly_add(a, b)
}

pub fn sub(c: &Context, a: &Poly, b: &Poly) -> Result<Poly> {
    c.poly_sub(a, b)
}

pub fn mul(c: &Context, a: &Poly, b: &Poly) -> Result<Poly> {
    c.poly_mul2(a, b)
}

pub fn neg(c: &Context, a: &Poly) -> Poly {
    c.poly_neg(a)
}

pub fn pow(c: &Context, a: &Poly, n: usize) -> Poly {
    c.poly_pow(a, n)
}

/// `p*e` for an expression `e` (`_polifyit`: `e` as a poly in `p`'s
/// generators).
pub fn mul_expr(c: &Context, p: &Poly, e: &Expr) -> Result<Poly> {
    let q = if matches!(e.as_number(), Some(crate::number::Number::Integer(_))) {
        poly_dom(c, e, &p.gens, &p.dom)?
    } else {
        poly(c, e, &p.gens)?
    };
    mul(c, p, &q)
}

/// `p + e` for an expression `e`.
pub fn add_expr(c: &Context, p: &Poly, e: &Expr) -> Result<Poly> {
    let q = if matches!(e.as_number(), Some(crate::number::Number::Integer(_))) {
        poly_dom(c, e, &p.gens, &p.dom)?
    } else {
        poly(c, e, &p.gens)?
    };
    add(c, p, &q)
}

pub fn div(c: &Context, a: &Poly, b: &Poly) -> Result<(Poly, Poly)> {
    c.poly_div(a, b)
}

pub fn quo(c: &Context, a: &Poly, b: &Poly) -> Result<Poly> {
    c.poly_quo(a, b)
}

pub fn rem(c: &Context, a: &Poly, b: &Poly) -> Result<Poly> {
    c.poly_rem(a, b)
}

pub fn exquo(c: &Context, a: &Poly, b: &Poly) -> Result<Poly> {
    c.poly_exquo(a, b)
}

pub fn gcd(c: &Context, a: &Poly, b: &Poly) -> Result<Poly> {
    c.poly_gcd2(a, b)
}

pub fn lcm(c: &Context, a: &Poly, b: &Poly) -> Result<Poly> {
    c.poly_lcm2(a, b)
}

/// `a.cancel(b, include=True)`.
pub fn cancel(c: &Context, a: &Poly, b: &Poly) -> Result<(Poly, Poly)> {
    c.poly_cancel_include(a, b)
}

/// `p.diff(t)` (the derivative in generator `t`).
pub fn diff_in(c: &Context, p: &Poly, t: &Expr) -> Result<Poly> {
    let i = p.gens.iter().position(|g| g == t).unwrap_or(0);
    c.poly_diff(p, i, 1)
}

/// `p.to_field()`.
pub fn to_field(c: &Context, p: &Poly) -> Result<Poly> {
    c.poly_to_field(p)
}

/// `p.monic()`.
pub fn monic(c: &Context, p: &Poly) -> Result<Poly> {
    c.poly_monic(p)
}

/// `p.mul_ground(e)`, `p.quo_ground(e)`, `p.exquo_ground(e)`.
pub fn ground(c: &Context, p: &Poly, op: &str, e: &Expr) -> Result<Poly> {
    c.poly_ground_op(p, op, e)
}

/// `p.nth(n)` for a univariate poly, `p.nth(*n)` in general.
pub fn nth(c: &Context, p: &Poly, n: &[usize]) -> Expr {
    c.poly_nth(p, n)
}

/// `p.nth(n)` with a possibly negative or too large `n`: zero there.
pub fn nth1(c: &Context, p: &Poly, n: i64) -> Expr {
    if n < 0 {
        return c.zero();
    }
    nth(c, p, &[n as usize])
}

/// `p.eval(a)` for a univariate poly: an expression.
pub fn eval(c: &Context, p: &Poly, a: &Expr) -> Result<Expr> {
    match c.poly_eval(p, 0, a)? {
        Ok(q) => Ok(ex(c, &q)),
        Err(e) => Ok(e),
    }
}

/// `p.sqf_list_include()`: the square-free factors with the content in
/// the first one.
pub fn sqf_list_include(c: &Context, p: &Poly) -> Result<Vec<(Poly, usize)>> {
    let u = p.gens.len() - 1;
    let fs = bela_polys::sqfreetools::dmp_sqf_list_include(&p.rep, u, &p.dom, false)
        .map_err(poly_err)?;
    Ok(fs.into_iter().map(|(g, k)| (c.poly_per(p, g), k)).collect())
}

/// `p.sqf_list_include(all=True)`.
pub fn sqf_list_include_all(c: &Context, p: &Poly) -> Result<Vec<(Poly, usize)>> {
    let u = p.gens.len() - 1;
    let fs = bela_polys::sqfreetools::dmp_sqf_list_include(&p.rep, u, &p.dom, true)
        .map_err(poly_err)?;
    Ok(fs.into_iter().map(|(g, k)| (c.poly_per(p, g), k)).collect())
}

/// `f.resultant(g, includePRS=True)`: the resultant (an expression for
/// univariate polys) and the subresultant sequence.
pub fn resultant_prs(c: &Context, f: &Poly, g: &Poly) -> Result<(Expr, Vec<Poly>)> {
    let (f, g) = c.poly_unify(f, g)?;
    if is_zero(c, &f) || is_zero(c, &g) {
        let z = coef_to_expr(c, &f.dom.zero());
        return Ok((z, vec![]));
    }
    let prs = c.poly_subresultants(&f, &g)?;
    let r = match c.poly_resultant(&f, &g)? {
        Ok(p) => ex(c, &p),
        Err(e) => e,
    };
    Ok((r, prs))
}

/// `p.terms()` as `(monomial, coefficient)`, highest first.
pub fn terms(c: &Context, p: &Poly) -> Vec<(Vec<usize>, Expr)> {
    c.poly_terms(p)
}

/// `p.coeffs()`.
pub fn coeffs(c: &Context, p: &Poly) -> Vec<Expr> {
    terms(c, p).into_iter().map(|(_, e)| e).collect()
}

/// `Poly(dict(zip(monoms, coeffs)), *gens)`.
pub fn from_terms(c: &Context, ts: &[(Vec<usize>, Expr)], gens: &[Expr]) -> Result<Poly> {
    let e = c.add_(
        ts.iter()
            .map(|(m, k)| {
                let mut f = vec![k.clone()];
                for (g, &n) in gens.iter().zip(m) {
                    if n > 0 {
                        f.push(c.pow_(g, &c.int(n as i64)));
                    }
                }
                c.mul_(f)
            })
            .collect(),
    );
    poly(c, &e, gens)
}

/// `p.real_roots()` with multiplicities repeated.
pub fn real_roots(c: &Context, p: &Poly) -> Result<Vec<Expr>> {
    let rs = c.poly_real_roots(p)?;
    let mut out = vec![];
    for (r, k) in rs {
        for _ in 0..k {
            out.push(r.clone());
        }
    }
    Ok(out)
}

/// `p.replace(old, new)`: generator `old` renamed `new`.
pub fn replace_gen(c: &Context, p: &Poly, old: &Expr, new: &Expr) -> Poly {
    let gens = p
        .gens
        .iter()
        .map(|g| if g == old { new.clone() } else { g.clone() })
        .collect();
    c.poly_with_gens(p, gens)
}
