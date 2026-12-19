//! `sympy.polys.modulargcd`: modular gcd algorithms for sparse polynomials
//! over `ZZ` (Brown's algorithms for one, two and several variables) and
//! over algebraic number fields (Monagan and van Hoeij's).
//!
//! Ported from SymPy 1.14 (`sympy/polys/modulargcd.py`), Copyright (c)
//! SymPy Development Team, BSD-3-Clause.

mod funcfield;
mod integers;

use std::sync::Arc;

use num_bigint::BigInt;
use num_integer::Integer as _;
use num_traits::{One as _, Signed as _, ToPrimitive as _};

use crate::domain::{Coef, Dom, PResult, PolyError};
use crate::galoistools::{self as gt, Gf};
use crate::rings::{Monom, PolyRing, SPoly};

pub use funcfield::{func_field_modgcd, func_field_modgcd_m, to_anp_poly, to_zz_poly};
pub use integers::{modgcd_bivariate, modgcd_multivariate, modgcd_univariate};

/// `(h, cff, cfg)`.
pub type Cofactors = (SPoly, SPoly, SPoly);

fn zz(n: impl Into<BigInt>) -> Coef {
    Coef::Int(n.into())
}

/// `nextprime(p)`.
fn nextprime(p: u64) -> u64 {
    bela_ntheory::generate::nextprime(&BigInt::from(p))
        .to_u64()
        .expect("a word-sized prime")
}

/// `0, ..., p-1` in a random order: SymPy draws its evaluation points with
/// `random.sample`, and a fixed order can keep meeting the same unlucky
/// point for every prime. The order depends only on the call (the prime
/// and the caller's `salt`), never on what other calls ran before, on any
/// thread: the gcd is unique either way, and so is the running time.
fn random_points(p: u64, salt: u64) -> impl Iterator<Item = u64> {
    let mut x = p
        .wrapping_mul(0x9e37_79b9_7f4a_7c15)
        .wrapping_add(salt.wrapping_mul(0xbf58_476d_1ce4_e5b9));
    let mut points: Vec<u64> = (0..p).collect();
    std::iter::from_fn(move || {
        if points.is_empty() {
            return None;
        }
        // splitmix64
        x = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = x;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^= z >> 31;
        let i = (z % points.len() as u64) as usize;
        Some(points.swap_remove(i))
    })
}

/// `n % p == 0` for an integer `n`.
fn divides(p: u64, n: &BigInt) -> bool {
    modp(n, p) == 0
}

/// `n % p` in `[0, p)`.
fn modp(n: &BigInt, p: u64) -> u64 {
    // Modular images usually have word-sized coefficients. Avoid constructing
    // a BigInt modulus and an allocated remainder for that exact case. Read
    // the unsigned magnitude so negative values and the entire u64 range use
    // the same path without narrowing through i64.
    if let Some(remainder) = crate::intgcd::word_mod_floor(n, p) {
        return remainder;
    }
    n.mod_floor(&BigInt::from(p)).to_u64().expect("below p")
}

/// `ZZ.invert(a, p)`.
fn invert(a: &BigInt, p: u64) -> PResult<u64> {
    gt::invert(modp(a, p), p)
}

/// `f.trunc_ground(p)`.
fn trunc(f: &SPoly, p: u64) -> PResult<SPoly> {
    let pk = f.k().convert_from(&zz(p), &Dom::ZZ)?;
    f.trunc_ground(&pk)
}

/// `f.mul_ground(c)` for an integer `c`.
fn mul_int(f: &SPoly, c: &BigInt) -> PResult<SPoly> {
    Ok(f.mul_ground(&f.k().convert_from(&zz(c.clone()), &Dom::ZZ)?))
}

/// The integer of a coefficient of a ring over `ZZ`.
fn int(c: &Coef) -> &BigInt {
    c.as_int()
}

/// `_trivial_gcd(f, g)`: the gcd when one of `f` and `g` is zero.
fn trivial_gcd(f: &SPoly, g: &SPoly) -> Option<Cofactors> {
    let ring = &f.ring;
    let k = &ring.dom;
    let zero = SPoly::zero(ring);
    let one = SPoly::one(ring);
    if f.is_zero() && g.is_zero() {
        Some((zero.clone(), zero.clone(), zero))
    } else if f.is_zero() {
        if k.lt(&g.lc(), &k.zero()) {
            Some((g.neg(), zero, one.neg()))
        } else {
            Some((g.clone(), zero, one))
        }
    } else if g.is_zero() {
        if k.lt(&f.lc(), &k.zero()) {
            Some((f.neg(), one.neg(), zero))
        } else {
            Some((f.clone(), one, zero))
        }
    } else {
        None
    }
}

/// A univariate polynomial over `ZZ` as a dense polynomial over `GF(p)`.
fn to_gf(f: &SPoly, p: u64) -> Gf {
    let n = f.degree(0);
    if n < 0 {
        return vec![];
    }
    let mut v = vec![0u64; n as usize + 1];
    for (m, c) in &f.terms {
        v[n as usize - m[0]] = modp(int(c), p);
    }
    v
}

/// `ring.from_dense(f)`: the dense polynomial's residues in `[0, p)`.
fn from_gf(ring: &Arc<PolyRing>, f: &[u64]) -> SPoly {
    let n = f.len();
    SPoly::from_terms(
        ring,
        f.iter().enumerate().map(|(i, &c)| {
            let mut m = ring.zero_monom();
            m[0] = n - 1 - i;
            (m, zz(c))
        }),
    )
}

/// `_gf_gcd(fp, gp, p)`: the monic gcd in `Z_p[x]`, symmetric residues.
fn gf_gcd(f: &SPoly, g: &SPoly, p: u64) -> PResult<SPoly> {
    // Conversion already reduces every coefficient. Strip vanished leading
    // coefficients here instead of constructing truncated sparse inputs first.
    let fp = gt::gf_strip(to_gf(f, p));
    let gp = gt::gf_strip(to_gf(g, p));
    if fp.is_empty() && gp.is_empty() {
        return Err(PolyError::NotInvertible);
    }
    let h = gt::gf_gcd(&fp, &gp, p)?;
    let n = h.len();
    Ok(SPoly::from_terms(
        &f.ring,
        h.into_iter().enumerate().map(|(i, coefficient)| {
            let mut monomial = f.ring.zero_monom();
            monomial[0] = n - 1 - i;
            // The dense result is already reduced; construct its symmetric
            // coefficient directly without a second sparse truncation pass.
            let coefficient = if coefficient > p / 2 {
                coefficient as i128 - p as i128
            } else {
                coefficient as i128
            };
            (monomial, zz(coefficient))
        }),
    ))
}

/// `crt([p, q], [a, b], symmetric=True)[0]`.
fn crt_sym(a: &BigInt, b: &BigInt, p: &BigInt, q: &BigInt) -> BigInt {
    let (x, m) = bela_ntheory::modular::crt(&[p.clone(), q.clone()], &[a.clone(), b.clone()])
        .expect("coprime moduli");
    if x <= m.div_floor(&BigInt::from(2)) {
        x
    } else {
        x - m
    }
}

/// `_chinese_remainder_reconstruction_multivariate(hp, hq, p, q)`: the
/// polynomial congruent to `hp` modulo `p` and to `hq` modulo `q`, with
/// coefficients in `ZZ` or (recursively) in polynomial rings over it.
pub fn crt_multivariate(hp: &SPoly, hq: &SPoly, p: &BigInt, q: &BigInt) -> PResult<SPoly> {
    let k = hp.k().clone();
    let zero = k.zero();
    let crt_ = |cp: &Coef, cq: &Coef| -> PResult<Coef> {
        match (&k, cp, cq) {
            (Dom::Poly(_), Coef::Poly(a), Coef::Poly(b)) => {
                Ok(Coef::Poly(Arc::new(crt_multivariate(a, b, p, q)?)))
            }
            (Dom::ZZ, Coef::Int(a), Coef::Int(b)) => Ok(Coef::Int(crt_sym(a, b, p, q))),
            _ => Err(PolyError::Type("expected integer coefficients".into())),
        }
    };
    let mut terms = vec![];
    for (m, c) in &hp.terms {
        let other = hq.terms.get(m).unwrap_or(&zero);
        terms.push((m.clone(), crt_(c, other)?));
    }
    for (m, c) in &hq.terms {
        if !hp.terms.contains_key(m) {
            terms.push((m.clone(), crt_(&zero, c)?));
        }
    }
    Ok(SPoly::from_terms(&hp.ring, terms))
}

/// `ring.clone(symbols=[ring.symbols[i]])`.
fn ring_of(ring: &Arc<PolyRing>, i: usize) -> Arc<PolyRing> {
    PolyRing::with_order(vec![ring.symbols[i].clone()], ring.dom.clone(), ring.order)
}

/// `_primitive(f, p)`: the content of `f` in `Z_p[y]` (`y` its last
/// generator) and the primitive part.
fn primitive_p(f: &SPoly, p: u64) -> PResult<(SPoly, SPoly)> {
    let ring = &f.ring;
    let k = ring.ngens();
    let mut coeffs: Vec<(Monom, Vec<(usize, BigInt)>)> = vec![];
    for (m, c) in &f.terms {
        let key = &m[..k - 1];
        match coeffs.iter_mut().find(|(km, _)| km.as_slice() == key) {
            Some((_, v)) => v.push((m[k - 1], int(c).clone())),
            None => coeffs.push((key.to_vec(), vec![(m[k - 1], int(c).clone())])),
        }
    }
    let mut cont: Gf = vec![];
    for (_, coeff) in &coeffs {
        cont = gt::gf_gcd(&cont, &gt::gf_from_dict(coeff, p), p)?;
    }
    let yring = ring_of(ring, k - 1);
    let contf = trunc(&from_gf(&yring, &cont), p)?;
    let q = f.quo(&contf.set_ring(ring)?)?;
    Ok((contf, q))
}

/// `_deg(f)`: the degree of `f` in all but its last generator (lex).
fn deg(f: &SPoly) -> Monom {
    let k = f.ring.ngens();
    let mut degf = vec![0; k - 1];
    for m in f.terms.keys() {
        if m[..k - 1] > degf[..] {
            degf = m[..k - 1].to_vec();
        }
    }
    degf
}

/// `_LC(f)`: the leading coefficient of `f` in all but its last
/// generator, a polynomial in the last.
fn lc_y(f: &SPoly) -> SPoly {
    let ring = &f.ring;
    let k = ring.ngens();
    let yring = ring_of(ring, k - 1);
    let degf = deg(f);
    SPoly::from_terms(
        &yring,
        f.terms
            .iter()
            .filter(|(m, _)| m[..k - 1] == degf[..])
            .map(|(m, c)| (vec![m[k - 1]], c.clone())),
    )
}

/// `_swap(f, i)`: generator `i` moved to the front.
fn swap(f: &SPoly, i: usize) -> SPoly {
    SPoly::from_terms(
        &f.ring,
        f.terms.iter().map(|(m, c)| {
            let mut s = Vec::with_capacity(m.len());
            s.push(m[i]);
            s.extend_from_slice(&m[..i]);
            s.extend_from_slice(&m[i + 1..]);
            (s, c.clone())
        }),
    )
}

/// `_interpolate_multivariate(evalpoints, hpeval, ring, i, p, ground)`:
/// the polynomial in `Z_p[..., x_i, ...]` (or with `x_i` the `i`-th
/// generator of the ground ring) taking the values `hpeval` at `x_i =
/// evalpoints`.
fn interpolate(
    evalpoints: &[u64],
    hpeval: &[SPoly],
    ring: &Arc<PolyRing>,
    i: usize,
    p: u64,
    ground: bool,
) -> PResult<SPoly> {
    let y = if ground {
        let Dom::Poly(inner) = &ring.dom else {
            return Err(PolyError::Type("expected a polynomial ground ring".into()));
        };
        SPoly::ground(ring, Coef::Poly(Arc::new(SPoly::generator(inner, i))))
    } else {
        SPoly::generator(ring, i)
    };
    let k = &ring.dom;
    let mut hp = SPoly::zero(ring);
    for (&a, hpa) in evalpoints.iter().zip(hpeval) {
        let mut numer = SPoly::one(ring);
        let mut denom = BigInt::one();
        for &b in evalpoints {
            if b == a {
                continue;
            }
            numer = numer.mul(&y.sub(&SPoly::ground(ring, k.convert_from(&zz(b), &Dom::ZZ)?)));
            denom *= BigInt::from(a) - BigInt::from(b);
        }
        let denom = invert(&denom, p)?;
        let coeff = mul_int(&numer, &BigInt::from(denom))?;
        hp = hp.add(&hpa.set_ring(ring)?.mul(&coeff));
    }
    trunc(&hp, p)
}

/// The leading-monomial key `[deg_x h] + LM` of the coefficients of
/// `x**deg_x` (the lex-largest), with `k` ground generators.
fn lm_key(h: &SPoly, k: usize) -> Vec<i64> {
    let mut lm = vec![0i64; k + 1];
    lm[0] = h.degree(0);
    if k > 0 {
        for (m, c) in &h.terms {
            if m[0] as i64 == lm[0] {
                let Coef::Poly(c) = c else { continue };
                let clm: Vec<i64> = c.lm().iter().map(|&e| e as i64).collect();
                if clm[..] > lm[1..] {
                    lm[1..].copy_from_slice(&clm);
                }
            }
        }
    }
    lm
}

/// `f.evaluate(x_i, a)` of a univariate `f` over `ZZ`: an integer.
fn eval_int(f: &SPoly, a: u64) -> BigInt {
    int(&f.evaluate_univariate(&zz(a))).clone()
}

/// The integer `n // d` (exact here).
fn floordiv(n: &BigInt, d: &BigInt) -> BigInt {
    n.div_floor(d)
}

/// `h.LC < 0` over `ZZ`.
fn lc_negative(h: &SPoly) -> bool {
    int(&h.lc()).is_negative()
}

#[cfg(test)]
mod tests;
