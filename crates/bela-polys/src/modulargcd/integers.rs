//! Brown's modular gcd of polynomials over `ZZ`: `modgcd_univariate`,
//! `modgcd_bivariate` and `modgcd_multivariate`.

use num_bigint::BigInt;
use num_traits::{One as _, Zero as _};

use super::{
    Cofactors, crt_multivariate, crt_sym, divides, eval_int, floordiv, gf_gcd, interpolate,
    lc_negative, lc_y, mul_int, nextprime, primitive_p, swap, trivial_gcd, trunc, zz,
};
use crate::domain::{Coef, Dom, PResult, PolyError};
use crate::rings::SPoly;

/// SymPy's `assert f.ring == g.ring and f.ring.domain.is_ZZ`.
fn require_zz(f: &SPoly, g: &SPoly) -> PResult<()> {
    if f.ring != g.ring || f.ring.dom != Dom::ZZ {
        return Err(PolyError::Other("AssertionError: ".into()));
    }
    Ok(())
}

/// The univariate and bivariate algorithms need that many generators.
fn require_ngens(f: &SPoly, n: usize) -> PResult<()> {
    if f.ring.ngens() != n {
        return Err(PolyError::Value(format!(
            "expected a polynomial in {n} generator{}",
            if n == 1 { "" } else { "s" }
        )));
    }
    Ok(())
}

/// `ZZ.gcd(a, b)` of two coefficients.
fn gcd(a: &Coef, b: &Coef) -> BigInt {
    Dom::ZZ.gcd(a, b).as_int().clone()
}

/// The answer `(h * ch, f*(cf//ch), g*(cg//ch))`, with `ch`'s sign that
/// of `h.LC`.
fn finish(
    h: &SPoly,
    fquo: &SPoly,
    gquo: &SPoly,
    cf: &BigInt,
    cg: &BigInt,
    ch: &BigInt,
) -> PResult<Cofactors> {
    let ch = if lc_negative(h) { -ch } else { ch.clone() };
    Ok((
        mul_int(h, &ch)?,
        mul_int(fquo, &floordiv(cf, &ch))?,
        mul_int(gquo, &floordiv(cg, &ch))?,
    ))
}

/// The primitive parts of `f` and `g`, their contents and the gcd of
/// those.
fn primitives(f: &SPoly, g: &SPoly) -> PResult<(BigInt, SPoly, BigInt, SPoly, BigInt)> {
    let (cf, f) = f.primitive()?;
    let (cg, g) = g.primitive()?;
    let ch = gcd(&cf, &cg);
    Ok((cf.as_int().clone(), f, cg.as_int().clone(), g, ch))
}

/// The next prime after `p` not dividing `bad`.
fn good_prime(p: u64, bad: &BigInt) -> u64 {
    let mut p = nextprime(p);
    while divides(p, bad) {
        p = nextprime(p);
    }
    p
}

/// `_degree_bound_univariate(f, g)`.
fn degree_bound_univariate(f: &SPoly, g: &SPoly) -> PResult<i64> {
    let gamma = gcd(&f.lc(), &g.lc());
    let p = good_prime(1, &gamma);
    let hp = gf_gcd(f, g, p)?;
    Ok(hp.degree(0))
}

/// `_chinese_remainder_reconstruction_univariate(hp, hq, p, q)`.
fn crt_univariate(hp: &SPoly, hq: &SPoly, p: &BigInt, q: &BigInt) -> SPoly {
    let n = hp.degree(0);
    let zero = BigInt::zero();
    let coeff = |h: &SPoly, i: usize| {
        h.terms
            .get(&vec![i])
            .map_or(zero.clone(), |c| c.as_int().clone())
    };
    SPoly::from_terms(
        &hp.ring,
        (0..=n).map(|i| {
            let i = i as usize;
            (vec![i], zz(crt_sym(&coeff(hp, i), &coeff(hq, i), p, q)))
        }),
    )
}

/// `modgcd_univariate(f, g)`: `(h, cff, cfg)` with `h` the gcd of the
/// univariate `f` and `g` over `ZZ`.
pub fn modgcd_univariate(f: &SPoly, g: &SPoly) -> PResult<Cofactors> {
    require_zz(f, g)?;
    if let Some(r) = trivial_gcd(f, g) {
        return Ok(r);
    }
    // SymPy also accepts a zero-generator ring here: both operands are
    // constants, whose cofactors are ordinary ground cofactors.
    if f.ring.ngens() == 0 {
        return f.cofactors(g);
    }
    require_ngens(f, 1)?;
    let ring = &f.ring;
    let (cf, f, cg, g, ch) = primitives(f, g)?;
    let mut bound = degree_bound_univariate(&f, &g)?;
    if bound == 0 {
        return Ok((
            SPoly::ground(ring, zz(ch.clone())),
            mul_int(&f, &floordiv(&cf, &ch))?,
            mul_int(&g, &floordiv(&cg, &ch))?,
        ));
    }
    let gamma = gcd(&f.lc(), &g.lc());
    let mut m = BigInt::one();
    let mut p = 1u64;
    let mut hlastm = SPoly::zero(ring);
    loop {
        p = good_prime(p, &gamma);
        let hp = gf_gcd(&f, &g, p)?;
        let deghp = hp.degree(0);
        if deghp > bound {
            continue;
        } else if deghp < bound {
            m = BigInt::one();
            bound = deghp;
            continue;
        }
        let hp = trunc(&mul_int(&hp, &gamma)?, p)?;
        if m.is_one() {
            m = BigInt::from(p);
            hlastm = hp;
            continue;
        }
        let hm = crt_univariate(&hp, &hlastm, &BigInt::from(p), &m);
        m *= p;
        if hm != hlastm {
            hlastm = hm;
            continue;
        }
        let h = hm.quo_ground(&hm.content())?;
        let (fquo, frem) = f.div(&h)?;
        let (gquo, grem) = g.div(&h)?;
        if frem.is_zero() && grem.is_zero() {
            return finish(&h, &fquo, &gquo, &cf, &cg, &ch);
        }
    }
}

/// `_degree_bound_bivariate(f, g)`: `(xbound, ycontbound)`.
fn degree_bound_bivariate(f: &SPoly, g: &SPoly) -> PResult<(i64, i64)> {
    let gamma1 = gcd(&f.lc(), &g.lc());
    let gamma2 = gcd(&swap(f, 1).lc(), &swap(g, 1).lc());
    let badprimes = gamma1 * gamma2;
    let p = good_prime(1, &badprimes);
    let (contfp, fp) = primitive_p(&trunc(f, p)?, p)?;
    let (contgp, gp) = primitive_p(&trunc(g, p)?, p)?;
    let conthp = gf_gcd(&contfp, &contgp, p)?;
    let ycontbound = conthp.degree(0);
    let delta = gf_gcd(&lc_y(&fp), &lc_y(&gp), p)?;
    for a in 0..p {
        if divides(p, &eval_int(&delta, a)) {
            continue;
        }
        let fpa = trunc(&fp.evaluate_in(1, &zz(a)), p)?;
        let gpa = trunc(&gp.evaluate_in(1, &zz(a)), p)?;
        let hpa = gf_gcd(&fpa, &gpa, p)?;
        return Ok((hpa.degree(0), ycontbound));
    }
    Ok((fp.degree(0).min(gp.degree(0)), ycontbound))
}

/// `modgcd_bivariate(f, g)`: `(h, cff, cfg)` for `f` and `g` in
/// `ZZ[x, y]`.
pub fn modgcd_bivariate(f: &SPoly, g: &SPoly) -> PResult<Cofactors> {
    require_zz(f, g)?;
    if let Some(r) = trivial_gcd(f, g) {
        return Ok(r);
    }
    require_ngens(f, 2)?;
    let ring = &f.ring;
    let (cf, f, cg, g, ch) = primitives(f, g)?;
    let trivial = || -> PResult<Cofactors> {
        Ok((
            SPoly::ground(ring, zz(ch.clone())),
            mul_int(&f, &floordiv(&cf, &ch))?,
            mul_int(&g, &floordiv(&cg, &ch))?,
        ))
    };
    let (mut xbound, mut ycontbound) = degree_bound_bivariate(&f, &g)?;
    if xbound == 0 && ycontbound == 0 {
        return trivial();
    }
    let fswap = swap(&f, 1);
    let gswap = swap(&g, 1);
    let degyf = fswap.degree(0);
    let degyg = gswap.degree(0);
    let (mut ybound, xcontbound) = degree_bound_bivariate(&fswap, &gswap)?;
    if ybound == 0 && xcontbound == 0 {
        return trivial();
    }
    let gamma1 = gcd(&f.lc(), &g.lc());
    let gamma2 = gcd(&fswap.lc(), &gswap.lc());
    let badprimes = &gamma1 * gamma2;
    let mut m = BigInt::one();
    let mut p = 1u64;
    let mut hlastm = SPoly::zero(ring);
    loop {
        p = good_prime(p, &badprimes);
        let (contfp, fp) = primitive_p(&trunc(&f, p)?, p)?;
        let (contgp, gp) = primitive_p(&trunc(&g, p)?, p)?;
        let conthp = gf_gcd(&contfp, &contgp, p)?;
        let degconthp = conthp.degree(0);
        if degconthp > ycontbound {
            continue;
        } else if degconthp < ycontbound {
            m = BigInt::one();
            ycontbound = degconthp;
            continue;
        }
        let delta = gf_gcd(&lc_y(&fp), &lc_y(&gp), p)?;
        let degcontfp = contfp.degree(0);
        let degcontgp = contgp.degree(0);
        let degdelta = delta.degree(0);
        let n_ = (degyf - degcontfp)
            .min(degyg - degcontgp)
            .min(ybound - ycontbound + degdelta)
            + 1;
        if (p as i64) < n_ {
            continue;
        }
        let mut n = 0;
        let mut evalpoints = vec![];
        let mut hpeval = vec![];
        let mut unlucky = false;
        for a in 0..p {
            let deltaa = eval_int(&delta, a);
            if divides(p, &deltaa) {
                continue;
            }
            let fpa = trunc(&fp.evaluate_in(1, &zz(a)), p)?;
            let gpa = trunc(&gp.evaluate_in(1, &zz(a)), p)?;
            let hpa = gf_gcd(&fpa, &gpa, p)?;
            let deghpa = hpa.degree(0);
            if deghpa > xbound {
                continue;
            } else if deghpa < xbound {
                m = BigInt::one();
                xbound = deghpa;
                unlucky = true;
                break;
            }
            evalpoints.push(a);
            hpeval.push(trunc(&mul_int(&hpa, &deltaa)?, p)?);
            n += 1;
            if n == n_ {
                break;
            }
        }
        if unlucky || n < n_ {
            continue;
        }
        let hp = interpolate(&evalpoints, &hpeval, ring, 1, p, false)?;
        let hp = primitive_p(&hp, p)?.1.mul(&conthp.set_ring(ring)?);
        let degyhp = hp.degree(1);
        if degyhp > ybound {
            continue;
        }
        if degyhp < ybound {
            m = BigInt::one();
            ybound = degyhp;
            continue;
        }
        let hp = trunc(&mul_int(&hp, &gamma1)?, p)?;
        if m.is_one() {
            m = BigInt::from(p);
            hlastm = hp;
            continue;
        }
        let hm = crt_multivariate(&hp, &hlastm, &BigInt::from(p), &m)?;
        m *= p;
        if hm != hlastm {
            hlastm = hm;
            continue;
        }
        let h = hm.quo_ground(&hm.content())?;
        let (fquo, frem) = f.div(&h)?;
        let (gquo, grem) = g.div(&h)?;
        if frem.is_zero() && grem.is_zero() {
            return finish(&h, &fquo, &gquo, &cf, &cg, &ch);
        }
    }
}

/// What `_modgcd_multivariate_p` finds: the gcd, nothing for an unlucky
/// prime or evaluation, or `ModularGCDFailed` for a degree bound lowered.
enum Mp {
    Gcd(SPoly),
    Unlucky,
    Failed,
}

/// `_modgcd_multivariate_p(f, g, p, degbound, contbound)`: the gcd in
/// `Z_p[x_0, ..., x_{k-1}]`, up to a constant, by evaluating and
/// interpolating the last generator.
fn modgcd_multivariate_p(
    f: &SPoly,
    g: &SPoly,
    p: u64,
    degbound: &mut [i64],
    contbound: &mut [i64],
) -> PResult<Mp> {
    let ring = &f.ring;
    let k = ring.ngens();
    if k == 1 {
        let h = trunc(&gf_gcd(f, g, p)?, p)?;
        let degh = h.degree(0);
        if degh > degbound[0] {
            return Ok(Mp::Unlucky);
        }
        if degh < degbound[0] {
            degbound[0] = degh;
            return Ok(Mp::Failed);
        }
        return Ok(Mp::Gcd(h));
    }
    let degyf = f.degree(k - 1);
    let degyg = g.degree(k - 1);
    let (contf, f) = primitive_p(f, p)?;
    let (contg, g) = primitive_p(g, p)?;
    let conth = gf_gcd(&contf, &contg, p)?;
    let degcontf = contf.degree(0);
    let degcontg = contg.degree(0);
    let degconth = conth.degree(0);
    if degconth > contbound[k - 1] {
        return Ok(Mp::Unlucky);
    }
    if degconth < contbound[k - 1] {
        contbound[k - 1] = degconth;
        return Ok(Mp::Failed);
    }
    let delta = gf_gcd(&lc_y(&f), &lc_y(&g), p)?;
    let mut evaltest = delta.clone();
    for i in 0..k - 1 {
        evaltest = evaltest.mul(&gf_gcd(&lc_y(&swap(&f, i)), &lc_y(&swap(&g, i)), p)?);
    }
    let degdelta = delta.degree(0);
    let n_ = (degyf - degcontf)
        .min(degyg - degcontg)
        .min(degbound[k - 1] - contbound[k - 1] + degdelta)
        + 1;
    if (p as i64) < n_ {
        return Ok(Mp::Unlucky);
    }
    let mut n = 0;
    let mut d = 0;
    let mut evalpoints = vec![];
    let mut heval = vec![];
    for a in super::random_points(p, k as u64) {
        if divides(p, &eval_int(&evaltest, a)) {
            continue;
        }
        let deltaa = super::modp(&eval_int(&delta, a), p);
        let fa = trunc(&f.evaluate_in(k - 1, &zz(a)), p)?;
        let ga = trunc(&g.evaluate_in(k - 1, &zz(a)), p)?;
        let ha = match modgcd_multivariate_p(&fa, &ga, p, degbound, contbound)? {
            Mp::Gcd(ha) => ha,
            Mp::Failed => return Ok(Mp::Failed),
            Mp::Unlucky => {
                d += 1;
                if d > n {
                    return Ok(Mp::Unlucky);
                }
                continue;
            }
        };
        if ha.is_ground() {
            return Ok(Mp::Gcd(trunc(&conth.set_ring(ring)?, p)?));
        }
        evalpoints.push(a);
        heval.push(trunc(&mul_int(&ha, &BigInt::from(deltaa))?, p)?);
        n += 1;
        if n == n_ {
            let h = interpolate(&evalpoints, &heval, ring, k - 1, p, false)?;
            let h = primitive_p(&h, p)?.1.mul(&conth.set_ring(ring)?);
            let degyh = h.degree(k - 1);
            if degyh > degbound[k - 1] {
                return Ok(Mp::Unlucky);
            }
            if degyh < degbound[k - 1] {
                degbound[k - 1] = degyh;
                return Ok(Mp::Failed);
            }
            return Ok(Mp::Gcd(h));
        }
    }
    Ok(Mp::Unlucky)
}

/// `modgcd_multivariate(f, g)`: `(h, cff, cfg)` for `f` and `g` in
/// `ZZ[x_0, ..., x_{k-1}]`.
pub fn modgcd_multivariate(f: &SPoly, g: &SPoly) -> PResult<Cofactors> {
    require_zz(f, g)?;
    if let Some(r) = trivial_gcd(f, g) {
        return Ok(r);
    }
    let ring = &f.ring;
    let k = ring.ngens();
    let (cf, f, cg, g, ch) = primitives(f, g)?;
    let gamma = gcd(&f.lc(), &g.lc());
    let mut badprimes = BigInt::one();
    for i in 0..k {
        badprimes *= gcd(&swap(&f, i).lc(), &swap(&g, i).lc());
    }
    let (fd, gd) = (
        f.degrees().unwrap_or_default(),
        g.degrees().unwrap_or_default(),
    );
    let mut degbound: Vec<i64> = fd
        .iter()
        .zip(&gd)
        .map(|(a, b)| (*a.min(b)) as i64)
        .collect();
    let mut contbound = degbound.clone();
    let mut m = BigInt::one();
    let mut p = 1u64;
    let mut hlastm = SPoly::zero(ring);
    loop {
        p = good_prime(p, &badprimes);
        let fp = trunc(&f, p)?;
        let gp = trunc(&g, p)?;
        let hp = match modgcd_multivariate_p(&fp, &gp, p, &mut degbound, &mut contbound)? {
            Mp::Gcd(hp) => hp,
            Mp::Failed => {
                m = BigInt::one();
                continue;
            }
            Mp::Unlucky => continue,
        };
        let hp = trunc(&mul_int(&hp, &gamma)?, p)?;
        if m.is_one() {
            m = BigInt::from(p);
            hlastm = hp;
            continue;
        }
        let hm = crt_multivariate(&hp, &hlastm, &BigInt::from(p), &m)?;
        m *= p;
        if hm != hlastm {
            hlastm = hm;
            continue;
        }
        let h = hm.primitive()?.1;
        let (fquo, frem) = f.div(&h)?;
        let (gquo, grem) = g.div(&h)?;
        if frem.is_zero() && grem.is_zero() {
            return finish(&h, &fquo, &gquo, &cf, &cg, &ch);
        }
    }
}
