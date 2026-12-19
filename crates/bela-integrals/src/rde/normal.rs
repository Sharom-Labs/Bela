//! Weak normalization and the normal part of the denominator.
#[allow(unused_imports)]
use crate::prelude::*;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use crate::expr::{Context, Expr};
use crate::number::Number;
use bela_polytools::poly::Poly;

use crate::risch::basics::{derivation, gcdex_diophantine};
use crate::risch::poly as P;
use crate::risch::split::{Frac, splitfactor};
use crate::risch::{DiffExt, RResult, RischError};

/// `weak_normalizer(a, d, DE, z)`: `(q, f - Dq/q)` with `f - Dq/q`
/// weakly normalized with respect to `t`.
pub fn weak_normalizer(
    c: &Context,
    a: &Poly,
    d: &Poly,
    de: &mut DiffExt,
    z: Option<&Expr>,
) -> RResult<(Poly, Frac)> {
    let z = crate::given_or_dummy(c, z, "z")?;
    let t = de.t.clone();
    let ts = std::slice::from_ref(&t);
    let (dn, _ds) = splitfactor(c, d, de, false, None)?;
    let g = P::gcd(c, &dn, &P::diff_in(c, &dn, &t)?)?;
    let d_sqf_part = P::quo(c, &dn, &g)?;
    let d1 = P::quo(c, &d_sqf_part, &P::gcd(c, &d_sqf_part, &g)?)?;
    let (_a1, _b) = gcdex_diophantine(
        c,
        &P::repoly(c, &P::quo(c, d, &d1)?, ts)?,
        &P::repoly(c, &d1, ts)?,
        &P::repoly(c, a, ts)?,
    )?;
    let dd1 = derivation(c, &d1, de, false)?;
    let lhs = P::repoly(
        c,
        &P::sub(c, a, &P::mul(c, &P::poly1(c, &z, &t)?, &dd1)?)?,
        ts,
    )?;
    let r = match c.poly_resultant(&lhs, &P::repoly(c, &d1, ts)?)? {
        Ok(p) => P::ex(c, &p),
        Err(e) => e,
    };
    let r = P::poly1(c, &r, &z)?;
    if !P::has_any(c, &r, std::slice::from_ref(&z)) {
        return Ok((P::poly_int(c, 1, &t)?, (a.clone(), d.clone())));
    }
    let nn: Vec<Expr> = P::real_roots(c, &r)?
        .into_iter()
        .filter(|i| match i.as_number() {
            Some(Number::Integer(k)) => !k.is_negative() && !k.is_zero(),
            _ => false,
        })
        .collect();
    let mut q = P::poly_int(c, 1, &t)?;
    for n in &nn {
        let g = P::gcd(
            c,
            &P::sub(c, a, &P::mul(c, &P::poly1(c, n, &t)?, &dd1)?)?,
            &d1,
        )?;
        q = P::mul(c, &q, &g)?;
    }
    let dq = derivation(c, &q, de, false)?;
    let sn = P::sub(c, &P::mul(c, &q, a)?, &P::mul(c, d, &dq)?)?;
    let sd = P::mul(c, &q, d)?;
    let (sn, sd) = P::cancel(c, &sn, &sd)?;
    Ok((q, (sn, sd)))
}

/// `normal_denom(fa, fd, ga, gd, DE)`: `(a, b, c, h)` with `q = y*h`
/// solving `a*Dq + b*q == c` for any solution `y` of `Dy + f*y == g`.
pub fn normal_denom(
    c: &Context,
    fa: &Poly,
    fd: &Poly,
    ga: &Poly,
    gd: &Poly,
    de: &mut DiffExt,
) -> RResult<(Poly, Frac, Frac, Poly)> {
    let t = de.t.clone();
    let (dn, _ds) = splitfactor(c, fd, de, false, None)?;
    let (en, _es) = splitfactor(c, gd, de, false, None)?;
    let p = P::gcd(c, &dn, &en)?;
    let h = P::quo(
        c,
        &P::gcd(c, &en, &P::diff_in(c, &en, &t)?)?,
        &P::gcd(c, &p, &P::diff_in(c, &p, &t)?)?,
    )?;
    let a = P::mul(c, &dn, &h)?;
    let cc = P::mul(c, &a, &h)?;
    if !P::is_zero(c, &P::div(c, &cc, &en)?.1) {
        return Err(RischError::NonElementary);
    }
    let ca = P::mul(c, &cc, ga)?;
    let (ca, cd) = P::cancel(c, &ca, gd)?;
    let ba = P::sub(
        c,
        &P::mul(c, &a, fa)?,
        &P::mul(c, &P::mul(c, &dn, &derivation(c, &h, de, false)?)?, fd)?,
    )?;
    let (ba, bd) = P::cancel(c, &ba, fd)?;
    Ok((a, (ba, bd), (ca, cd), h))
}
