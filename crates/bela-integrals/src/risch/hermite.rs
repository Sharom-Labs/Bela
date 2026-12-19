//! Hermite reduction (Mack's linear version) and polynomial reduction.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::error::Result;
use crate::expr::Context;
use bela_polytools::poly::Poly;

use super::basics::{derivation, gcdex_diophantine};
use super::extension::DiffExt;
use super::poly as P;
use super::split::{Frac, canonical_representation};

/// `hermite_reduce(a, d, DE)`: `(g, h, r)` with `a/d = Dg + h + r`, `h`
/// simple and `r` reduced.
pub fn hermite_reduce(
    c: &Context,
    a: &Poly,
    d: &Poly,
    de: &mut DiffExt,
) -> Result<(Frac, Frac, Frac)> {
    let t = de.t.clone();
    let ts = std::slice::from_ref(&t);
    let monic = |a: &Poly, d: &Poly| -> Result<(Poly, Poly)> {
        let l = P::poly(c, &c.div_(&c.one(), &P::lc(c, d)), ts)?;
        Ok((P::mul(c, a, &l)?, P::mul(c, d, &l)?))
    };
    let (a, d) = monic(a, d)?;
    let (fp, fs, fnn) = canonical_representation(c, &a, &d, de)?;
    let (mut a, d) = monic(&fnn.0, &fnn.1)?;
    let mut ga = P::poly_int(c, 0, &t)?;
    let mut gd = P::poly_int(c, 1, &t)?;
    let dd = derivation(c, &d, de, false)?;
    let mut dm = P::repoly(
        c,
        &P::gcd(c, &P::to_field(c, &d)?, &P::to_field(c, &dd)?)?,
        ts,
    )?;
    let (ds, _) = P::div(c, &d, &dm)?;
    while P::deg_in(&dm, &t)? > 0 {
        let ddm = derivation(c, &dm, de, false)?;
        let dm2 = P::gcd(c, &P::to_field(c, &dm)?, &P::to_field(c, &ddm)?)?;
        let (dms, _) = P::div(c, &dm, &dm2)?;
        let ds_ddm = P::mul(c, &ds, &ddm)?;
        let (ds_ddm_dm, _) = P::div(c, &ds_ddm, &dm)?;
        let (b, cc) = gcdex_diophantine(
            c,
            &P::neg(c, &P::repoly(c, &ds_ddm_dm, ts)?),
            &P::repoly(c, &dms, ts)?,
            &P::repoly(c, &a, ts)?,
        )?;
        let (b, cc) = (P::repoly(c, &b, ts)?, P::repoly(c, &cc, ts)?);
        let db = P::repoly(c, &derivation(c, &b, de, false)?, ts)?;
        let (ds_dms, _) = P::div(c, &ds, &dms)?;
        a = P::sub(
            c,
            &P::repoly(c, &cc, ts)?,
            &P::repoly(c, &P::mul(c, &db, &ds_dms)?, ts)?,
        )?;
        ga = P::add(c, &P::mul(c, &ga, &dm)?, &P::mul(c, &b, &gd)?)?;
        gd = P::mul(c, &gd, &dm)?;
        (ga, gd) = P::cancel(c, &ga, &gd)?;
        dm = dm2;
    }
    let (q, r) = P::div(c, &a, &ds)?;
    let (ga, gd) = P::cancel(c, &ga, &gd)?;
    let (r, d) = P::cancel(c, &r, &ds)?;
    let rra = P::add(
        c,
        &P::add(c, &P::mul(c, &q, &fs.1)?, &P::mul(c, &fp, &fs.1)?)?,
        &fs.0,
    )?;
    let (rra, rrd) = P::cancel(c, &rra, &fs.1)?;
    Ok(((ga, gd), (r, d), (rra, rrd)))
}

/// `polynomial_reduce(p, DE)`: `(q, r)` with `p = Dq + r` and
/// `deg(r) < deg_t(Dt)`.
pub fn polynomial_reduce(c: &Context, p: &Poly, de: &mut DiffExt) -> Result<(Poly, Poly)> {
    let t = de.t.clone();
    let ts = std::slice::from_ref(&t);
    let mut q = P::poly_int(c, 0, &t)?;
    let mut p = p.clone();
    let dd = de.d.clone();
    while P::deg_in(&p, &t)? >= P::deg_in(&dd, &t)? {
        let m = P::deg_in(&p, &t)? - P::deg_in(&dd, &t)? + 1;
        let lcp = P::lc(c, &P::repoly(c, &p, ts)?);
        let coef = c.div_(&lcp, &c.mul_(vec![c.int(m), P::lc(c, &dd)]));
        let q0 = P::mul(
            c,
            &P::poly(c, &c.pow_(&t, &c.int(m)), ts)?,
            &P::poly(c, &coef, ts)?,
        )?;
        q = P::add(c, &q, &q0)?;
        p = P::sub(c, &p, &derivation(c, &q0, de, false)?)?;
    }
    Ok((q, p))
}
