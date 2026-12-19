//! The normal and special parts of the denominator for the parametric
//! problem, and `real_imag`.
#[allow(unused_imports)]
use crate::prelude::*;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use crate::expr::{Context, Expr};
use bela_polytools::poly::Poly;

use crate::rde::order::{ord_sub, order_at};
use crate::rde::special::{case_arg, special_denom_cancel_bound};
use crate::risch::basics::derivation;
use crate::risch::poly as P;
use crate::risch::split::{Frac, splitfactor};
use crate::risch::{Case, DiffExt, RResult, RischError, not_impl, value_error};

/// `prde_normal_denom(fa, fd, G, DE)`: `(a, b, G, h)`.
pub fn prde_normal_denom(
    c: &Context,
    fa: &Poly,
    fd: &Poly,
    g: &[Frac],
    de: &mut DiffExt,
) -> RResult<(Poly, Frac, Vec<Frac>, Poly)> {
    let t = de.t.clone();
    let (dn, _ds) = splitfactor(c, fd, de, false, None)?;
    let mut gd = P::poly_int(c, 1, &t)?;
    for (_, d) in g {
        gd = P::lcm(c, &gd, d)?;
    }
    let (en, _es) = splitfactor(c, &gd, de, false, None)?;
    let p = P::gcd(c, &dn, &en)?;
    let h = P::quo(
        c,
        &P::gcd(c, &en, &P::diff_in(c, &en, &t)?)?,
        &P::gcd(c, &p, &P::diff_in(c, &p, &t)?)?,
    )?;
    let a = P::mul(c, &dn, &h)?;
    let cc = P::mul(c, &a, &h)?;
    let ba = P::sub(
        c,
        &P::mul(c, &a, fa)?,
        &P::mul(c, &P::mul(c, &dn, &derivation(c, &h, de, false)?)?, fd)?,
    )?;
    let (ba, bd) = P::cancel(c, &ba, fd)?;
    let g = g
        .iter()
        .map(|(ga, gd)| P::cancel(c, &P::mul(c, &cc, ga)?, gd))
        .collect::<crate::error::Result<Vec<_>>>()?;
    Ok((a, (ba, bd), g, h))
}

/// `real_imag(ba, bd, gen)`: the real and imaginary parts of `ba/bd` at
/// `gen = sqrt(-1)`, as `(real numerator, imaginary numerator, denominator)`.
pub fn real_imag(
    c: &Context,
    ba: &Poly,
    bd: &Poly,
    gn: &Expr,
) -> crate::Result<(Poly, Poly, Poly)> {
    let gs = std::slice::from_ref(gn);
    let parts = |p: &Poly| -> crate::Result<(Expr, Expr)> {
        // The source calls p.as_poly(gen).as_dict(): failed polynomial
        // conversion produces None, and the following attribute read fails.
        let p = P::repoly_opt(c, p, gs)?.ok_or_else(|| {
            crate::Error::Attribute("'NoneType' object has no attribute 'as_dict'".into())
        })?;
        let (mut re, mut im) = (vec![c.zero()], vec![c.zero()]);
        for (k, v) in c.poly_as_dict(&p) {
            match k[0] % 4 {
                0 => re.push(v),
                1 => im.push(v),
                2 => re.push(c.neg_(&v)),
                _ => im.push(c.neg_(&v)),
            }
        }
        Ok((sum_left(c, re), sum_left(c, im)))
    };
    let (bdr, bdi) = parts(bd)?;
    let (bar, bai) = parts(ba)?;
    let num_re = c.add_(vec![
        c.mul_(vec![bar.clone(), bdr.clone()]),
        c.mul_(vec![bai.clone(), bdi.clone()]),
    ]);
    let num_im = c.add_(vec![
        c.mul_(vec![bai, bdr.clone()]),
        c.neg_(&c.mul_(vec![bar, bdi.clone()])),
    ]);
    let den = c.add_(vec![
        c.mul_(vec![bdr.clone(), bdr]),
        c.mul_(vec![bdi.clone(), bdi]),
    ]);
    let need = |e: &Expr| -> crate::Result<Poly> { P::poly(c, e, gs) };
    Ok((need(&num_re)?, need(&num_im)?, need(&den)?))
}

/// `sum(xs)` from Python's start value 0, one term at a time.
fn sum_left(c: &Context, xs: Vec<Expr>) -> Expr {
    let mut acc = c.zero();
    for x in xs {
        acc = c.add_(vec![acc, x]);
    }
    acc
}

/// `prde_special_denom(a, ba, bd, G, DE, case)`: `(A, B, G, h)`.
pub fn prde_special_denom(
    c: &Context,
    a: &Poly,
    ba: &Poly,
    bd: &Poly,
    g: &[Frac],
    de: &mut DiffExt,
    case: Option<&str>,
) -> RResult<(Poly, Poly, Vec<Frac>, Poly)> {
    let t = de.t.clone();
    let case = case_arg(de, case)?;
    let tan = || c.add_(vec![c.pow_(&t, &c.int(2)), c.one()]);
    let p = match case {
        Ok(Case::Exp) => P::poly1(c, &t, &t)?,
        Ok(Case::Tan) => P::poly1(c, &tan(), &t)?,
        Ok(Case::Primitive | Case::Base) => {
            let b = P::quo(c, ba, bd)?;
            return Ok((a.clone(), b, g.to_vec(), P::poly_int(c, 1, &t)?));
        }
        Ok(other @ (Case::OtherLinear | Case::OtherNonlinear)) => {
            return Err(not_impl(format!(
                "The {} case is not implemented in prde_special_denom().",
                other.name()
            )));
        }
        Err(s) => return Err(bad_case(&s)),
    };
    let case = case.unwrap();
    let nb = ord_sub(order_at(c, ba, &p, &t)?, order_at(c, bd, &p, &t)?);
    let mut nc = i64::MAX;
    for (ga, gd) in g {
        nc = nc.min(ord_sub(order_at(c, ga, &p, &t)?, order_at(c, gd, &p, &t)?));
    }
    let mut n = 0.min(ord_sub(nc, 0.min(nb)));
    if nb == 0 {
        n = special_denom_cancel_bound(c, a, ba, bd, n, de, case)?;
    }
    let big_n = 0.max(-nb);
    let pn_big = P::pow(c, &p, big_n as usize);
    let pn = P::pow(c, &p, (-n) as usize);
    let aa = P::mul(c, a, &pn_big)?;
    let b1 = P::mul(c, ba, &P::quo(c, &pn_big, bd)?)?;
    let dp = P::quo(c, &derivation(c, &p, de, false)?, &p)?;
    let b2 = P::mul(
        c,
        &P::mul(c, &P::mul(c, &P::poly_int(c, n, &t)?, a)?, &dp)?,
        &pn_big,
    )?;
    let b = P::add(c, &b1, &b2)?;
    let g = g
        .iter()
        .map(|(ga, gd)| P::cancel(c, &P::mul(c, &P::mul(c, ga, &pn_big)?, &pn)?, gd))
        .collect::<crate::error::Result<Vec<_>>>()?;
    Ok((aa, b, g, pn))
}

fn bad_case(s: &str) -> RischError {
    value_error(format!(
        "case must be one of {{'exp', 'tan', 'primitive', 'base', 'other_linear', 'other_nonlinear'}}, not {s}."
    ))
}
