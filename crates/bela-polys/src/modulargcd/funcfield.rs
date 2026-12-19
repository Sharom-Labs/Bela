//! The modular gcd over an algebraic number field `QQ(alpha)`
//! (`func_field_modgcd`): the polynomials are moved to `ZZ[x, z]` (or
//! `ZZ[t_1, ..., t_k][x, z]` for more generators) with `z` standing for
//! `alpha` and its minimal polynomial `m(z)`, their gcd computed modulo
//! primes, rational reconstruction and trial division.

use std::sync::Arc;

use num_bigint::BigInt;
use num_integer::Integer;
use num_rational::BigRational;
use num_traits::{One as _, Signed as _, Zero as _};

use super::{
    Cofactors, crt_multivariate, divides, from_gf, gf_gcd, interpolate, invert, lc_y, lm_key,
    mul_int, nextprime, to_gf, trivial_gcd, trunc, zz,
};
use crate::domain::{Coef, Dom, PResult, PolyError};
use crate::galoistools as gt;
use crate::rings::{Gen, Monom, PolyRing, SPoly};

/// `ring.clone(domain=dom)`.
fn with_dom(ring: &Arc<PolyRing>, dom: Dom) -> Arc<PolyRing> {
    PolyRing::with_order(ring.symbols.clone(), dom, ring.order)
}

/// `ring.clone(symbols=symbols)`.
fn with_symbols(ring: &Arc<PolyRing>, symbols: Vec<Gen>) -> Arc<PolyRing> {
    PolyRing::with_order(symbols, ring.dom.clone(), ring.order)
}

/// `ring.drop(0)`: the ring without its first generator.
fn drop_first(ring: &Arc<PolyRing>) -> Arc<PolyRing> {
    SPoly::ring_without(ring, 0)
}

/// `ring.dmp_LC(f)`: the leading coefficient in the first generator, a
/// polynomial in the others.
fn dmp_lc(f: &SPoly) -> SPoly {
    let ring = drop_first(&f.ring);
    let n = f.degree(0);
    SPoly::from_terms(
        &ring,
        f.terms
            .iter()
            .filter(|(m, _)| m[0] as i64 == n)
            .map(|(m, c)| (m[1..].to_vec(), c.clone())),
    )
}

/// `_gf_div(f, g, p)`: the quotient and remainder in `Z_p[x]`.
fn gf_div(f: &SPoly, g: &SPoly, p: u64) -> PResult<(SPoly, SPoly)> {
    let (q, r) = gt::gf_div(&to_gf(f, p), &to_gf(g, p), p)?;
    Ok((from_gf(&f.ring, &q), from_gf(&f.ring, &r)))
}

/// `_gf_gcdex(f, g, p)`.
fn gf_gcdex(f: &SPoly, g: &SPoly, p: u64) -> PResult<(SPoly, SPoly, SPoly)> {
    let (s, t, h) = gt::gf_gcdex(&to_gf(f, p), &to_gf(g, p), p)?;
    Ok((
        from_gf(&f.ring, &s),
        from_gf(&f.ring, &t),
        from_gf(&f.ring, &h),
    ))
}

/// `_trunc(f, minpoly, p)`: `f` reduced modulo `minpoly` and `p`.
fn trunc_mod(f: &SPoly, minpoly: &SPoly, p: u64) -> PResult<SPoly> {
    let ring = &f.ring;
    let minpoly = minpoly.set_ring(ring)?;
    let p_ = SPoly::ground(ring, ring.dom.convert_from(&zz(p), &Dom::ZZ)?);
    trunc(&trunc(f, p)?.rem_many(&[minpoly, p_])?, p)
}

/// `_euclidean_algorithm(f, g, minpoly, p)`: the monic gcd of `f` and
/// `g` in `Z_p[z]/(minpoly)[x]`, or `None` for a zero divisor met.
fn euclidean_algorithm(f: &SPoly, g: &SPoly, minpoly: &SPoly, p: u64) -> PResult<Option<SPoly>> {
    let ring = &f.ring;
    let mut f = trunc_mod(f, minpoly, p)?;
    let mut g = trunc_mod(g, minpoly, p)?;
    while !g.is_zero() {
        let mut rem = f;
        let deg = g.degree(0);
        let (lcinv, _, gcd) = gf_gcdex(&dmp_lc(&g), minpoly, p)?;
        if !gcd.is_one() {
            return Ok(None);
        }
        loop {
            let degrem = rem.degree(0);
            if degrem < deg {
                break;
            }
            let quo = lcinv.mul(&dmp_lc(&rem)).set_ring(ring)?;
            let shifted = g.mul_monom(&[(degrem - deg) as usize, 0]);
            rem = trunc_mod(&rem.sub(&shifted.mul(&quo)), minpoly, p)?;
        }
        f = g;
        g = rem;
    }
    let lcfinv = gf_gcdex(&dmp_lc(&f), minpoly, p)?.0.set_ring(ring)?;
    Ok(Some(trunc_mod(&f.mul(&lcfinv), minpoly, p)?))
}

/// `_trial_division(f, h, minpoly, p)`: the remainder of `f` on division
/// by `h` in `ZZ[t_1, ..., t_k][z]/(minpoly)[x]` (modulo `p` if given).
fn trial_division(f: &SPoly, h: &SPoly, minpoly: &SPoly, p: Option<u64>) -> PResult<SPoly> {
    let ring = &f.ring;
    let zxring = with_symbols(ring, vec![ring.symbols[1].clone(), ring.symbols[0].clone()]);
    let minpoly = minpoly.set_ring(ring)?;
    let reduce = |r: SPoly| -> PResult<SPoly> {
        match p {
            Some(p) => trunc(&r, p),
            None => Ok(r),
        }
    };
    let mut rem = f.clone();
    let mut degrem = rem.degree(0);
    let degh = h.degree(0);
    let degm = minpoly.degree(1);
    let lch = lc_y(h).set_ring(ring)?;
    let lcm = minpoly.lc();
    while !rem.is_zero() && degrem >= degh {
        let lcrem = lc_y(&rem).set_ring(ring)?;
        let shifted = h.mul_monom(&[(degrem - degh) as usize, 0]);
        rem = reduce(rem.mul(&lch).sub(&shifted.mul(&lcrem)))?;
        degrem = rem.degree(1);
        while !rem.is_zero() && degrem >= degm {
            let lcrem = lc_y(&rem.set_ring(&zxring)?).set_ring(ring)?;
            let shifted = minpoly.mul_monom(&[0, (degrem - degm) as usize]);
            rem = reduce(rem.mul_ground(&lcm).sub(&shifted.mul(&lcrem)))?;
            degrem = rem.degree(1);
        }
        degrem = rem.degree(0);
    }
    Ok(rem)
}

/// The ground ring `ZZ[t_1, ..., t_k]` of a ring.
fn ground_ring(ring: &Arc<PolyRing>) -> Option<&Arc<PolyRing>> {
    match &ring.dom {
        Dom::Poly(t) => Some(t),
        _ => None,
    }
}

/// `domain.ring.drop(i)`: the ground ring without `t_i`, its domain when
/// that was the only generator.
fn drop_ground(t: &Arc<PolyRing>, i: usize) -> Dom {
    if t.ngens() == 1 {
        t.dom.clone()
    } else {
        Dom::Poly(SPoly::ring_without(t, i))
    }
}

/// `c.evaluate(t_i, a)` of a ground element.
fn eval_ground(c: &Coef, t: &Arc<PolyRing>, i: usize, a: u64) -> Coef {
    let Coef::Poly(c) = c else {
        return c.clone();
    };
    if t.ngens() == 1 {
        c.evaluate_univariate(&zz(a))
    } else {
        Coef::Poly(Arc::new(c.evaluate_in(i, &zz(a))))
    }
}

/// `_evaluate_ground(f, i, a)`: `t_i = a` in the coefficients.
fn evaluate_ground(f: &SPoly, i: usize, a: u64) -> PResult<SPoly> {
    let t = ground_ring(&f.ring).ok_or_else(|| PolyError::Type("expected a ground ring".into()))?;
    let ring = with_dom(&f.ring, drop_ground(t, i));
    Ok(SPoly::from_terms(
        &ring,
        f.terms
            .iter()
            .map(|(m, c)| (m.clone(), eval_ground(c, t, i, a))),
    ))
}

/// A reconstructed coefficient: the numerators and denominators in
/// `Z_p[t_k]` of its terms in `t_1, ..., t_{k-1}`.
type FracCoeff = Vec<(Monom, SPoly, SPoly)>;

/// `_rational_function_reconstruction(c, p, m)`: `a/b` with `a = b*c`
/// modulo `m` in `Z_p[t]`, `deg(a) <= deg(m)//2`, or `None`.
fn rational_function_reconstruction(
    c: &SPoly,
    p: u64,
    m: &SPoly,
) -> PResult<Option<(SPoly, SPoly)>> {
    let ring = &c.ring;
    let mm = m.degree(0);
    let n = Integer::div_floor(&mm, &2);
    let d = mm - n - 1;
    let (mut r0, mut s0) = (m.clone(), SPoly::zero(ring));
    let (mut r1, mut s1) = (c.clone(), SPoly::one(ring));
    while r1.degree(0) > n {
        let quo = gf_div(&r0, &r1, p)?.0;
        let r2 = trunc(&r0.sub(&quo.mul(&r1)), p)?;
        let s2 = trunc(&s0.sub(&quo.mul(&s1)), p)?;
        (r0, r1) = (r1, r2);
        (s0, s1) = (s1, s2);
    }
    let (mut a, mut b) = (r1, s1);
    if b.degree(0) > d || !gf_gcd(&b, m, p)?.is_one() {
        return Ok(None);
    }
    let lc = b.lc();
    if !lc.as_int().is_one() {
        let lcinv = BigInt::from(invert(lc.as_int(), p)?);
        a = trunc(&mul_int(&a, &lcinv)?, p)?;
        b = trunc(&mul_int(&b, &lcinv)?, p)?;
    }
    // `field(a) / field(b)` is falsy for a zero `a`.
    if a.is_zero() {
        return Ok(None);
    }
    Ok(Some((a, b)))
}

/// `_rational_reconstruction_func_coeffs(hm, p, m, qring, k)`: each
/// coefficient of `hm` (in `Z_p[t_1, ..., t_{k+1}]`) as fractions in
/// `t_{k+1}`, or `None`.
fn rational_reconstruction_func_coeffs(
    hm: &SPoly,
    p: u64,
    m: &SPoly,
    k: usize,
) -> PResult<Option<Vec<(Monom, FracCoeff)>>> {
    let mut h = vec![];
    for (monom, coeff) in &hm.terms {
        let Coef::Poly(coeff) = coeff else {
            return Err(PolyError::Type("expected a ground ring".into()));
        };
        let mut coeffh = vec![];
        if k == 0 {
            let c = coeff.set_ring(&m.ring)?;
            match rational_function_reconstruction(&c, p, m)? {
                Some((a, b)) => coeffh.push((vec![], a, b)),
                None => return Ok(None),
            }
        } else {
            for (mon, c) in &coeff.drop_to_ground(k)?.terms {
                let Coef::Poly(c) = c else {
                    unreachable!("a polynomial coefficient")
                };
                match rational_function_reconstruction(&c.set_ring(&m.ring)?, p, m)? {
                    Some((a, b)) => coeffh.push((mon.clone(), a, b)),
                    None => return Ok(None),
                }
            }
        }
        h.push((monom.clone(), coeffh));
    }
    Ok(Some(h))
}

/// `ring(h.mul_ground(den).as_expr())`: the reconstructed coefficients
/// times their common denominator, as elements of `ZZ[t_1, ..., t_k]`
/// modulo `p`. The denominators and their lcm are reconstructed in
/// `Z_p[t_k]`, so each `a*den/b` is exact there; over `ZZ[t_k]` the
/// quotient need not exist even when the reconstruction is right.
fn clear_func_denoms(
    h: &[(Monom, FracCoeff)],
    den: &SPoly,
    ring: &Arc<PolyRing>,
    t: &Arc<PolyRing>,
    p: u64,
) -> PResult<SPoly> {
    let k = t.ngens();
    let mut terms = vec![];
    for (monom, coeff) in h {
        let mut c = SPoly::zero(t);
        for (mon, a, b) in coeff {
            let (q, r) = gf_div(&trunc(&a.mul(den), p)?, b, p)?;
            if !r.is_zero() {
                return Err(PolyError::Value(format!(
                    "expected an expression convertible to a polynomial in {}",
                    ring.name()
                )));
            }
            for (e, v) in &q.terms {
                let mut tm = mon.clone();
                tm.push(e[0]);
                debug_assert_eq!(tm.len(), k);
                c.iadd_term(tm, v.clone());
            }
        }
        terms.push((monom.clone(), Coef::Poly(Arc::new(c))));
    }
    Ok(SPoly::from_terms(ring, terms))
}

/// `_func_field_modgcd_p(f, g, minpoly, p)`: the gcd of `f` and `g` in
/// `Z_p(t_1, ..., t_k)[z]/(minpoly)[x]`, by evaluating `t_k`, or `None`.
fn func_field_modgcd_p(f: &SPoly, g: &SPoly, minpoly: &SPoly, p: u64) -> PResult<Option<SPoly>> {
    let ring = &f.ring;
    let Some(t) = ground_ring(ring) else {
        return euclidean_algorithm(f, g, minpoly, p);
    };
    let k = t.ngens();
    let mring = PolyRing::with_order(vec![t.symbols[k - 1].clone()], Dom::ZZ, t.order);
    let mut n = 1;
    let mut d = 1;
    let gamma = dmp_lc(f).mul(&dmp_lc(g));
    let delta = minpoly.lc();
    let mut evalpoints: Vec<u64> = vec![];
    let mut heval: Vec<SPoly> = vec![];
    let mut lmlist: Vec<Vec<i64>> = vec![];
    for a in super::random_points(p, (1 << 32) | k as u64) {
        let test = match eval_ground(&delta, t, k - 1, a) {
            Coef::Poly(e) => trunc(&e, p)?.is_zero(),
            c => divides(p, c.as_int()),
        };
        if test {
            continue;
        }
        let gammaa = evaluate_ground(&gamma, k - 1, a)?;
        let minpolya = evaluate_ground(minpoly, k - 1, a)?;
        let pg = SPoly::ground(&gammaa.ring, gammaa.k().convert_from(&zz(p), &Dom::ZZ)?);
        if gammaa.rem_many(&[minpolya.clone(), pg])?.is_zero() {
            continue;
        }
        let fa = evaluate_ground(f, k - 1, a)?;
        let ga = evaluate_ground(g, k - 1, a)?;
        let Some(ha) = func_field_modgcd_p(&fa, &ga, &minpolya, p)? else {
            d += 1;
            if d > n {
                return Ok(None);
            }
            continue;
        };
        if ha.is_one() {
            return Ok(Some(SPoly::one(ring)));
        }
        let lm = lm_key(&ha, k - 1);
        let mut evalpoints_a = vec![a];
        let mut heval_a = vec![ha.clone()];
        let tk = SPoly::generator(&mring, 0);
        let mut m = SPoly::one(&mring);
        for ((b, hb), lmhb) in evalpoints.iter().zip(&heval).zip(&lmlist) {
            if *lmhb == lm {
                evalpoints_a.push(*b);
                heval_a.push(hb.clone());
                m = m.mul(&tk.sub(&SPoly::ground(&mring, zz(*b))));
            }
        }
        let m = trunc(&m, p)?;
        evalpoints.push(a);
        heval.push(ha);
        lmlist.push(lm);
        n += 1;
        let h = interpolate(&evalpoints_a, &heval_a, ring, k - 1, p, true)?;
        let Some(h) = rational_reconstruction_func_coeffs(&h, p, &m, k - 1)? else {
            continue;
        };
        let mut den: gt::Gf = vec![1];
        for (_, coeff) in &h {
            for (_, _, b) in coeff {
                den = gt::gf_lcm(&den, &to_gf(b, p), p)?;
            }
        }
        let den = trunc(&from_gf(&mring, &den), p)?;
        let h = trunc(&clear_func_denoms(&h, &den, ring, t, p)?, p)?;
        if trial_division(f, &h, minpoly, Some(p))?.is_zero()
            && trial_division(g, &h, minpoly, Some(p))?.is_zero()
        {
            return Ok(Some(h));
        }
    }
    Ok(None)
}

/// `_integer_rational_reconstruction(c, m, domain)`: `a/b` with `a = b*c`
/// modulo `m` and `|a|, |b| < sqrt(m/2)`, or `None`.
fn integer_rational_reconstruction(c: &BigInt, m: &BigInt) -> Option<BigRational> {
    let mut c = c.clone();
    if c.is_negative() {
        c += m;
    }
    let (mut r0, mut s0) = (m.clone(), BigInt::zero());
    let (mut r1, mut s1) = (c, BigInt::one());
    // `x >= sqrt(m/2)` for `x >= 0`.
    let at_least_bound = |x: &BigInt| BigInt::from(2) * x * x >= *m;
    while at_least_bound(&r1) {
        let quo = r0.div_floor(&r1);
        let r2 = &r0 - &quo * &r1;
        let s2 = &s0 - &quo * &s1;
        (r0, r1) = (r1, r2);
        (s0, s1) = (s1, s2);
    }
    if at_least_bound(&s1.abs()) {
        return None;
    }
    let (a, b) = if s1.is_negative() {
        (-r1, -s1)
    } else if s1.is_positive() {
        (r1, s1)
    } else {
        return None;
    };
    let q = BigRational::new(a, b);
    if q.is_zero() { None } else { Some(q) }
}

/// `_rational_reconstruction_int_coeffs(hm, m, ring)`: the coefficients
/// of `hm` reconstructed as rationals, in `ring` (over `QQ` or, for a
/// ground ring, `QQ[t_1, ..., t_k]`).
fn rational_reconstruction_int_coeffs(
    hm: &SPoly,
    m: &BigInt,
    ring: &Arc<PolyRing>,
) -> PResult<Option<SPoly>> {
    let mut terms = vec![];
    for (monom, coeff) in &hm.terms {
        let coeffh = match (&ring.dom, coeff) {
            (Dom::Poly(qr), Coef::Poly(c)) => match rational_reconstruction_int_coeffs(c, m, qr)? {
                Some(c) if !c.is_zero() => Coef::Poly(Arc::new(c)),
                _ => return Ok(None),
            },
            (_, Coef::Int(c)) => match integer_rational_reconstruction(c, m) {
                Some(q) => Coef::Rat(q),
                None => return Ok(None),
            },
            _ => return Err(PolyError::Type("expected integer coefficients".into())),
        };
        terms.push((monom.clone(), coeffh));
    }
    Ok(Some(SPoly::from_terms(ring, terms)))
}

/// `f` with its coefficients in `QQ[t_1, ..., t_k]` (or `QQ`) moved into
/// `ring`'s `ZZ[t_1, ..., t_k]` (or `ZZ`).
fn to_integer_ring(f: &SPoly, ring: &Arc<PolyRing>) -> PResult<SPoly> {
    let mut terms = vec![];
    for (m, c) in &f.terms {
        let c = match (&ring.dom, c) {
            (Dom::Poly(t), Coef::Poly(c)) => Coef::Poly(Arc::new(c.set_ring(t)?)),
            (k, c) => k.convert_from(c, f.k())?,
        };
        terms.push((m.clone(), c));
    }
    Ok(SPoly::from_terms(ring, terms))
}

/// `_func_field_modgcd_m(f, g, minpoly)`: the gcd of `f` and `g` in
/// `QQ(t_1, ..., t_k)[z]/(minpoly)[x]`, primitive in
/// `ZZ[t_1, ..., t_k][x, z]`.
pub fn func_field_modgcd_m(f: &SPoly, g: &SPoly, minpoly: &SPoly) -> PResult<SPoly> {
    let ring = &f.ring;
    if f.ring != g.ring || ring.ngens() != 2 {
        return Err(PolyError::Value(
            "f and g must be polynomials of the same ring in x and z".into(),
        ));
    }
    let (k, qqring) = match &ring.dom {
        Dom::Poly(t) => (t.ngens(), with_dom(ring, Dom::Poly(with_dom(t, Dom::QQ)))),
        _ => (0, with_dom(ring, Dom::QQ)),
    };
    let (cf, f) = f.primitive()?;
    let (cg, g) = g.primitive()?;
    let gamma = dmp_lc(&f).mul(&dmp_lc(&g));
    let delta = minpoly.lc();
    let mut p = 1u64;
    let mut primes: Vec<u64> = vec![];
    let mut hplist: Vec<SPoly> = vec![];
    let mut lmlist: Vec<Vec<i64>> = vec![];
    loop {
        p = nextprime(p);
        if trunc(&gamma, p)?.is_zero() {
            continue;
        }
        let test = match &delta {
            Coef::Poly(e) => trunc(e, p)?.is_zero(),
            c => divides(p, c.as_int()),
        };
        if test {
            continue;
        }
        let fp = trunc(&f, p)?;
        let gp = trunc(&g, p)?;
        let minpolyp = trunc(minpoly, p)?;
        let Some(hp) = func_field_modgcd_p(&fp, &gp, &minpolyp, p)? else {
            continue;
        };
        if hp.is_one() {
            return Ok(SPoly::one(ring));
        }
        let lm = lm_key(&hp, k);
        let mut hm = hp.clone();
        let mut m = BigInt::from(p);
        for ((q, hq), lmhq) in primes.iter().zip(&hplist).zip(&lmlist) {
            if *lmhq == lm {
                hm = crt_multivariate(hq, &hm, &BigInt::from(*q), &m)?;
                m *= *q;
            }
        }
        primes.push(p);
        hplist.push(hp);
        lmlist.push(lm);
        let Some(hm) = rational_reconstruction_int_coeffs(&hm, &m, &qqring)? else {
            continue;
        };
        let h = if k == 0 {
            hm.clear_denoms().1
        } else {
            let mut den = BigInt::one();
            for c in hm.terms.values() {
                let Coef::Poly(c) = c else {
                    unreachable!("a polynomial coefficient")
                };
                den = den.lcm(c.clear_denoms().0.as_int());
            }
            hm.mul_ground(&qqring.dom.convert_from(&zz(den), &Dom::ZZ)?)
        };
        let h = to_integer_ring(&h, ring)?.primitive()?.1;
        if trial_division(&f.mul_ground(&cf), &h, minpoly, None)?.is_zero()
            && trial_division(&g.mul_ground(&cg), &h, minpoly, None)?.is_zero()
        {
            return Ok(h);
        }
    }
}

/// The algebraic field of a ring.
fn alg_dom(ring: &Arc<PolyRing>) -> PResult<&Arc<crate::anp::AlgDom>> {
    match &ring.dom {
        Dom::Alg(a) => Ok(a),
        _ => Err(PolyError::Value(
            "expected a ring over an algebraic field".into(),
        )),
    }
}

/// The rationals of an algebraic number's representation, highest
/// degree first.
fn anp_list(c: &Coef) -> &[BigRational] {
    match c {
        Coef::Alg(a) => a,
        _ => &[],
    }
}

/// `_to_ZZ_poly(f, ring)`: `f` over `QQ(alpha)` in `x_0, ..., x_{n-1}`,
/// times the lcm of its denominators, as a polynomial in `x_0` and `z`
/// over `ZZ[x_1, ..., x_{n-1}]` (or `ZZ`).
pub fn to_zz_poly(f: &SPoly, ring: &Arc<PolyRing>) -> PResult<SPoly> {
    let mut den = BigInt::one();
    for c in f.terms.values() {
        for r in anp_list(c) {
            if !r.is_zero() {
                den = den.lcm(r.denom());
            }
        }
    }
    let mut f_ = SPoly::zero(ring);
    for (monom, coeff) in &f.terms {
        let coeff = anp_list(coeff);
        let n = coeff.len();
        for (i, c) in coeff.iter().enumerate() {
            if c.is_zero() {
                continue;
            }
            let ci = (c * BigRational::from_integer(den.clone())).to_integer();
            let c = match &ring.dom {
                Dom::Poly(t) => {
                    Coef::Poly(Arc::new(SPoly::ground(t, zz(ci)).mul_monom(&monom[1..])))
                }
                _ => zz(ci),
            };
            f_.iadd_term(vec![monom[0], n - i - 1], c);
        }
    }
    Ok(f_)
}

/// `_to_ANP_poly(f, ring)`: a polynomial in `x_0` and `z` over
/// `ZZ[x_1, ..., x_{n-1}]` (or `ZZ`) as one over `QQ(alpha)`, with
/// `z = alpha`.
pub fn to_anp_poly(f: &SPoly, ring: &Arc<PolyRing>) -> PResult<SPoly> {
    let a = alg_dom(ring)?;
    let k = &ring.dom;
    let element = |c: &BigInt, e: usize| {
        let mut rep = vec![BigRational::zero(); e + 1];
        rep[0] = BigRational::from_integer(c.clone());
        Coef::Alg(Arc::new(a.from_list(rep)))
    };
    let mut f_ = SPoly::zero(ring);
    for (monom, coeff) in &f.terms {
        match coeff {
            Coef::Poly(c) => {
                for (mon, coef) in &c.terms {
                    let mut m = vec![monom[0]];
                    m.extend_from_slice(mon);
                    let v = element(coef.as_int(), monom[1]);
                    let old = f_.terms.remove(&m).unwrap_or_else(|| k.zero());
                    f_.iadd_term(m, k.add(&old, &v));
                }
            }
            Coef::Int(c) => {
                let m = vec![monom[0]];
                let v = element(c, monom[1]);
                let old = f_.terms.remove(&m).unwrap_or_else(|| k.zero());
                f_.iadd_term(m, k.add(&old, &v));
            }
            _ => return Err(PolyError::Type("expected integer coefficients".into())),
        }
    }
    Ok(f_)
}

/// `_minpoly_from_dense(minpoly, ring)` (and `ring.from_dense`): the
/// minimal polynomial as a polynomial in `z` over `ring`'s domain.
fn minpoly_in(modulus: &[BigRational], ring: &Arc<PolyRing>) -> PResult<SPoly> {
    let n = modulus.len();
    let mut terms = vec![];
    for (i, c) in modulus.iter().enumerate() {
        if c.is_zero() {
            continue;
        }
        let c = ring.dom.convert_from(&Coef::Rat(c.clone()), &Dom::QQ)?;
        terms.push((vec![n - 1 - i], c));
    }
    Ok(SPoly::from_terms(ring, terms))
}

/// `PolyRing.drop_to_ground(*range(1, n))`: the ring in `x_0` (and the
/// generators after the `n` first) over the ring of `x_1, ..., x_{n-1}`.
fn ring_over_rest(ring: &Arc<PolyRing>, n: usize) -> Arc<PolyRing> {
    let inner = PolyRing::with_order(ring.symbols[1..n].to_vec(), ring.dom.clone(), ring.order);
    let mut syms = vec![ring.symbols[0].clone()];
    syms.extend_from_slice(&ring.symbols[n..]);
    PolyRing::with_order(syms, Dom::Poly(inner), ring.order)
}

/// `_primitive_in_x0(f)`: the content of `f` in `QQ(alpha)[x_1, ...,
/// x_{n-1}]` as a polynomial in `x_0`, and the primitive part.
fn primitive_in_x0(f: &SPoly) -> PResult<(SPoly, SPoly)> {
    let fring = &f.ring;
    let n = fring.ngens();
    let ring = ring_over_rest(fring, n);
    let Dom::Poly(dom) = &ring.dom else {
        unreachable!("a ground ring")
    };
    // `ring(f.as_expr())`: the coefficient of each power of `x_0`.
    let mut coeffs: Vec<(usize, SPoly)> = vec![];
    for (m, c) in &f.terms {
        let i = match coeffs.iter().position(|(e, _)| *e == m[0]) {
            Some(i) => i,
            None => {
                coeffs.push((m[0], SPoly::zero(dom)));
                coeffs.len() - 1
            }
        };
        coeffs[i].1.iadd_term(m[1..].to_vec(), c.clone());
    }
    let mut cont = SPoly::zero(dom);
    for (_, coeff) in &coeffs {
        cont = func_field_modgcd(&cont, coeff)?.0;
        if cont.is_one() {
            return Ok((cont, f.clone()));
        }
    }
    let q = f.quo(&cont.set_ring(fring)?)?;
    Ok((cont, q))
}

/// `func_field_modgcd(f, g)`: `(h, cff, cfg)` with `h` the monic gcd of
/// `f` and `g` over an algebraic field `QQ(alpha)`.
pub fn func_field_modgcd(f: &SPoly, g: &SPoly) -> PResult<Cofactors> {
    let ring = &f.ring;
    if f.ring != g.ring || !matches!(ring.dom, Dom::Alg(_)) {
        return Err(PolyError::Other("AssertionError: ".into()));
    }
    let a = alg_dom(ring)?;
    let n = ring.ngens();
    if let Some(r) = trivial_gcd(f, g) {
        return Ok(r);
    }
    let z = Gen::fresh("z");
    let mut syms = ring.symbols.clone();
    syms.push(z);
    let zzring = PolyRing::with_order(syms, Dom::ZZ, ring.order);
    let (h, f, g) = if n == 1 {
        let f_ = to_zz_poly(f, &zzring)?;
        let g_ = to_zz_poly(g, &zzring)?;
        let minpoly = minpoly_in(&a.modulus, &drop_first(&zzring))?;
        let h = func_field_modgcd_m(&f_, &g_, &minpoly)?;
        (to_anp_poly(&h, ring)?, f.clone(), g.clone())
    } else {
        let (contx0f, f) = primitive_in_x0(f)?;
        let (contx0g, g) = primitive_in_x0(g)?;
        let contx0h = func_field_modgcd(&contx0f, &contx0g)?.0;
        let zzring_ = ring_over_rest(&zzring, n);
        let f_ = to_zz_poly(&f, &zzring_)?;
        let g_ = to_zz_poly(&g, &zzring_)?;
        let minpoly = minpoly_in(&a.modulus, &drop_first(&zzring_))?;
        let h = func_field_modgcd_m(&f_, &g_, &minpoly)?;
        let h = primitive_in_x0(&to_anp_poly(&h, ring)?)?.1;
        (
            h.mul(&contx0h.set_ring(ring)?),
            f.mul(&contx0f.set_ring(ring)?),
            g.mul(&contx0g.set_ring(ring)?),
        )
    };
    let h = h.quo_ground(&h.lc())?;
    let cff = f.quo(&h)?;
    let cfg = g.quo(&h)?;
    Ok((h, cff, cfg))
}
