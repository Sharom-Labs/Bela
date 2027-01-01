//! Polynomial factorization over `ZZ` and `QQ`, from
//! `sympy/polys/factortools.py`: Zassenhaus with Hensel lifting for one
//! variable and Wang's EEZ algorithm for several.
//!
//! SymPy's defaults apply (`USE_CYCLOTOMIC_FACTOR` on,
//! `USE_IRREDUCIBLE_IN_FACTOR` off, three EEZ configurations of five
//! tries, modulus step 2, restarts allowed). Wang's evaluation points are
//! random, as in SymPy, but the factors are canonical (primitive, positive
//! leading coefficient) and sorted, so results don't depend on them. The
//! algebraic, Gaussian, finite-field and inexact branches wait for those
//! domains.

#[cfg(test)]
pub(crate) mod stage_profile;
mod van_hoeij;

use std::cell::Cell;

use num_bigint::BigInt;
use num_integer::Integer as _;
use num_traits::{One as _, Signed as _, ToPrimitive as _, Zero as _};

use crate::densearith::{
    dmp_add, dmp_add_mul, dmp_div, dmp_expand, dmp_max_norm, dmp_mul, dmp_mul_ground, dmp_neg,
    dmp_pow, dmp_quo, dmp_quo_ground, dmp_sub, dmp_sub_mul, dup_add, dup_div, dup_lshift,
    dup_max_norm, dup_mul, dup_mul_ground, dup_neg, dup_quo, dup_sqr, dup_sub, dup_sub_mul,
};
use crate::densebasic::{
    Dmp, dmp_convert, dmp_degree, dmp_degree_in, dmp_degree_list, dmp_exclude, dmp_from_dict,
    dmp_ground, dmp_ground_lc, dmp_include, dmp_lc, dmp_nest, dmp_one, dmp_raise, dmp_terms_gcd,
    dmp_zero_p, dup_convert, dup_degree, dup_inflate, dup_lc, dup_strip, dup_tc, dup_terms_gcd,
};
use crate::densetools::{
    dmp_clear_denoms, dmp_diff_eval_in, dmp_eval_in, dmp_eval_tail, dmp_eval_tail_ground,
    dmp_ground_primitive, dmp_ground_trunc, dup_mirror, dup_primitive, dup_trunc,
};
use crate::domain::{Coef, Dom, PResult, PolyError, int_gcdex};
use crate::euclidtools::dmp_primitive;
use crate::galoistools::{
    gf_ddf_zassenhaus_bounded, gf_degree, gf_edf_zassenhaus, gf_from_int_poly, gf_gcdex, gf_monic,
    gf_mul, gf_sqf_p, gf_to_int_poly, sort_factors,
};
use crate::polyconfig as cfg;
use crate::primes::{factorint, isprime_u64, ln_big, log2_big, nextprime};
use crate::sqfreetools::{dmp_sqf_part, dup_sqf_part};

pub mod charpoly;
mod mtshl;
mod rational_roots;
mod sparse;

pub use bela_polys::densebasic::cmp_dmp;
pub use bela_polys::factorization::Factors;

pub use mtshl::{
    HenselLifting, dmp_zz_sparse_hensel_lifting, hensel_lifting, hensel_lifting_override,
    set_hensel_lifting,
};

const ZZ: Dom = Dom::ZZ;

fn z(c: &Coef) -> &BigInt {
    c.as_int()
}

fn cz(n: impl Into<BigInt>) -> Coef {
    Coef::Int(n.into())
}

fn isqrt(n: &BigInt) -> BigInt {
    n.sqrt()
}

// -- sorting, as `_sort_factors` ------------------------------------------------------

fn sort_dups(fs: &mut [Vec<Coef>]) {
    fs.sort_by(|a, b| {
        a.len()
            .cmp(&b.len())
            .then_with(|| cmp_dmp(&Dmp::L(a.clone()), &Dmp::L(b.clone())))
    });
}

fn sort_dup_factors(fs: &mut [(Vec<Coef>, usize)]) {
    fs.sort_by(|(a, m), (b, n)| {
        a.len()
            .cmp(&b.len())
            .then(m.cmp(n))
            .then_with(|| cmp_dmp(&Dmp::L(a.clone()), &Dmp::L(b.clone())))
    });
}

pub(crate) fn sort_dmp_factors(fs: &mut [(Dmp, usize)]) {
    fs.sort_by(|(a, m), (b, n)| {
        a.len()
            .cmp(&b.len())
            .then(m.cmp(n))
            .then_with(|| cmp_dmp(a, b))
    });
}

/// The error where the work is used up or the user stopped the computation.
fn stopped() -> PolyError {
    PolyError::NotImplemented("work limit reached".into())
}

// -- GF(p) for a large prime, for Wang's diophantine step ------------------------------------

mod gfz {
    use super::*;

    pub type G = Vec<BigInt>;

    fn strip(mut f: G) -> G {
        let k = f.iter().take_while(|c| c.is_zero()).count();
        f.drain(..k);
        f
    }

    pub fn from_int(f: &[Coef], p: &BigInt) -> G {
        strip(f.iter().map(|c| z(c).mod_floor(p)).collect())
    }

    pub fn to_int(f: &[BigInt], p: &BigInt) -> Vec<Coef> {
        let half = p.div_floor(&BigInt::from(2));
        f.iter()
            .map(|c| Coef::Int(if *c <= half { c.clone() } else { c - p }))
            .collect()
    }

    fn invert(a: &BigInt, p: &BigInt) -> PResult<BigInt> {
        let (s, _, h) = int_gcdex(a, p);
        if !h.is_one() {
            return Err(PolyError::NotInvertible);
        }
        Ok(s.mod_floor(p))
    }

    pub fn lshift(f: &[BigInt], n: usize) -> G {
        if f.is_empty() {
            return vec![];
        }
        let mut h = f.to_vec();
        h.extend(std::iter::repeat_n(BigInt::zero(), n));
        h
    }

    fn neg(f: &[BigInt], p: &BigInt) -> G {
        f.iter().map(|c| (-c).mod_floor(p)).collect()
    }

    pub fn add(f: &[BigInt], g: &[BigInt], p: &BigInt) -> G {
        if f.is_empty() {
            return g.to_vec();
        }
        if g.is_empty() {
            return f.to_vec();
        }
        if f.len() == g.len() {
            return strip(f.iter().zip(g).map(|(a, b)| (a + b).mod_floor(p)).collect());
        }
        let (hi, lo) = if f.len() > g.len() { (f, g) } else { (g, f) };
        let k = hi.len() - lo.len();
        let mut h = hi[..k].to_vec();
        h.extend(hi[k..].iter().zip(lo).map(|(a, b)| (a + b).mod_floor(p)));
        h
    }

    fn sub(f: &[BigInt], g: &[BigInt], p: &BigInt) -> G {
        if g.is_empty() {
            return f.to_vec();
        }
        if f.is_empty() {
            return neg(g, p);
        }
        if f.len() == g.len() {
            return strip(f.iter().zip(g).map(|(a, b)| (a - b).mod_floor(p)).collect());
        }
        if f.len() > g.len() {
            let k = f.len() - g.len();
            let mut h = f[..k].to_vec();
            h.extend(f[k..].iter().zip(g).map(|(a, b)| (a - b).mod_floor(p)));
            h
        } else {
            let k = g.len() - f.len();
            let mut h = neg(&g[..k], p);
            h.extend(f.iter().zip(&g[k..]).map(|(a, b)| (a - b).mod_floor(p)));
            h
        }
    }

    /// Count `products` of residues as work.
    fn charge(products: usize, p: &BigInt) {
        bela_par::work::charge_with(|| {
            let words = usize::try_from(p.bits() / 64).unwrap_or(usize::MAX);
            let one = words.saturating_mul(words).saturating_add(10);
            products.saturating_mul(one) / 64
        });
    }

    pub fn mul(f: &[BigInt], g: &[BigInt], p: &BigInt) -> G {
        if f.is_empty() || g.is_empty() {
            return vec![];
        }
        charge(f.len() * g.len(), p);
        let (df, dg) = (f.len() - 1, g.len() - 1);
        let mut h = Vec::with_capacity(df + dg + 1);
        for i in 0..=df + dg {
            let mut c = BigInt::zero();
            for j in i.saturating_sub(dg)..=i.min(df) {
                c += &f[j] * &g[i - j];
            }
            h.push(c.mod_floor(p));
        }
        strip(h)
    }

    fn mul_ground(f: &[BigInt], a: &BigInt, p: &BigInt) -> G {
        if a.is_zero() {
            return vec![];
        }
        f.iter().map(|b| (a * b).mod_floor(p)).collect()
    }

    pub fn div(f: &[BigInt], g: &[BigInt], p: &BigInt) -> PResult<(G, G)> {
        if g.is_empty() {
            return Err(PolyError::ZeroDivision);
        }
        if f.len() < g.len() {
            return Ok((vec![], f.to_vec()));
        }
        let (df, dg) = (f.len() - 1, g.len() - 1);
        charge((df - dg + 1) * g.len(), p);
        if bela_par::work::stop() {
            return Err(stopped());
        }
        let inv = invert(&g[0], p)?;
        let mut h = f.to_vec();
        let dq = df - dg;
        for i in 0..=df {
            let mut coeff = h[i].clone();
            if dg >= 1 {
                let lo = dg.saturating_sub(i);
                let hi = (df - i).min(dg - 1);
                if lo <= hi {
                    for j in lo..=hi {
                        coeff -= &h[i + j - dg] * &g[dg - j];
                    }
                }
            }
            if i <= dq {
                coeff *= &inv;
            }
            h[i] = coeff.mod_floor(p);
        }
        let r = strip(h[dq + 1..].to_vec());
        h.truncate(dq + 1);
        Ok((h, r))
    }

    pub fn rem(f: &[BigInt], g: &[BigInt], p: &BigInt) -> PResult<G> {
        Ok(div(f, g, p)?.1)
    }

    fn monic(f: &[BigInt], p: &BigInt) -> PResult<(BigInt, G)> {
        match f.first() {
            None => Ok((BigInt::zero(), vec![])),
            Some(lc) if lc.is_one() => Ok((lc.clone(), f.to_vec())),
            Some(lc) => Ok((lc.clone(), mul_ground(f, &invert(lc, p)?, p))),
        }
    }

    pub fn add_mul(f: &[BigInt], g: &[BigInt], h: &[BigInt], p: &BigInt) -> G {
        add(f, &mul(g, h, p), p)
    }

    fn sub_mul(f: &[BigInt], g: &[BigInt], h: &[BigInt], p: &BigInt) -> G {
        sub(f, &mul(g, h, p), p)
    }

    /// `gf_gcdex(f, g, p, K)`.
    pub fn gcdex(f: &[BigInt], g: &[BigInt], p: &BigInt) -> PResult<(G, G, G)> {
        if f.is_empty() && g.is_empty() {
            return Ok((vec![BigInt::one()], vec![], vec![]));
        }
        let (p0, mut r0) = monic(f, p)?;
        let (p1, mut r1) = monic(g, p)?;
        if f.is_empty() {
            return Ok((vec![], vec![invert(&p1, p)?], r1));
        }
        if g.is_empty() {
            return Ok((vec![invert(&p0, p)?], vec![], r0));
        }
        let (mut s0, mut s1) = (vec![invert(&p0, p)?], vec![]);
        let (mut t0, mut t1) = (vec![], vec![invert(&p1, p)?]);
        loop {
            let (q, r) = div(&r0, &r1, p)?;
            if r.is_empty() {
                break;
            }
            let (lc, nr1) = monic(&r, p)?;
            r0 = std::mem::replace(&mut r1, nr1);
            let inv = invert(&lc, p)?;
            let s = sub_mul(&s0, &s1, &q, p);
            let t = sub_mul(&t0, &t1, &q, p);
            s0 = std::mem::replace(&mut s1, mul_ground(&s, &inv, p));
            t0 = std::mem::replace(&mut t1, mul_ground(&t, &inv, p));
        }
        Ok((s1, t1, r1))
    }
}

// -- trial division and bounds ----------------------------------------------------------

/// `dup_trial_division(f, factors, K)`: the multiplicity of each factor.
pub fn dup_trial_division(
    f: &[Coef],
    factors: &[Vec<Coef>],
    k: &Dom,
) -> PResult<Factors<Vec<Coef>>> {
    let mut result = vec![];
    let mut f = f.to_vec();
    for factor in factors {
        let mut m = 0;
        loop {
            let (q, r) = dup_div(&f, factor, k)?;
            if !r.is_empty() {
                break;
            }
            f = q;
            m += 1;
        }
        if m == 0 {
            return Err(PolyError::Other("trial division failed".into()));
        }
        result.push((factor.clone(), m));
    }
    sort_dup_factors(&mut result);
    Ok(result)
}

/// `dmp_trial_division(f, factors, u, K)`.
pub fn dmp_trial_division(f: &Dmp, factors: &[Dmp], u: usize, k: &Dom) -> PResult<Factors<Dmp>> {
    let mut result = vec![];
    let mut f = f.clone();
    for factor in factors {
        let mut m = 0;
        loop {
            let (q, r) = dmp_div(&f, factor, u, k)?;
            if !dmp_zero_p(&r, u) {
                break;
            }
            f = q;
            m += 1;
        }
        if m == 0 {
            return Err(PolyError::Other("trial division failed".into()));
        }
        result.push((factor.clone(), m));
    }
    sort_dmp_factors(&mut result);
    Ok(result)
}

/// SymPy's `binomial(n, k)` of integers: 0 for `k < 0`, `(-1)**k *
/// binomial(k - n - 1, k)` for a negative `n` (`binomial(-1, 0)` is 1, as
/// the bound of a constant polynomial reads it).
fn binomial(n: i64, k: i64) -> BigInt {
    if k < 0 {
        return BigInt::zero();
    }
    if n < 0 {
        let r = binomial(k - n - 1, k);
        return if k % 2 == 0 { r } else { -r };
    }
    if k > n {
        return BigInt::zero();
    }
    let mut r = BigInt::one();
    for i in 0..k {
        r = r * (n - i) / (i + 1);
    }
    r
}

/// `dup_zz_mignotte_bound(f, K)`: the Knuth-Cohen variant of Mignotte's
/// bound.
pub fn dup_zz_mignotte_bound(f: &[Coef]) -> BigInt {
    let d = dup_degree(f);
    let delta = (d + 1).div_euclid(2); // ceil(d / 2), d >= 0
    let delta2 = (delta + 1).div_euclid(2);
    let eucl_norm = isqrt(&f.iter().map(|c| z(c) * z(c)).sum::<BigInt>());
    let t1 = binomial(delta - 1, delta2);
    let t2 = binomial(delta - 1, delta2 - 1);
    let lc = z(&dup_lc(f, &ZZ)).abs();
    let bound: BigInt = t1 * eucl_norm + t2 * lc + z(&dup_max_norm(f, &ZZ));
    // ceil(bound / 2) * 2
    let bound: BigInt = bound + 1;
    bound.div_floor(&BigInt::from(2)) * 2
}

/// `dmp_zz_mignotte_bound(f, u, K)`.
pub fn dmp_zz_mignotte_bound(f: &Dmp, u: usize) -> BigInt {
    let a = z(&dmp_max_norm(f, u, &ZZ)).clone();
    let b = z(&dmp_ground_lc(f, u, &ZZ)).abs();
    let n: i64 = dmp_degree_list(f, u).iter().sum();
    isqrt(&BigInt::from(n + 1)) * (BigInt::one() << n as usize) * a * b
}

// -- Hensel lifting and Zassenhaus ------------------------------------------------------------

type Dup = Vec<Coef>;

/// Monic division in ZZ/modulus, used when the caller only needs the
/// reduced quotient and remainder. Reduce each leading coefficient before
/// using it, but defer tail reductions until those coefficients are needed.
/// Every update product is bounded by modulus**2: an accumulator's magnitude
/// is at most its original magnitude plus count*modulus**2, not exponential
/// in the number of elimination steps as in unrestricted ZZ division.
fn dup_zz_monic_div_mod(f: &[Coef], g: &[Coef], modulus: &BigInt) -> PResult<(Dup, Dup)> {
    #[cfg(test)]
    let _stage = stage_profile::span("arithmetic.monic_mod_div");
    if g.first().is_none_or(|lc| !z(lc).is_one()) {
        return dup_div(f, g, &ZZ);
    }
    if f.len() < g.len() {
        return Ok((vec![], f.to_vec()));
    }
    debug_assert!(modulus.is_positive());
    let count = f.len() - g.len() + 1;
    // A dot product has at most min(count, degree(g)) terms, each below
    // modulus². Use fixed-width accumulators when that bound fits, and
    // reduce once per quotient or remainder coefficient.
    let terms = count.min(g.len() - 1) as u64;
    let bits = 2 * modulus.bits() + u64::from(u64::BITS - terms.leading_zeros());
    if count >= 6
        && terms >= 3
        && bits <= 128
        && let Some(word) = modulus.to_u64()
    {
        return Ok(dup_zz_monic_word_div(
            f,
            &g[1..],
            count,
            modulus,
            word,
            bits <= 64,
        ));
    }
    let divisor: Vec<BigInt> = g.iter().map(|c| z(c).mod_floor(modulus)).collect();
    let mut remainder: Vec<BigInt> = f.iter().map(|c| z(c).clone()).collect();
    let mut quotient = Vec::with_capacity(count);
    for i in 0..count {
        let coefficient = remainder[i].mod_floor(modulus);
        if !coefficient.is_zero() {
            for j in 1..g.len() {
                remainder[i + j] -= &coefficient * &divisor[j];
            }
        }
        quotient.push(cz(coefficient));
    }
    let remainder = remainder
        .into_iter()
        .skip(count)
        .map(|c| cz(c.mod_floor(modulus)))
        .collect();
    Ok((dup_strip(quotient), dup_strip(remainder)))
}

/// Monic division as the truncated power-series recurrence, with the
/// divisor's leading unit omitted from `tail`. Read only quotient entries
/// already computed and replace each original dividend coefficient in place.
fn dup_zz_monic_word_div(
    f: &[Coef],
    tail: &[Coef],
    count: usize,
    modulus: &BigInt,
    word: u64,
    narrow: bool,
) -> (Dup, Dup) {
    let residue = |c: &Coef| {
        if let Some(n) = z(c).to_i128() {
            n.rem_euclid(i128::from(word)) as u64
        } else {
            z(c).mod_floor(modulus).to_u64().expect("word residue")
        }
    };
    let tail: Vec<_> = tail.iter().map(residue).collect();
    let mut h: Vec<_> = f.iter().map(residue).collect();
    for i in 0..h.len() {
        let lo = i.saturating_sub(tail.len());
        let hi = i.min(count);
        let products = || h[lo..hi].iter().rev().zip(&tail[i - hi..i - lo]);
        let s = if narrow {
            products().map(|(&a, &b)| a * b).sum::<u64>() % word
        } else {
            (products()
                .map(|(&a, &b)| u128::from(a) * u128::from(b))
                .sum::<u128>()
                % u128::from(word)) as u64
        };
        h[i] = if h[i] >= s {
            h[i] - s
        } else {
            word - (s - h[i])
        };
    }
    let to_poly = |v: &[u64]| dup_strip(v.iter().copied().map(cz).collect());
    (to_poly(&h[..count]), to_poly(&h[count..]))
}

/// `dup_zz_hensel_step(m, f, g, h, s, t, K)`: lift `f = g*h (mod m)` to
/// `mod m**2`.
pub fn dup_zz_hensel_step(
    m: &BigInt,
    f: &[Coef],
    g: &[Coef],
    h: &[Coef],
    s: &[Coef],
    t: &[Coef],
) -> PResult<(Dup, Dup, Dup, Dup)> {
    dup_zz_hensel_step_to(&cz(m * m), f, g, h, s, t)
}

/// Lift from modulus m to a multiple of m that divides m^2. The two
/// corrections are multiples of m, so their products vanish modulo target.
fn dup_zz_hensel_step_to(
    target: &Coef,
    f: &[Coef],
    g: &[Coef],
    h: &[Coef],
    s: &[Coef],
    t: &[Coef],
) -> PResult<(Dup, Dup, Dup, Dup)> {
    #[cfg(test)]
    let _stage = stage_profile::span("hensel.step");
    let k = &ZZ;
    let (gg, hh) = dup_zz_hensel_factors(target, f, g, h, s, t)?;
    let u = dup_add(&dup_mul(s, &gg, k), &dup_mul(t, &hh, k), k);
    let b = dup_trunc(&dup_sub(&u, &[k.one()], k), target, k)?;
    let (c, d) = dup_zz_monic_div_mod(&dup_mul(s, &b, k), &hh, z(target))?;
    let c = dup_trunc(&c, target, k)?;
    let d = dup_trunc(&d, target, k)?;
    let u = dup_add(&dup_mul(t, &b, k), &dup_mul(&c, &gg, k), k);
    let ss = dup_trunc(&dup_sub(s, &d, k), target, k)?;
    let tt = dup_trunc(&dup_sub(t, &u, k), target, k)?;
    Ok((gg, hh, ss, tt))
}

/// Fail once a limit or the user ended the computation. For long steps.
pub(crate) fn within_work() -> PResult<()> {
    if bela_par::work::stop_now() {
        return Err(stopped());
    }
    Ok(())
}

pub mod factor_source;
pub mod hensel_source;
mod hensel_tree;

/// Factor correction without the Bezout correction. The final quadratic
/// lifting step never consumes another Bezout pair, even at internal nodes
/// of the factor tree; its children recompute their own pair modulo p.
fn dup_zz_hensel_factors(
    mm: &Coef,
    f: &[Coef],
    g: &[Coef],
    h: &[Coef],
    s: &[Coef],
    t: &[Coef],
) -> PResult<(Dup, Dup)> {
    #[cfg(test)]
    let _stage = stage_profile::span("hensel.factor_correction");
    within_work()?;
    let k = &ZZ;
    let e = dup_trunc(&dup_sub_mul(f, g, h, k), mm, k)?;
    let (q, r) = dup_zz_monic_div_mod(&dup_mul(s, &e, k), h, z(mm))?;
    let q = dup_trunc(&q, mm, k)?;
    let r = dup_trunc(&r, mm, k)?;
    let u = dup_add(&dup_mul(t, &e, k), &dup_mul(&q, g, k), k);
    let gg = dup_trunc(&dup_add(g, &u, k), mm, k)?;
    let hh = dup_trunc(&dup_add(h, &r, k), mm, k)?;
    Ok((gg, hh))
}

/// `dup_zz_hensel_lift(p, f, f_list, l, K)`: lift the modular factors of
/// `f` to `mod p**l`.
pub fn dup_zz_hensel_lift(p: u64, f: &[Coef], f_list: &[Dup], l: usize) -> PResult<Vec<Dup>> {
    #[cfg(test)]
    let _stage = stage_profile::span("hensel.lift");
    let k = &ZZ;
    let r = f_list.len();
    if r == 1 {
        let lc = dup_lc(f, k);
        let pl = BigInt::from(p).pow(l as u32);
        let s = int_gcdex(z(&lc), &pl).0;
        let ff = dup_mul_ground(f, &cz(s), k);
        return Ok(vec![dup_trunc(&ff, &cz(pl), k)?]);
    }
    if l == 0 {
        return Err(PolyError::Value("expected a positive input".into()));
    }
    if r == 0 {
        return Err(PolyError::Other(
            "IndexError: list index out of range".into(),
        ));
    }
    let kk = r / 2;
    let d = (l as f64).log2().ceil() as usize;
    let (g, h) = hensel_split(p, f, f_list, d, true)?;
    let mut out = dup_zz_hensel_lift(p, &g, &f_list[..kk], l)?;
    out.extend(dup_zz_hensel_lift(p, &h, &f_list[kk..], l)?);
    Ok(out)
}

fn hensel_split(
    p: u64,
    f: &[Coef],
    f_list: &[Dup],
    steps: usize,
    skip_final_bezout: bool,
) -> PResult<(Dup, Dup)> {
    let lc = dup_lc(f, &ZZ);
    let mut m = BigInt::from(p);
    let kk = f_list.len() / 2;
    let mut g = gf_from_int_poly(&[lc], p);
    for fi in &f_list[..kk] {
        g = gf_mul(&g, &gf_from_int_poly(fi, p), p);
    }
    let mut h = gf_from_int_poly(&f_list[kk], p);
    for fi in &f_list[kk + 1..] {
        h = gf_mul(&h, &gf_from_int_poly(fi, p), p);
    }
    let (s, t, _) = gf_gcdex(&g, &h, p)?;
    let (mut g, mut h) = (gf_to_int_poly(&g, p, true), gf_to_int_poly(&h, p, true));
    let (mut s, mut t) = (gf_to_int_poly(&s, p, true), gf_to_int_poly(&t, p, true));
    for i in 0..steps {
        let last = skip_final_bezout && i + 1 == steps && h.first().is_some_and(|c| z(c).is_one());
        #[cfg(test)]
        let last = last && !bela_polys::factor_profile::reference_division();
        if last {
            (g, h) = dup_zz_hensel_factors(&cz(&m * &m), f, &g, &h, &s, &t)?;
        } else {
            (g, h, s, t) = dup_zz_hensel_step(&m, f, &g, &h, &s, &t)?;
            m = &m * &m;
        }
    }
    Ok((g, h))
}

fn test_pl(fc: &BigInt, q: &BigInt, pl: &BigInt) -> bool {
    let q = if *q > pl.div_floor(&BigInt::from(2)) {
        q - pl
    } else {
        q.clone()
    };
    q.is_zero() || fc.mod_floor(&q).is_zero()
}

/// `itertools.combinations(items, s)`, in order.
fn combinations(items: &[usize], s: usize) -> impl Iterator<Item = Vec<usize>> + '_ {
    let n = items.len();
    let mut indices = (s <= n).then(|| (0..s).collect::<Vec<_>>());
    // A resource-limited lattice attempt may fall back here. Stream the
    // unchanged subset order instead of allocating binomial(n,s) vectors.
    std::iter::from_fn(move || {
        let idx = indices.as_mut()?;
        let out = idx.iter().map(|&i| items[i]).collect();
        if let Some(i) = (0..s).rev().find(|&i| idx[i] != i + n - s) {
            idx[i] += 1;
            for j in i + 1..s {
                idx[j] = idx[j - 1] + 1;
            }
        } else {
            indices = None;
        }
        Some(out)
    })
}

/// `dup_zz_zassenhaus(f, K)`: factor a square-free, primitive `f` with
/// positive leading coefficient.
pub fn dup_zz_zassenhaus(f: &[Coef]) -> PResult<Vec<Dup>> {
    let k = &ZZ;
    let n = dup_degree(f);
    if n == 1 {
        return Ok(vec![f.to_vec()]);
    }
    let n = n as usize;
    let mut f = f.to_vec();
    let fc = z(f.last().unwrap()).clone();
    let aa = z(&dup_max_norm(&f, k)).clone();
    let mut b = z(&dup_lc(&f, k)).clone();
    let bb = (isqrt(&BigInt::from(n + 1)) * (BigInt::one() << n) * &aa * &b).abs();
    let cc = BigInt::from(n + 1).pow(2 * n as u32) * aa.pow(2 * n as u32 - 1);
    let gamma = (2.0 * log2_big(&cc)).ceil() as i64;
    let bound = (2.0 * gamma as f64 * (gamma as f64).ln()) as i64;
    // Local factor count predicts recombination work (Practical Polynomial
    // Factoring in Polynomial Time, §2.1). Once there are few enough local
    // factors, another complete DDF costs more than it saves on typical
    // inputs. Keep the wider search for inputs with many local factors.
    #[cfg(test)]
    let prime_stage = stage_profile::span("modular.prime_ddf");
    let mut best = None;
    let mut trials = 0;
    for px in 2..=bound.max(2) as u64 {
        if !isprime_u64(px) || b.mod_floor(&BigInt::from(px)).is_zero() {
            continue;
        }
        let ff = gf_from_int_poly(&f, px);
        if !gf_sqf_p(&ff, px)? {
            continue;
        }
        let monic = gf_monic(&ff, px)?.1;
        trials += 1;
        let limit = best.as_ref().map_or(usize::MAX, |(_, _, count)| *count);
        if let Some(ddf) = gf_ddf_zassenhaus_bounded(&monic, px, limit)? {
            let count = ddf
                .iter()
                .map(|(g, d)| gf_degree(g) as usize / d)
                .sum::<usize>();
            if count == 1 {
                // The leading coefficient survived reduction, so an
                // irreducible reduction proves integer irreducibility.
                return Ok(vec![f]);
            }
            best = Some((px, ddf, count));
        }
        let count = best.as_ref().map_or(usize::MAX, |(_, _, count)| *count);
        // Up to six factors permit at most 31 complementary subsets; up
        // to ten permit at most 511. With more, it remains worthwhile to
        // screen the full initial batch of reductions.
        if count <= 6 || (trials >= 2 && count <= 10) || trials == 5 {
            break;
        }
    }
    #[cfg(test)]
    drop(prime_stage);
    let (p, ddf, _) = best.ok_or_else(|| PolyError::Value("no usable Zassenhaus prime".into()))?;
    #[cfg(test)]
    let edf_stage = stage_profile::span("modular.edf");
    let mut fsqf = vec![];
    for (g, d) in &ddf {
        fsqf.extend(gf_edf_zassenhaus(g, *d, p)?);
    }
    sort_factors(&mut fsqf);
    #[cfg(test)]
    drop(edf_stage);
    let l = (ln_big(&(2 * &bb + 1)) / (p as f64).ln()).ceil() as usize;
    let modular: Vec<Dup> = fsqf.iter().map(|ff| gf_to_int_poly(ff, p, true)).collect();
    if let Some(mut factors) = van_hoeij::recombine(&f, &modular, p, l)? {
        sort_dups(&mut factors);
        return Ok(factors);
    }
    let g = hensel_tree::lift(p, &f, &modular, l)?;
    let mut sorted_t: Vec<usize> = (0..g.len()).collect();
    let mut factors = vec![];
    let mut s = 1;
    let pl = BigInt::from(p).pow(l as u32);
    let plc = cz(pl.clone());
    'outer: while 2 * s <= sorted_t.len() {
        let remaining = sorted_t.clone();
        for subset in combinations(&remaining, s) {
            // There may be exponentially many of them.
            bela_par::work::charge(subset.len() * n);
            within_work()?;
            let mut gg;
            if b.is_one() {
                let mut q = BigInt::one();
                for &i in &subset {
                    q *= z(g[i].last().unwrap());
                }
                let q = q.mod_floor(&pl);
                if !test_pl(&fc, &q, &pl) {
                    continue;
                }
                gg = vec![];
            } else {
                gg = vec![cz(b.clone())];
                for &i in &subset {
                    gg = dup_mul(&gg, &g[i], k);
                }
                gg = dup_trunc(&gg, &plc, k)?;
                gg = dup_primitive(&gg, k)?.1;
                let q = z(gg.last().unwrap());
                if !q.is_zero() && !fc.mod_floor(q).is_zero() {
                    continue;
                }
            }
            if b.is_one() {
                gg = vec![cz(b.clone())];
                for &i in &subset {
                    gg = dup_mul(&gg, &g[i], k);
                }
                gg = dup_trunc(&gg, &plc, k)?;
            }
            // SymPy multiplies out the complementary lifted factors `H`
            // (`O(n**2)` products of `p**l`-sized coefficients) and accepts
            // when the Mignotte bound `|G|_1*|H|_1 <= B` holds, which is
            // exactly when `G` is a true factor (the bound holds for every
            // factorization of `b*f`, and `p**l > 2*B` makes the symmetric
            // residues exact). Dividing `f` by the primitive `G` decides the
            // same, and its quotient is `primitive(H)`: the factors, and
            // the rest, are the same.
            let gp = dup_primitive(&gg, k)?.1;
            if dup_degree(&gp) > 0 {
                let (quo, rem) = crate::densearith::dup_rr_div(&f, &gp, k)?;
                if rem.is_empty() {
                    sorted_t.retain(|i| !subset.contains(i));
                    factors.push(gp);
                    f = quo;
                    b = z(&dup_lc(&f, k)).clone();
                    continue 'outer;
                }
            }
        }
        s += 1;
    }
    factors.push(f);
    sort_dups(&mut factors);
    Ok(factors)
}

// -- cyclotomic polynomials ---------------------------------------------------------------

fn cyclotomic_decompose(n: u64) -> PResult<Vec<Dup>> {
    let k = &ZZ;
    let mut hs = vec![vec![k.one(), k.neg(&k.one())]];
    for (p, e) in factorint(n) {
        let mut q: Vec<Dup> = hs
            .iter()
            .map(|h| dup_quo(&dup_inflate(h, p as usize, k), h, k))
            .collect::<PResult<_>>()?;
        hs.extend(q.iter().cloned());
        for _ in 1..e {
            q = q.iter().map(|h| dup_inflate(h, p as usize, k)).collect();
            hs.extend(q.iter().cloned());
        }
    }
    Ok(hs)
}

/// `dup_zz_cyclotomic_poly(n, K)`: the `n`-th cyclotomic polynomial.
pub fn dup_zz_cyclotomic_poly(n: u64) -> PResult<Dup> {
    let k = &ZZ;
    let mut h = vec![k.one(), k.neg(&k.one())];
    for (p, e) in factorint(n) {
        h = dup_quo(&dup_inflate(&h, p as usize, k), &h, k)?;
        h = dup_inflate(&h, (p as usize).pow(e - 1), k);
    }
    Ok(h)
}

#[cfg(test)]
#[path = "factortools/cyclotomic_tests.rs"]
mod cyclotomic_tests;

/// Whether `f` is a cyclotomic polynomial, which is irreducible. It can split
/// into many factors modulo each prime, so that Zassenhaus' search for a true
/// factor tries exponentially many products of them.
///
/// With `r` the product of the primes of `n`, `Phi_n(x) = Phi_r(x**(n/r))`,
/// where `Phi_r` has the degree `phi(r)` and the second coefficient `-mu(r)`,
/// not zero. So `f` determines `n/r`, and few `r` are left to compare.
fn dup_zz_is_cyclotomic(f: &[Coef]) -> PResult<bool> {
    /// Above this degree the table below is too large.
    const MOST: usize = 1 << 20;
    let k = &ZZ;
    let one = |c: &Coef| k.is_one(c);
    if f.len() < 2 || !one(&f[0]) || !one(&f[f.len() - 1]) {
        return Ok(false);
    }
    if f.iter().ne(f.iter().rev()) {
        return Ok(false);
    }
    // f(x) = h(x**m) with the largest m.
    let m = (1..f.len())
        .filter(|i| !f[*i].is_zero())
        .fold(0usize, |m, i| m.gcd(&i));
    let h: Dup = f.iter().step_by(m).cloned().collect();
    let degree = h.len() - 1;
    let odd = one(&h[1]);
    if degree > MOST || !(odd || one(&k.neg(&h[1]))) {
        return Ok(false);
    }
    // r < 7*phi(r) for each r below 10**9.
    let size = 7 * degree + 1;
    let mut phi: Vec<usize> = (0..size).collect();
    for p in 2..size {
        if phi[p] == p {
            for multiple in (p..size).step_by(p) {
                phi[multiple] -= phi[multiple] / p;
            }
        }
    }
    let primes_of_m = factorint(m as u64);
    for r in 2..size as u64 {
        if phi[r as usize] != degree || primes_of_m.iter().any(|(p, _)| r % p != 0) {
            continue;
        }
        let primes = factorint(r);
        if primes.iter().any(|(_, e)| *e != 1) || (primes.len() % 2 == 1) != odd {
            continue;
        }
        if dup_zz_cyclotomic_poly(r)? == h {
            return Ok(true);
        }
    }
    Ok(false)
}

/// `dup_zz_cyclotomic_factor(f, K)`: the factors of `x**n - 1` or
/// `x**n + 1`, or `None` for other polynomials.
pub fn dup_zz_cyclotomic_factor(f: &[Coef]) -> PResult<Option<Vec<Dup>>> {
    dup_zz_cyclotomic_factor_in(f, &ZZ)
}

fn dup_zz_cyclotomic_factor_in(f: &[Coef], k: &Dom) -> PResult<Option<Vec<Dup>>> {
    let (lc_f, tc_f) = (dup_lc(f, k), dup_tc(f, k));
    if dup_degree(f) <= 0 {
        return Ok(None);
    }
    if !k.is_one(&lc_f) || !(k.is_one(&tc_f) || k.is_one(&k.neg(&tc_f))) {
        return Ok(None);
    }
    if f[1..f.len() - 1].iter().any(|c| !c.is_zero()) {
        return Ok(None);
    }
    let n = dup_degree(f) as u64;
    let convert = |polys: Vec<Dup>| {
        polys
            .into_iter()
            .map(|f| dup_convert(&f, &ZZ, k))
            .collect::<Vec<_>>()
    };
    let ff = convert(cyclotomic_decompose(n)?);
    if !k.is_one(&tc_f) {
        return Ok(Some(ff));
    }
    let hs = convert(cyclotomic_decompose(2 * n)?)
        .into_iter()
        .filter(|h| !ff.contains(h))
        .collect();
    Ok(Some(hs))
}

/// `dup_cyclotomic_p(f, K, irreducible)`: whether `f` is a cyclotomic
/// polynomial.
pub fn dup_cyclotomic_p(f: &[Coef], k: &Dom, irreducible: bool) -> PResult<bool> {
    let f = match k {
        // SymPy converts to ZZ, and a non-integer coefficient fails.
        Dom::QQ => {
            if !f.iter().all(z_int) {
                return Ok(false);
            }
            dup_convert(f, &Dom::QQ, &ZZ)
        }
        Dom::ZZ => f.to_vec(),
        _ => return Ok(false),
    };
    let k = &ZZ;
    let (lc, tc) = (dup_lc(&f, k), dup_tc(&f, k));
    if !k.is_one(&lc) || !(k.is_one(&tc) || k.is_one(&k.neg(&tc))) {
        return Ok(false);
    }
    if !irreducible {
        let (coeff, factors) = dup_factor_list(&f, k)?;
        if !k.is_one(&coeff) || factors != [(f.clone(), 1)] {
            return Ok(false);
        }
    }
    let n = dup_degree(&f);
    let (mut g, mut h) = (vec![], vec![]);
    let mut i = n;
    while i >= 0 {
        g.insert(0, f[i as usize].clone());
        i -= 2;
    }
    let mut i = n - 1;
    while i >= 0 {
        h.insert(0, f[i as usize].clone());
        i -= 2;
    }
    let g = dup_sqr(&dup_strip(g), k);
    let h = dup_sqr(&dup_strip(h), k);
    let mut ff = dup_sub(&g, &dup_lshift(&h, 1, k), k);
    if k.is_negative(&dup_lc(&ff, k)) {
        ff = dup_neg(&ff, k);
    }
    if ff == f {
        return Ok(true);
    }
    let mut g = dup_mirror(&f, k);
    if k.is_negative(&dup_lc(&g, k)) {
        g = dup_neg(&g, k);
    }
    if ff == g && dup_cyclotomic_p(&g, k, false)? {
        return Ok(true);
    }
    let gg = dup_sqf_part(&ff, k)?;
    Ok(dup_sqr(&gg, k) == ff && dup_cyclotomic_p(&gg, k, false)?)
}

fn z_int(c: &Coef) -> bool {
    match c {
        Coef::Int(_) => true,
        Coef::Rat(r) => r.is_integer(),
        _ => false,
    }
}

// -- univariate factorization over ZZ ---------------------------------------------------------

/// `dup_zz_irreducible_p(f, K)`: Eisenstein's criterion — `true` when it
/// proves `f` irreducible (SymPy returns `None` otherwise).
pub fn dup_zz_irreducible_p(f: &[Coef]) -> bool {
    let k = &ZZ;
    let (lc, tc) = (z(&dup_lc(f, k)).clone(), z(&dup_tc(f, k)).clone());
    let e_fc = z(&crate::densetools::dup_content(&f[1.min(f.len())..], k)).clone();
    if e_fc.is_zero() {
        return false;
    }
    let Some(n) = num_traits::ToPrimitive::to_u64(&e_fc.abs()) else {
        return false;
    };
    for (p, _) in factorint(n) {
        let p = BigInt::from(p);
        if !lc.mod_floor(&p).is_zero() && !tc.mod_floor(&(&p * &p)).is_zero() {
            return true;
        }
    }
    false
}

/// `dup_zz_factor_sqf(f, K)`: the content and the irreducible factors of a
/// square-free `f`.
pub fn dup_zz_factor_sqf(f: &[Coef]) -> PResult<(Coef, Vec<Dup>)> {
    let k = &ZZ;
    let (mut cont, mut g) = dup_primitive(f, k)?;
    let n = dup_degree(&g);
    if k.is_negative(&dup_lc(&g, k)) {
        cont = k.neg(&cont);
        g = dup_neg(&g, k);
    }
    if n <= 0 {
        return Ok((cont, vec![]));
    }
    if n == 1 {
        return Ok((cont, vec![g]));
    }
    if cfg::flag("USE_IRREDUCIBLE_IN_FACTOR") && dup_zz_irreducible_p(&g) {
        return Ok((cont, vec![g]));
    }
    if cfg::flag("USE_CYCLOTOMIC_FACTOR") && dup_zz_is_cyclotomic(&g)? {
        return Ok((cont, vec![g]));
    }
    let cyclotomic = if cfg::flag("USE_CYCLOTOMIC_FACTOR") {
        dup_zz_cyclotomic_factor(&g)?
    } else {
        None
    };
    let mut factors = match cyclotomic {
        Some(fs) => fs,
        None => dup_zz_zassenhaus(&g)?,
    };
    sort_dups(&mut factors);
    Ok((cont, factors))
}

/// `dup_zz_factor(f, K)`: the content and the irreducible factors with
/// multiplicities.
pub fn dup_zz_factor(f: &[Coef]) -> PResult<(Coef, Factors<Dup>)> {
    dup_zz_factor_with(f, false)
}

/// `dup_zz_factor` for callers that sort the factors: the linear factors
/// of a polynomial of degree at least 8 come out first (see
/// [`rational_roots`]), Zassenhaus factors the rest.
fn dup_zz_factor_unordered(f: &[Coef]) -> PResult<(Coef, Factors<Dup>)> {
    dup_zz_factor_with(f, true)
}

fn dup_zz_factor_with(f: &[Coef], roots_first: bool) -> PResult<(Coef, Factors<Dup>)> {
    use crate::integer_backend::{self, IntegerPoly};
    if cfg::flag("USE_CYCLOTOMIC_FACTOR") && dup_zz_is_cyclotomic(f)? {
        return Ok((ZZ.one(), vec![(f.to_vec(), 1)]));
    }
    let (c, factors) = integer_backend::factor(IntegerPoly::Uni(f), roots_first)?;
    Ok((
        c,
        factors
            .into_iter()
            .map(|(f, m)| (f.into_leaf(), m))
            .collect(),
    ))
}

pub(crate) fn dup_zz_factor_rust(f: &[Coef], roots_first: bool) -> PResult<(Coef, Factors<Dup>)> {
    let k = &ZZ;
    let (mut cont, mut g) = dup_primitive(f, k)?;
    let n = dup_degree(&g);
    if k.is_negative(&dup_lc(&g, k)) {
        cont = k.neg(&cont);
        g = dup_neg(&g, k);
    }
    if n <= 0 {
        return Ok((cont, vec![]));
    }
    if n == 1 {
        return Ok((cont, vec![(g, 1)]));
    }
    if cfg::flag("USE_IRREDUCIBLE_IN_FACTOR") && dup_zz_irreducible_p(&g) {
        return Ok((cont, vec![(g, 1)]));
    }
    let n = dup_degree(&g);
    // A square-free reduction modulo a small prime proves `g` square-free
    // without the gcd with its derivative (the square-free part of a
    // square-free, primitive `g` with positive leading coefficient is `g`).
    let image = if roots_first && n >= 8 {
        rational_roots::squarefree_modulo_small_prime(&g)?
    } else {
        None
    };
    // `prim` (the primitive input) is kept when its square-free part differs.
    let (prim, g) = if image.is_some() {
        (None, g)
    } else {
        let sqf = dup_sqf_part(&g, k)?;
        (Some(g), sqf)
    };
    let squarefree = dup_degree(&g) == n;
    let cyclotomic = if cfg::flag("USE_CYCLOTOMIC_FACTOR") {
        dup_zz_cyclotomic_factor(&g)?
    } else {
        None
    };
    let hs = match cyclotomic {
        Some(fs) => fs,
        None if roots_first && dup_degree(&g) >= 8 => {
            match rational_roots::dup_zz_linear_factors(&g, image)? {
                Some((mut linear, rest)) => {
                    match dup_degree(&rest) {
                        ..=0 => {}
                        1 => linear.push(rest),
                        _ => linear.extend(dup_zz_zassenhaus(&rest)?),
                    }
                    linear
                }
                None => dup_zz_zassenhaus(&g)?,
            }
        }
        None => dup_zz_zassenhaus(&g)?,
    };
    if squarefree {
        // Every factor of a square-free polynomial divides it once: the
        // trial divisions (two of the whole polynomial per factor) can only
        // find multiplicity 1. Wang's univariate images can have a degree
        // in the hundreds of thousands, where each division copies them.
        let mut result: Factors<Dup> = hs.into_iter().map(|h| (h, 1)).collect();
        sort_dup_factors(&mut result);
        return Ok((cont, result));
    }
    // Each factor of the square-free part `g` divides it once, so its
    // multiplicity is one more than in `prim / g`. Dividing that (usually
    // small) quotient replaces the trial divisions of the whole input.
    let prim = prim.expect("the square-free part is computed when it differs");
    let mut rest = dup_quo(&prim, &g, k)?;
    let mut result: Factors<Dup> = Vec::with_capacity(hs.len());
    for h in hs {
        let mut m = 1;
        while dup_degree(&rest) >= dup_degree(&h) {
            let (q, r) = dup_div(&rest, &h, k)?;
            if !r.is_empty() {
                break;
            }
            rest = q;
            m += 1;
        }
        result.push((h, m));
    }
    sort_dup_factors(&mut result);
    Ok((cont, result))
}

// -- Wang's algorithm ---------------------------------------------------------------------

/// `dmp_zz_wang_non_divisors(E, cs, ct, K)`.
pub fn dmp_zz_wang_non_divisors(es: &[BigInt], cs: &BigInt, ct: &BigInt) -> Option<Vec<BigInt>> {
    let mut result = vec![cs * ct];
    for q in es {
        let mut q = q.abs();
        for r in result.clone().iter().rev() {
            let mut r = r.clone();
            while !r.is_one() {
                r = crate::intgcd::gcd(&r, &q);
                q = q.div_floor(&r);
            }
            if q.is_one() {
                return None;
            }
        }
        result.push(q);
    }
    Some(result.split_off(1))
}

fn eval_tail_dup(f: &Dmp, a: &[Coef], u: usize) -> Dup {
    dmp_eval_tail(f, a, u, &ZZ).into_leaf()
}

/// `dmp_zz_wang_test_points(f, T, ct, A, u, K)`.
pub fn dmp_zz_wang_test_points(
    f: &Dmp,
    t: &Factors<Dmp>,
    ct: &BigInt,
    a: &[Coef],
    u: usize,
) -> PResult<(BigInt, Dup, Vec<BigInt>)> {
    let k = &ZZ;
    if dmp_eval_tail_ground(&dmp_lc(f, u), a, u - 1, k).is_zero() {
        return Err(PolyError::EvaluationFailed);
    }
    let g = eval_tail_dup(f, a, u);
    if !crate::sqfreetools::dup_sqf_p(&g, k)? {
        return Err(PolyError::EvaluationFailed);
    }
    let (mut c, mut h) = dup_primitive(&g, k)?;
    if k.is_negative(&dup_lc(&h, k)) {
        c = k.neg(&c);
        h = dup_neg(&h, k);
    }
    let v = u - 1;
    let es: Vec<BigInt> = t
        .iter()
        .map(|(tt, _)| z(&dmp_eval_tail_ground(tt, a, v, k)).clone())
        .collect();
    match dmp_zz_wang_non_divisors(&es, z(&c), ct) {
        Some(_) => Ok((z(&c).clone(), h, es)),
        None => Err(PolyError::EvaluationFailed),
    }
}

/// `dmp_zz_wang_lead_coeffs(f, T, cs, E, H, A, u, K)`: the true leading
/// coefficients of the multivariate factors.
#[allow(clippy::too_many_arguments)]
pub fn dmp_zz_wang_lead_coeffs(
    f: &Dmp,
    t: &Factors<Dmp>,
    cs: &BigInt,
    es: &[BigInt],
    hs: &[Dup],
    a: &[Coef],
    u: usize,
) -> PResult<(Dmp, Vec<Dup>, Vec<Dmp>)> {
    let k = &ZZ;
    let v = u - 1;
    let (mut cl, mut jj) = (vec![], vec![false; es.len()]);
    for h in hs {
        let mut c = dmp_one(v, k);
        let mut d = z(&dup_lc(h, k)) * cs;
        for i in (0..es.len()).rev() {
            let (e, (tt, _)) = (&es[i], &t[i]);
            let mut m = 0;
            while d.mod_floor(e).is_zero() {
                d = d.div_floor(e);
                m += 1;
            }
            if m != 0 {
                c = dmp_mul(&c, &dmp_pow(tt, m, v, k), v, k);
                jj[i] = true;
            }
        }
        cl.push(c);
    }
    if !jj.iter().all(|&j| j) {
        return Err(PolyError::ExtraneousFactors);
    }
    let mut cs = cs.clone();
    let (mut ccl, mut hhl) = (vec![], vec![]);
    for (c, h) in cl.iter().zip(hs) {
        let mut d = z(&dmp_eval_tail_ground(c, a, v, k)).clone();
        let lc = z(&dup_lc(h, k)).clone();
        let mut h = h.clone();
        let cc = if cs.is_one() {
            lc.div_floor(&d)
        } else {
            let g = crate::intgcd::gcd(&lc, &d);
            d = d.div_floor(&g);
            let cc = lc.div_floor(&g);
            h = dup_mul_ground(&h, &cz(d.clone()), k);
            cs = cs.div_floor(&d);
            cc
        };
        ccl.push(dmp_mul_ground(c, &cz(cc), v, k));
        hhl.push(h);
    }
    if cs.is_one() {
        return Ok((f.clone(), hhl, ccl));
    }
    let csc = cz(cs.clone());
    let ccc = ccl.iter().map(|c| dmp_mul_ground(c, &csc, v, k)).collect();
    let hhh = hhl.iter().map(|h| dup_mul_ground(h, &csc, k)).collect();
    let f = dmp_mul_ground(f, &cz(cs.pow(hs.len() as u32 - 1)), u, k);
    Ok((f, hhh, ccc))
}

/// `dup_zz_diophantine(F, m, p, K)`: the `s_i` with
/// `sum(s_i * prod(F_j, j != i)) = x**m (mod p)`.
pub fn dup_zz_diophantine(fs: &[Dup], m: usize, p: &BigInt) -> PResult<Vec<Dup>> {
    let k = &ZZ;
    if fs.len() == 2 {
        let f = gfz::from_int(&fs[0], p);
        let g = gfz::from_int(&fs[1], p);
        let (s, t, _) = gfz::gcdex(&g, &f, p)?;
        let s = gfz::lshift(&s, m);
        let t = gfz::lshift(&t, m);
        let (q, s) = gfz::div(&s, &f, p)?;
        let t = gfz::add_mul(&t, &q, &g, p);
        return Ok(vec![gfz::to_int(&s, p), gfz::to_int(&t, p)]);
    }
    let mut gl = vec![fs[fs.len() - 1].clone()];
    for f in fs[1..fs.len() - 1].iter().rev() {
        let next = dup_mul(f, &gl[0], k);
        gl.insert(0, next);
    }
    let (mut sl, mut tl) = (vec![], vec![vec![k.one()]]);
    for (f, g) in fs.iter().zip(&gl) {
        let r = dmp_zz_diophantine(
            &[Dmp::L(g.clone()), Dmp::L(f.clone())],
            &Dmp::L(tl.last().unwrap().clone()),
            &[],
            0,
            p,
            1,
        )?;
        let mut r = r.into_iter();
        let (t, s) = (r.next().unwrap().into_leaf(), r.next().unwrap().into_leaf());
        tl.push(t);
        sl.push(s);
    }
    sl.push(tl.pop().unwrap());
    let mut result = vec![];
    for (s, f) in sl.iter().zip(fs) {
        let s = gfz::from_int(s, p);
        let f = gfz::from_int(f, p);
        let r = gfz::rem(&gfz::lshift(&s, m), &f, p)?;
        result.push(gfz::to_int(&r, p));
    }
    Ok(result)
}

fn factorial(n: usize) -> BigInt {
    (1..=n).fold(BigInt::one(), |a, i| a * i)
}

/// `dmp_zz_diophantine(F, c, A, d, p, u, K)`: the multivariate
/// diophantine equations of Wang's algorithm.
pub fn dmp_zz_diophantine(
    fs: &[Dmp],
    c: &Dmp,
    a: &[Coef],
    d: usize,
    p: &BigInt,
    u: usize,
) -> PResult<Vec<Dmp>> {
    let k = &ZZ;
    let pc = cz(p.clone());
    if a.is_empty() {
        let fl: Vec<Dup> = fs.iter().map(|f| f.leaf().clone()).collect();
        let mut sl: Vec<Dup> = vec![vec![]; fs.len()];
        let c = c.leaf();
        let n = dup_degree(c);
        for (i, coeff) in c.iter().enumerate() {
            if coeff.is_zero() {
                continue;
            }
            let tl = dup_zz_diophantine(&fl, (n - i as i64) as usize, p)?;
            for (s, t) in sl.iter_mut().zip(tl) {
                let t = dup_mul_ground(&t, coeff, k);
                *s = dup_trunc(&dup_add(s, &t, k), &pc, k)?;
            }
        }
        return Ok(sl.into_iter().map(Dmp::L).collect());
    }
    let n = a.len();
    let e = dmp_expand(fs, u, k);
    let (aa, a) = (&a[n - 1], &a[..n - 1]);
    let (mut bl, mut gl) = (vec![], vec![]);
    for f in fs {
        bl.push(dmp_quo(&e, f, u, k)?);
        gl.push(dmp_eval_in(f, aa, n, u, k)?);
    }
    let cc = dmp_eval_in(c, aa, n, u, k)?;
    let v = u - 1;
    let sl = dmp_zz_diophantine(&gl, &cc, a, d, p, v)?;
    let mut sl: Vec<Dmp> = sl.iter().map(|s| dmp_raise(s, 1, v)).collect();
    let mut c = c.clone();
    for (s, b) in sl.iter().zip(&bl) {
        c = dmp_sub_mul(&c, s, b, u, k);
    }
    c = dmp_ground_trunc(&c, &pc, u, k)?;
    let m = dmp_nest(&[k.one(), k.neg(aa)], n);
    let mut mm = dmp_one(n, k);
    for kk in 0..d {
        if dmp_zero_p(&c, u) {
            break;
        }
        mm = dmp_mul(&mm, &m, u, k);
        let cc = dmp_diff_eval_in(&c, kk + 1, aa, n, u, k)?;
        if !dmp_zero_p(&cc, v) {
            let cc = dmp_quo_ground(&cc, &cz(factorial(kk + 1)), v, k)?;
            let tl = dmp_zz_diophantine(&gl, &cc, a, d, p, v)?;
            let tl: Vec<Dmp> = tl
                .iter()
                .map(|t| dmp_mul(&dmp_raise(t, 1, v), &mm, u, k))
                .collect();
            for (s, t) in sl.iter_mut().zip(&tl) {
                *s = dmp_add(s, t, u, k);
            }
            for (t, b) in tl.iter().zip(&bl) {
                c = dmp_sub_mul(&c, t, b, u, k);
            }
            c = dmp_ground_trunc(&c, &pc, u, k)?;
        }
    }
    sl.iter().map(|s| dmp_ground_trunc(s, &pc, u, k)).collect()
}

/// `dmp_zz_wang_hensel_lifting(f, H, LC, A, p, u, K)`: lift the univariate
/// factors to the multivariate ones.
pub fn dmp_zz_wang_hensel_lifting(
    f: &Dmp,
    hs: &[Dup],
    lcs: &[Dmp],
    a: &[Coef],
    p: &BigInt,
    u: usize,
) -> PResult<Vec<Dmp>> {
    let k = &ZZ;
    let pc = cz(p.clone());
    let (n, v) = (a.len(), u - 1);
    let mut sl = vec![f.clone()];
    for (i, aa) in a[1..].iter().rev().enumerate() {
        let s = dmp_eval_in(&sl[0], aa, n - i, u - i, k)?;
        sl.insert(0, dmp_ground_trunc(&s, &pc, v - i, k)?);
    }
    let d = dmp_degree_list(f, u)[1..]
        .iter()
        .copied()
        .max()
        .unwrap_or(0)
        .max(0) as usize;
    let mut hl: Vec<Dmp> = hs.iter().map(|h| Dmp::L(h.clone())).collect();
    for ((j, s), aa) in (2..n + 2).zip(&sl).zip(a) {
        let (gl, w) = (hl.clone(), j - 1);
        let (ia, ja) = (&a[..j - 2], &a[j - 1..]);
        for (h, lc) in hl.iter_mut().zip(lcs) {
            let lc = dmp_ground_trunc(&dmp_eval_tail(lc, ja, v, k), &pc, w - 1, k)?;
            let tail = match &*h {
                Dmp::L(cs) => Dmp::L(cs[1..].to_vec()),
                Dmp::N(cs) => Dmp::N(cs[1..].to_vec()),
            };
            let mut new = vec![lc];
            new.extend(dmp_raise(&tail, 1, w - 1).into_node());
            *h = Dmp::N(new);
        }
        let m = dmp_nest(&[k.one(), k.neg(aa)], w);
        let mut mm = dmp_one(w, k);
        let mut c = dmp_sub(s, &dmp_expand(&hl, w, k), w, k);
        let dj = dmp_degree_in(s, w, w).max(0) as usize;
        for kk in 0..dj {
            if dmp_zero_p(&c, w) {
                break;
            }
            mm = dmp_mul(&mm, &m, w, k);
            let cc = dmp_diff_eval_in(&c, kk + 1, aa, w, w, k)?;
            if !dmp_zero_p(&cc, w - 1) {
                let cc = dmp_quo_ground(&cc, &cz(factorial(kk + 1)), w - 1, k)?;
                let tl = dmp_zz_diophantine(&gl, &cc, ia, d, p, w - 1)?;
                for (h, t) in hl.iter_mut().zip(&tl) {
                    let nh = dmp_add_mul(h, &dmp_raise(t, 1, w - 1), &mm, w, k);
                    *h = dmp_ground_trunc(&nh, &pc, w, k)?;
                }
                let h = dmp_sub(s, &dmp_expand(&hl, w, k), w, k);
                c = dmp_ground_trunc(&h, &pc, w, k)?;
            }
        }
    }
    if dmp_expand(&hl, u, k) != *f {
        return Err(PolyError::ExtraneousFactors);
    }
    Ok(hl)
}

const WANG_SEED: u64 = 0x2545_f491_4f6c_dd1d;

thread_local! {
    /// Reset by every `dmp_zz_wang` call, so the points it tries depend
    /// only on its input, never on earlier factorizations.
    static WANG_RNG: Cell<u64> = const { Cell::new(WANG_SEED) };
}

/// A uniform integer in `[-m, m]`.
fn randint(m: i64) -> i64 {
    WANG_RNG.with(|s| {
        let mut x = s.get();
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        s.set(x);
        let span = (2 * m + 1) as u64;
        ((x as u128 * span as u128) >> 64) as i64 - m
    })
}

type Config = (Dup, BigInt, Vec<BigInt>, Vec<Dup>, Vec<Coef>);

/// `dmp_zz_wang(f, u, K, mod)`: factor a square-free, primitive `f` in
/// `ZZ[X]`.
pub fn dmp_zz_wang(f: &Dmp, u: usize, modulus: Option<i64>) -> PResult<Vec<Dmp>> {
    let k = &ZZ;
    let (ct, t) = dmp_zz_factor(&dmp_lc(f, u), u - 1)?;
    let ct = z(&ct).clone();
    let mut modulus = modulus.unwrap_or(if u == 1 { 2 } else { 1 });
    let mut history = std::collections::HashSet::new();
    let mut configs: Vec<Config> = vec![];
    let mut r: Option<usize> = None;
    let zeros = vec![k.zero(); u];
    match dmp_zz_wang_test_points(f, &t, &ct, &zeros, u) {
        Ok((cs, s, es)) => {
            let (_, hs) = dup_zz_factor_sqf(&s)?;
            r = Some(hs.len());
            if hs.len() == 1 {
                return Ok(vec![f.clone()]);
            }
            configs.push((s, cs, es, hs, zeros));
        }
        Err(PolyError::EvaluationFailed) => {}
        Err(e) => return Err(e),
    }
    let num_configs = cfg::int("EEZ_NUMBER_OF_CONFIGS").max(1) as usize;
    let num_tries = cfg::int("EEZ_NUMBER_OF_TRIES").max(1) as usize;
    let mod_step = cfg::int("EEZ_MODULUS_STEP");
    // Beyond SymPy's configurations, specialize at a few more points before
    // lifting: each costs one evaluation and one univariate factorization,
    // while lifting a specialization with too many factors costs a dense
    // multivariate Hensel lift (hours for an irreducible polynomial in a
    // dozen variables whose first few specializations happen to split).
    // The factors are canonical, so the points never change the result.
    let min_probes = (num_configs + u).min(32);
    let mut probes = usize::from(r.is_some());
    WANG_RNG.with(|s| s.set(WANG_SEED));
    while configs.len() < num_configs || probes < min_probes {
        let mut filled = false;
        for _ in 0..num_tries {
            let a: Vec<i64> = (0..u).map(|_| randint(modulus)).collect();
            if !history.insert(a.clone()) {
                continue;
            }
            let a: Vec<Coef> = a.into_iter().map(cz).collect();
            let (cs, s, es) = match dmp_zz_wang_test_points(f, &t, &ct, &a, u) {
                Ok(x) => x,
                Err(PolyError::EvaluationFailed) => continue,
                Err(e) => return Err(e),
            };
            probes += 1;
            let (_, hs) = dup_zz_factor_sqf(&s)?;
            let rr = hs.len();
            match r {
                Some(r0) if rr != r0 => {
                    if rr < r0 {
                        configs.clear();
                        r = Some(rr);
                    } else {
                        continue;
                    }
                }
                Some(_) => {}
                None => r = Some(rr),
            }
            if r == Some(1) {
                return Ok(vec![f.clone()]);
            }
            if configs.len() < num_configs {
                configs.push((s, cs, es, hs, a));
            }
            if configs.len() == num_configs && probes >= min_probes {
                filled = true;
                break;
            }
        }
        if !filled {
            modulus += mod_step;
        }
    }
    let mut s_norm: Option<BigInt> = None;
    let mut s_arg = 0;
    for (i, (s, ..)) in configs.iter().enumerate() {
        let n = z(&dup_max_norm(s, k)).clone();
        match &s_norm {
            Some(m) if n < *m => {
                s_norm = Some(n);
                s_arg = i;
            }
            Some(_) => {}
            None => s_norm = Some(n),
        }
    }
    let (_, cs, es, hs, a) = configs.swap_remove(s_arg);
    // Irreducible specializations above need no lifting modulus at all.
    let p = nextprime(&dmp_zz_mignotte_bound(f, u));
    let attempt = dmp_zz_wang_lead_coeffs(f, &t, &cs, &es, &hs, &a, u).and_then(|(ff, hh, lcs)| {
        // With two variables Wang's lifting solves only univariate
        // diophantine equations, so sparse lifting has nothing to gain.
        if u > 1 && hensel_lifting() == HenselLifting::Sparse {
            dmp_zz_sparse_hensel_lifting(&ff, &hh, &lcs, &a, &p, u)
        } else {
            dmp_zz_wang_hensel_lifting(&ff, &hh, &lcs, &a, &p, u)
        }
    });
    let factors = match attempt {
        Ok(fs) => fs,
        Err(PolyError::ExtraneousFactors) => return dmp_zz_wang(f, u, Some(modulus + 1)),
        Err(e) => return Err(e),
    };
    let mut result = vec![];
    for f in factors {
        let (_, mut f) = dmp_ground_primitive(&f, u, k)?;
        if k.is_negative(&dmp_ground_lc(&f, u, k)) {
            f = dmp_neg(&f, u, k);
        }
        result.push(f);
    }
    Ok(result)
}

/// `dmp_zz_factor(f, u, K)`: the content and irreducible factors over
/// `ZZ[X]`.
pub fn dmp_zz_factor(f: &Dmp, u: usize) -> PResult<(Coef, Factors<Dmp>)> {
    use crate::integer_backend::{self, IntegerPoly};
    let input = if u == 0 {
        IntegerPoly::Uni(f.leaf())
    } else {
        IntegerPoly::Multi(f, u)
    };
    integer_backend::factor(input, false)
}

pub(crate) fn dmp_zz_factor_rust(f: &Dmp, u: usize) -> PResult<(Coef, Factors<Dmp>)> {
    #[cfg(test)]
    let _stage = stage_profile::span("multivariate.factor");
    let k = &ZZ;
    if u == 0 {
        let (c, fs) = dup_zz_factor_rust(f.leaf(), false)?;
        return Ok((c, fs.into_iter().map(|(g, m)| (Dmp::L(g), m)).collect()));
    }
    if dmp_zero_p(f, u) {
        return Ok((k.zero(), vec![]));
    }
    let (mut cont, mut g) = dmp_ground_primitive(f, u, k)?;
    if k.is_negative(&dmp_ground_lc(&g, u, k)) {
        cont = k.neg(&cont);
        g = dmp_neg(&g, u, k);
    }
    if dmp_degree_list(&g, u).iter().all(|&d| d <= 0) {
        return Ok((cont, vec![]));
    }
    if u >= 2
        && let Some((c, factors)) = sparse::linear_content(&g, u)?
    {
        return Ok((k.mul(&cont, &c), factors));
    }
    let (gg, g) = dmp_primitive(&g, u, k)?;
    let mut factors = vec![];
    if dmp_degree(&g, u) == 1 {
        // Primitive linear polynomials are irreducible over the fraction
        // field of the remaining variables (Gauss's lemma). No square-free
        // decomposition, specialization or Hensel lifting is needed.
        factors.push((g, 1));
    } else if dmp_degree(&g, u) > 0 {
        let g = dmp_sqf_part(&g, u, k)?;
        let hs = dmp_zz_wang(&g, u, None)?;
        factors = dmp_trial_division(f, &hs, u, k)?;
    }
    for (g, m) in dmp_zz_factor_rust(&gg, u - 1)?.1 {
        factors.insert(0, (Dmp::N(vec![g]), m));
    }
    sort_dmp_factors(&mut factors);
    Ok((cont, factors))
}

// -- factor lists over ZZ and QQ ------------------------------------------------------------

/// The ring part of `dmp_factor_list`: factor over `ZZ`, or inject a
/// polynomial ring's generators and factor over its ground domain.
fn factor_over_ring(f: &Dmp, u: usize, k: &Dom) -> PResult<(Coef, Factors<Dmp>)> {
    match k {
        Dom::ZZ => {
            if u == 0 {
                // `dmp_factor_list` sorts the factors.
                let (c, fs) = dup_zz_factor_unordered(f.leaf())?;
                return Ok((c, fs.into_iter().map(|(g, m)| (Dmp::L(g), m)).collect()));
            }
            let (levels, f, v) = dmp_exclude(f, u, k);
            let (coeff, fs) = dmp_zz_factor(&f, v)?;
            Ok((
                coeff,
                fs.into_iter()
                    .map(|(g, m)| (dmp_include(&g, &levels, v, k), m))
                    .collect(),
            ))
        }
        Dom::Poly(r) => {
            if !crate::densebasic::dmp_inject_fits(f, u, k) {
                return Err(PolyError::Memory);
            }
            let (g, v) = crate::densebasic::dmp_inject(f, u, k, false);
            let (coeff, fs) = dmp_factor_list(&g, v, &r.dom)?;
            let fs = fs
                .into_iter()
                .map(|(g, m)| (crate::densebasic::dmp_eject(&g, v, k, false), m))
                .collect();
            Ok((k.convert_from(&coeff, &r.dom)?, fs))
        }
        _ => Err(PolyError::Domain(format!(
            "factorization not supported over {}",
            k.name()
        ))),
    }
}

/// Whether making an inexact composite domain exact uses rational real
/// arithmetic. Gaussian composite factorization has a different algorithm;
/// extending it is not part of real coefficient-ring interoperability.
fn real_inexact_ground(k: &Dom) -> bool {
    match k {
        Dom::RR(_) => true,
        Dom::Poly(r) | Dom::Frac(r) => real_inexact_ground(&r.dom),
        _ => false,
    }
}

/// `dmp_factor_list`'s middle: over a field, clear denominators and factor
/// over its ring.
fn factor_over_domain(f: &Dmp, u: usize, k0: &Dom) -> PResult<(Coef, Factors<Dmp>)> {
    if k0.is_ff() {
        if u > 0 {
            return Err(crate::gfdomain::multivariate());
        }
        let (c, fs) = crate::gfdomain::dup_gf_factor(f.leaf(), k0)?;
        return Ok((c, fs.into_iter().map(|(g, m)| (Dmp::L(g), m)).collect()));
    }
    if !k0.is_exact() && !k0.is_field() && !real_inexact_ground(k0) {
        // Preserve the unsupported non-real composite-ring boundary rather
        // than sending it into unbounded Gaussian multivariate lifting.
        return Err(PolyError::Type(
            "unsupported operand type(s) for *: 'PolyElement' and 'PolyElement'".into(),
        ));
    }
    if !k0.is_exact() && (k0.is_float() || real_inexact_ground(k0)) {
        // Factor over the associated exact domain, including real composite
        // coefficient rings and fields such as RR[y] and RR(y). Restore
        // every coefficient before returning to arithmetic in k0.
        let exact = k0.get_exact();
        let g = crate::densebasic::dmp_try_convert(f, u, k0, &exact)?;
        // This dispatch factors through the associated ring, not the
        // separate Gaussian-domain branch. SymPy rejects QQ_I here, but
        // only after converting the coefficients (which can itself fail).
        if exact.is_gaussian() {
            return Err(PolyError::Domain(format!(
                "factorization not supported over {}",
                exact.name()
            )));
        }
        let (mut coeff, fs) = factor_over_domain(&g, u, &exact)?;
        let mut out = Vec::with_capacity(fs.len());
        for (g, m) in fs {
            let g = if exact.is_field() {
                let norm = crate::densearith::dmp_max_norm(&g, u, &exact);
                coeff = exact.mul(&coeff, &exact.pow(&norm, m));
                crate::densearith::dmp_exquo_ground(&g, &norm, u, &exact)?
            } else {
                g
            };
            out.push((dmp_convert(&g, u, &exact, k0), m));
        }
        return Ok((k0.convert_from(&coeff, &exact)?, out));
    }
    if k0.is_gaussian() {
        return gaussian_factor(f, u, k0);
    }
    if let Dom::FF(ff) = k0 {
        if u > 0 {
            return Err(PolyError::Other(
                "multivariate polynomials over finite fields".into(),
            ));
        }
        return dup_gf_factor(f.leaf(), ff);
    }
    if let Dom::Alg(a) = k0 {
        return crate::algfactor::dmp_ext_factor(f, u, a);
    }
    if !k0.is_field() {
        return factor_over_ring(f, u, k0);
    }
    let k = &k0.get_ring();
    let (denom, f) = dmp_clear_denoms(f, u, k0, Some(k), true);
    let (coeff, fs) = factor_over_ring(&f, u, k)?;
    let fs = fs
        .into_iter()
        .map(|(g, m)| (dmp_convert(&g, u, k, k0), m))
        .collect();
    let coeff = k0.convert_from(&coeff, k)?;
    let coeff = k0.quo(&coeff, &k0.convert_from(&denom, k)?)?;
    Ok((coeff, fs))
}

/// `dup_gf_factor(f, GF(p))`: factor the integers' residues with
/// `gf_factor`, the factors back in the field.
fn dup_gf_factor(f: &[Coef], ff: &crate::ff::FFDom) -> PResult<(Coef, Factors<Dmp>)> {
    use num_traits::ToPrimitive as _;
    let p =
        ff.p.to_u64()
            .ok_or_else(|| PolyError::Other("a modulus too large for gf_factor".into()))?;
    let ints: Vec<Coef> = f
        .iter()
        .map(|c| match c {
            Coef::Mod(n) => Coef::Int(ff.to_int(n)),
            c => c.clone(),
        })
        .collect();
    let g = crate::galoistools::gf_from_int_poly(&ints, p);
    let (lc, factors) = crate::galoistools::gf_factor(&g, p)?;
    let to_ff = |x: u64| Coef::Mod(ff.reduce(&BigInt::from(x)));
    let fs = factors
        .into_iter()
        .map(|(h, m)| (Dmp::L(h.into_iter().map(to_ff).collect()), m))
        .collect();
    Ok((to_ff(lc), fs))
}

// -- factoring over the Gaussian domains -------------------------------------------------
//
// SymPy factors over `ZZ_I` and `QQ_I` through the algebraic field `QQ<I>`
// (`dmp_zz_i_factor`, `dmp_qq_i_factor`, `dmp_ext_factor`, `dmp_sqf_norm`).
// `QQ<I>` and `QQ_I` have the same arithmetic, and every intermediate
// result is canonical (monic gcds and square-free parts, exact quotients)
// or re-sorted at the end, so the work is done in `QQ_I`.

/// `dmp_zz_i_factor` and `dmp_qq_i_factor`.
fn gaussian_factor(f: &Dmp, u: usize, k0: &Dom) -> PResult<(Coef, Factors<Dmp>)> {
    gaussian_factor_polling(f, u, k0, &mut || Ok(()))
}

fn gaussian_factor_polling(
    f: &Dmp,
    u: usize,
    k0: &Dom,
    poll: &mut dyn FnMut() -> PResult<()>,
) -> PResult<(Coef, Factors<Dmp>)> {
    if *k0 == Dom::QQ_I {
        return qq_i_factor_polling(f, u, poll);
    }
    let k1 = Dom::QQ_I;
    let f = dmp_convert(f, u, k0, &k1);
    let (mut coeff, factors) = qq_i_factor_polling(&f, u, poll)?;
    let mut out = Vec::with_capacity(factors.len());
    for (fac, i) in factors {
        let (fac_denom, fac_num) = dmp_clear_denoms(&fac, u, &k1, None, false);
        let fac_num = dmp_convert(&fac_num, u, &k1, k0);
        let (content, fac_prim) = dmp_ground_primitive(&fac_num, u, k0)?;
        let c = k1.convert_from(&k0.pow(&content, i), k0)?;
        let d = k1.convert_from(&k0.pow(&fac_denom, i), k0)?;
        coeff = k1.quo(&k1.mul(&coeff, &c), &d)?;
        out.push((fac_prim, i));
    }
    Ok((k0.convert_from(&coeff, &k1)?, out))
}

/// `dmp_zz_i_factor(f, u, ZZ_I)`.
pub fn dmp_zz_i_factor(f: &Dmp, u: usize) -> PResult<(Coef, Factors<Dmp>)> {
    gaussian_factor(f, u, &Dom::ZZ_I)
}

/// `dmp_qq_i_factor(f, u, QQ_I)`.
pub fn dmp_qq_i_factor(f: &Dmp, u: usize) -> PResult<(Coef, Factors<Dmp>)> {
    qq_i_factor(f, u)
}

/// `dmp_factor_list(f, u, QQ<I>)`, in `QQ_I`.
fn qq_i_factor(f: &Dmp, u: usize) -> PResult<(Coef, Factors<Dmp>)> {
    qq_i_factor_polling(f, u, &mut || Ok(()))
}

fn qq_i_factor_polling(
    f: &Dmp,
    u: usize,
    poll: &mut dyn FnMut() -> PResult<()>,
) -> PResult<(Coef, Factors<Dmp>)> {
    let k = Dom::QQ_I;
    let (jm, f) = dmp_terms_gcd(f, u, &k);
    // `AlgebraicField.gcd` is one, so the content is one.
    let (coeff, factors) = gaussian_ext_factor(&f, u, poll)?;
    Ok(finish_factor_list(jm, u, &k, coeff, k.one(), factors))
}

/// The real and imaginary parts of a polynomial over `QQ_I`, over `QQ`.
fn gaussian_parts(f: &Dmp, u: usize) -> (Dmp, Dmp) {
    match f {
        Dmp::L(v) => {
            let (mut a, mut b) = (Vec::with_capacity(v.len()), Vec::with_capacity(v.len()));
            for c in v {
                match c {
                    Coef::GRat(g) => {
                        a.push(Coef::Rat(g.0.clone()));
                        b.push(Coef::Rat(g.1.clone()));
                    }
                    _ => panic!("expected a Gaussian rational"),
                }
            }
            (Dmp::L(dup_strip(a)), Dmp::L(dup_strip(b)))
        }
        Dmp::N(v) => {
            let (a, b): (Vec<Dmp>, Vec<Dmp>) = v.iter().map(|c| gaussian_parts(c, u - 1)).unzip();
            (
                crate::densebasic::dmp_strip(Dmp::N(a), u),
                crate::densebasic::dmp_strip(Dmp::N(b), u),
            )
        }
    }
}

/// `dmp_norm(f, u, QQ<I>)`: `res(y**2 + 1, f(y))`, which is
/// `re(f)**2 + im(f)**2`.
fn gaussian_norm(f: &Dmp, u: usize) -> Dmp {
    let (a, b) = gaussian_parts(f, u);
    let q = Dom::QQ;
    dmp_add(
        &crate::densearith::dmp_sqr(&a, u, &q),
        &crate::densearith::dmp_sqr(&b, u, &q),
        u,
        &q,
    )
}

/// How many coefficients aren't zero.
fn nonzero(f: &Dmp) -> usize {
    match f {
        Dmp::L(coefficients) => coefficients.iter().filter(|c| !c.is_zero()).count(),
        Dmp::N(parts) => parts.iter().map(nonzero).sum(),
    }
}

fn gaussian_unit_times(s: i64) -> Coef {
    use num_rational::BigRational;
    Coef::GRat(Box::new((
        BigRational::from_integer(BigInt::zero()),
        BigRational::from_integer(BigInt::from(s)),
    )))
}

/// `dmp_sqf_norm(f, u, QQ<I>)`: `(s, f shifted by -s*I, norm)`.
#[allow(clippy::type_complexity)]
fn gaussian_sqf_norm(
    f: &Dmp,
    u: usize,
    poll: &mut dyn FnMut() -> PResult<()>,
) -> PResult<(Vec<i64>, Dmp, Dmp)> {
    let k = Dom::QQ_I;
    let q = Dom::QQ;
    if u == 0 {
        let mut f = f.leaf().to_vec();
        let mut s = 0;
        loop {
            poll()?;
            let r = gaussian_norm(&Dmp::L(f.clone()), 0);
            if crate::sqfreetools::dup_sqf_p(r.leaf(), &q)? {
                return Ok((vec![s], Dmp::L(f), r));
            }
            f = crate::densetools::dup_shift(&f, &gaussian_unit_times(-1), &k);
            s += 1;
        }
    }
    let n = u + 1;
    let mut try_shift = |s: &[i64]| -> PResult<Option<(Vec<i64>, Dmp, Dmp)>> {
        poll()?;
        let a: Vec<Coef> = s.iter().map(|si| gaussian_unit_times(-si)).collect();
        let fs = crate::densetools::dmp_shift(f, &a, u, &k);
        // The squares in the norm take a time like that of so many steps.
        for _ in 0..nonzero(&fs).pow(2) / 256 {
            poll()?;
        }
        let r = gaussian_norm(&fs, u);
        if crate::sqfreetools::dmp_sqf_p(&r, u, &q)? {
            return Ok(Some((s.to_vec(), fs, r)));
        }
        Ok(None)
    };
    if let Some(r) = try_shift(&vec![0; n])? {
        return Ok(r);
    }
    let d = dmp_degree_list(f, u);
    let mut idx: Vec<(i64, usize)> = d.iter().copied().zip(0..n).collect();
    idx.sort();
    for (di, i) in idx {
        if di > 0 {
            let mut s1 = vec![0; n];
            s1[i] = 1;
            if let Some(r) = try_shift(&s1)? {
                return Ok(r);
            }
        }
    }
    let mut j = 0;
    loop {
        j += 1;
        if let Some(r) = try_shift(&vec![j; n])? {
            return Ok(r);
        }
    }
}

/// If a polynomial over the Gaussian rationals has rational coefficients,
/// split it over QQ before applying a norm. A norm of the whole product
/// needlessly doubles every degree and entangles the independent factors.
/// Distinct rational irreducibles cannot acquire a common factor over the
/// extension: their conjugate orbits would then coincide.
#[allow(clippy::type_complexity)]
pub(crate) fn split_rational_before_extension(
    f: &Dmp,
    u: usize,
    k: &Dom,
    mut factor_piece: impl FnMut(&Dmp) -> PResult<(Coef, Factors<Dmp>)>,
) -> PResult<Option<(Coef, Factors<Dmp>)>> {
    if u == 0 {
        return Ok(None);
    }
    let Ok(rational) = crate::densebasic::dmp_try_convert(f, u, k, &Dom::QQ) else {
        return Ok(None);
    };
    let (content, parts) = dmp_factor_list(&rational, u, &Dom::QQ)?;
    if parts.is_empty() || (parts.len() == 1 && parts[0].1 == 1) {
        return Ok(None);
    }
    let mut content = k.convert_from(&content, &Dom::QQ)?;
    let mut factors = Vec::new();
    for (p, multiplicity) in parts {
        let p = dmp_convert(&p, u, &Dom::QQ, k);
        let (scale, subparts) = factor_piece(&p)?;
        content = k.mul(&content, &k.pow(&scale, multiplicity));
        factors.extend(subparts.into_iter().map(|(p, m)| (p, m * multiplicity)));
    }
    sort_dmp_factors(&mut factors);
    Ok(Some((content, factors)))
}

/// `dup_ext_factor` and `dmp_ext_factor` over `QQ<I>`, in `QQ_I`.
fn gaussian_ext_factor(
    f: &Dmp,
    u: usize,
    poll: &mut dyn FnMut() -> PResult<()>,
) -> PResult<(Coef, Factors<Dmp>)> {
    if let Some(split) = split_rational_before_extension(f, u, &Dom::QQ_I, |p| {
        gaussian_ext_factor_unsplit(p, u, poll)
    })? {
        return Ok(split);
    }
    gaussian_ext_factor_unsplit(f, u, poll)
}

fn gaussian_ext_factor_unsplit(
    f: &Dmp,
    u: usize,
    poll: &mut dyn FnMut() -> PResult<()>,
) -> PResult<(Coef, Factors<Dmp>)> {
    poll()?;
    let k = Dom::QQ_I;
    let lc = dmp_ground_lc(f, u, &k);
    let f = crate::densetools::dmp_ground_monic(f, u, &k)?;
    if u == 0 {
        let n = dup_degree(f.leaf());
        if n <= 0 {
            return Ok((lc, vec![]));
        }
        if n == 1 {
            return Ok((lc, vec![(f, 1)]));
        }
    } else if dmp_degree_list(&f, u).iter().all(|d| *d <= 0) {
        return Ok((lc, vec![]));
    }
    let big_f = f.clone();
    let f = dmp_sqf_part(&f, u, &k)?;
    let (s, mut g, r) = gaussian_sqf_norm(&f, u, poll)?;
    poll()?;
    let factors = dmp_factor_list_include(&r, u, &Dom::QQ)?;
    let factors: Vec<Dmp> = if factors.len() == 1 {
        if u == 0 {
            let n = dup_degree(big_f.leaf()) / dup_degree(f.leaf());
            return Ok((lc, vec![(f, n as usize)]));
        }
        vec![f]
    } else {
        let a: Vec<Coef> = s.iter().map(|si| gaussian_unit_times(*si)).collect();
        let mut out = Vec::with_capacity(factors.len());
        for (factor, _) in factors {
            poll()?;
            let h = dmp_convert(&factor, u, &Dom::QQ, &k);
            let (h, _, cfg) = crate::euclidtools::dmp_inner_gcd(&h, &g, u, &k)?;
            g = cfg;
            out.push(crate::densetools::dmp_shift(&h, &a, u, &k));
        }
        out
    };
    let result = dmp_trial_division(&big_f, &factors, u, &k)?;
    Ok((lc, result))
}

/// `dup_factor_list(f, K)`: `(coeff, [(factor, multiplicity)])`.
pub fn dup_factor_list(f: &[Coef], k0: &Dom) -> PResult<(Coef, Factors<Dup>)> {
    let (j, f) = dup_terms_gcd(f, k0);
    let (cont, f) = dup_primitive(&f, k0)?;
    let (coeff, fs) = factor_over_domain(&Dmp::L(f), 0, k0)?;
    let mut factors: Factors<Dup> = fs.into_iter().map(|(g, m)| (g.into_leaf(), m)).collect();
    if j > 0 {
        factors.insert(0, (vec![k0.one(), k0.zero()], j));
    }
    sort_dup_factors(&mut factors);
    Ok((k0.mul(&coeff, &cont), factors))
}

/// `dup_factor_list_include(f, K)`.
pub fn dup_factor_list_include(f: &[Coef], k: &Dom) -> PResult<Factors<Dup>> {
    let (coeff, factors) = dup_factor_list(f, k)?;
    if factors.is_empty() {
        return Ok(vec![(dup_strip(vec![coeff]), 1)]);
    }
    let mut out = vec![(dup_mul_ground(&factors[0].0, &coeff, k), factors[0].1)];
    out.extend(factors.into_iter().skip(1));
    Ok(out)
}

/// `dmp_factor_list(f, u, K)`.
pub fn dmp_factor_list(f: &Dmp, u: usize, k0: &Dom) -> PResult<(Coef, Factors<Dmp>)> {
    dmp_factor_list_polling(f, u, k0, &mut || Ok(()))
}

/// Check for cancellation at the boundary and throughout multivariate
/// algebraic norm factorization. The callback belongs to the caller.
pub fn dmp_factor_list_polling(
    f: &Dmp,
    u: usize,
    k0: &Dom,
    poll: &mut dyn FnMut() -> PResult<()>,
) -> PResult<(Coef, Factors<Dmp>)> {
    poll()?;
    if u == 0 {
        let (c, fs) = dup_factor_list(f.leaf(), k0)?;
        poll()?;
        return Ok((c, fs.into_iter().map(|(g, m)| (Dmp::L(g), m)).collect()));
    }
    let (jm, f) = dmp_terms_gcd(f, u, k0);
    let (cont, f) = dmp_ground_primitive(&f, u, k0)?;
    let (coeff, factors) = match k0 {
        Dom::Alg(a) => crate::algfactor::dmp_ext_factor_polling(&f, u, a, poll),
        Dom::QQ_I | Dom::ZZ_I => gaussian_factor_polling(&f, u, k0, poll),
        _ => factor_over_domain(&f, u, k0),
    }?;
    poll()?;
    Ok(finish_factor_list(jm, u, k0, coeff, cont, factors))
}

/// The end of `dmp_factor_list`: the monomial factors from `terms_gcd`,
/// sorting, and the coefficient times the content.
fn finish_factor_list(
    jm: Vec<usize>,
    u: usize,
    k0: &Dom,
    coeff: Coef,
    cont: Coef,
    mut factors: Factors<Dmp>,
) -> (Coef, Factors<Dmp>) {
    for (i, &j) in jm.iter().rev().enumerate() {
        if j == 0 {
            continue;
        }
        let mut monom = vec![0; u + 1];
        monom[u - i] = 1;
        factors.insert(0, (dmp_from_dict(&[(monom, k0.one())], u, k0), j));
    }
    sort_dmp_factors(&mut factors);
    (k0.mul(&coeff, &cont), factors)
}

/// `dmp_factor_list_include(f, u, K)`.
pub fn dmp_factor_list_include(f: &Dmp, u: usize, k: &Dom) -> PResult<Factors<Dmp>> {
    if u == 0 {
        let fs = dup_factor_list_include(f.leaf(), k)?;
        return Ok(fs.into_iter().map(|(g, m)| (Dmp::L(g), m)).collect());
    }
    let (coeff, factors) = dmp_factor_list(f, u, k)?;
    if factors.is_empty() {
        return Ok(vec![(dmp_ground(&coeff, u), 1)]);
    }
    let mut out = vec![(dmp_mul_ground(&factors[0].0, &coeff, u, k), factors[0].1)];
    out.extend(factors.into_iter().skip(1));
    Ok(out)
}

/// `dmp_irreducible_p(f, u, K)`.
pub fn dmp_irreducible_p(f: &Dmp, u: usize, k: &Dom) -> PResult<bool> {
    let (_, factors) = dmp_factor_list(f, u, k)?;
    Ok(match factors.as_slice() {
        [] => true,
        [(_, m)] => *m == 1,
        _ => false,
    })
}

/// `dup_irreducible_p(f, K)`.
pub fn dup_irreducible_p(f: &[Coef], k: &Dom) -> PResult<bool> {
    dmp_irreducible_p(&Dmp::L(f.to_vec()), 0, k)
}

#[cfg(test)]
#[path = "factortools/limit_tests.rs"]
mod limit_tests;
#[cfg(test)]
#[path = "factortools/modular_monic_division_tests.rs"]
mod modular_monic_division_tests;
