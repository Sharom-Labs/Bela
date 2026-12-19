//! Root bounds and Sturm sequences: `dup_sturm`, the LMQ bounds on positive
//! roots, and the Cauchy and Mignotte bounds.

use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{One, Signed, ToPrimitive, Zero};

use super::zpoly::{self, ZPoly};
use bela_polys::densearith::{dup_l2_norm_squared, dup_neg, dup_rem};
use bela_polys::densebasic::{dup_convert, dup_degree};
use bela_polys::densetools::dup_diff;
use bela_polys::domain::{Coef, Dom, PResult, PolyError};
use bela_polys::euclidtools::dup_discriminant;
use bela_polys::sqfreetools::dup_sqf_part;

/// `dup_sturm(f, K)`: the Sturm sequence of the square-free part of `f`,
/// over a field.
pub fn dup_sturm(f: &[Coef], k: &Dom) -> PResult<Vec<Vec<Coef>>> {
    if !k.is_field() {
        return Err(PolyError::Domain(format!(
            "Cannot compute Sturm sequence over {k:?}"
        )));
    }
    let f = dup_sqf_part(f, k)?;
    let df = dup_diff(&f, 1, k);
    let mut sturm = vec![f, df];
    while !sturm.last().unwrap().is_empty() {
        let n = sturm.len();
        let s = dup_rem(&sturm[n - 2], &sturm[n - 1], k)?;
        sturm.push(dup_neg(&s, k));
    }
    sturm.pop();
    Ok(sturm)
}

/// Python's `math.log(a, 2)` for a positive int: `a` is rounded to a double
/// (or, past the double range, split into a rounded mantissa and exponent as
/// `_PyLong_Frexp` does) before taking the platform's `log`.
pub(crate) fn py_log2(a: &BigInt) -> f64 {
    let bits = a.bits();
    let (top, shift) = if bits <= 53 {
        (a.to_u64().expect("positive"), 0u64)
    } else {
        let shift = bits - 53;
        let mut top = (a >> shift).to_u64().expect("53 bits");
        let half = a.bit(shift - 1);
        let sticky = a.trailing_zeros().is_some_and(|z| z < shift - 1);
        if half && (sticky || top & 1 == 1) {
            top += 1;
        }
        if top == 1u64 << 53 {
            (top >> 1, shift + 1)
        } else {
            (top, shift)
        }
    };
    // value = top * 2**shift, top < 2**53.
    let e = (64 - top.leading_zeros()) as u64 + shift;
    let num = if e <= 1024 {
        let scale = f64::from_bits((1023 + shift) << 52);
        (top as f64 * scale).ln()
    } else {
        let m = top as f64 / f64::from_bits((1023 + (64 - top.leading_zeros()) as u64) << 52);
        // CPython's `func(x) + func(2.0) * e`. C compilers contract it to a
        // fused multiply-add where the target has one in its baseline
        // (aarch64), but not on x86-64.
        if cfg!(target_arch = "aarch64") {
            2f64.ln().mul_add(e as f64, m.ln())
        } else {
            m.ln() + 2f64.ln() * e as f64
        }
    };
    num / 2f64.ln()
}

/// `ZZ.log(a, 2)`: `int(math.log(int(a), 2))`.
fn zz_log2(a: &BigInt) -> i64 {
    py_log2(a) as i64
}

/// The exponent `e` of the LMQ upper bound `2**e` on the positive roots of
/// `f` (in `ZZ[x]`), or `None` when there's no bound (no sign changes).
pub(crate) fn upper_bound_exp(f: &[BigInt]) -> Option<i64> {
    let n = f.len();
    let mut t = vec![1i64; n];
    let neg = f.first().is_some_and(Signed::is_negative);
    let f: ZPoly = if neg {
        f.iter().rev().map(|c| -c).collect()
    } else {
        f.iter().rev().cloned().collect()
    };
    let mut p: Option<i64> = None;
    for i in 0..n {
        if !f[i].is_negative() {
            continue;
        }
        let a = zz_log2(&-&f[i]);
        let mut best: Option<(i64, usize)> = None;
        for j in i + 1..n {
            if !f[j].is_positive() {
                continue;
            }
            let q = t[j] + a - zz_log2(&f[j]);
            let cand = (q.div_euclid((j - i) as i64), j);
            if best.is_none_or(|b| cand < b) {
                best = Some(cand);
            }
        }
        let Some((q, j)) = best else { continue };
        t[j] += 1;
        p = Some(p.map_or(q, |m| m.max(q)));
    }
    p.map(|m| m + 1)
}

fn pow2(e: i64) -> BigRational {
    let m = BigInt::one() << e.unsigned_abs();
    if e >= 0 {
        BigRational::from_integer(m)
    } else {
        BigRational::new(BigInt::one(), m)
    }
}

/// `K(int(dup_root_lower_bound(f, K)))`, or zero without a bound.
pub(crate) fn lower_bound_int(f: &[BigInt]) -> BigInt {
    match upper_bound_exp(&zpoly::reverse(f)) {
        Some(e) if e <= 0 => BigInt::one() << e.unsigned_abs(),
        _ => BigInt::zero(),
    }
}

fn zz_poly(f: &[Coef], k: &Dom, what: &str) -> PResult<ZPoly> {
    match k {
        Dom::ZZ => Ok(zpoly::from_coefs(f)),
        _ => Err(PolyError::Domain(format!(
            "{what} not supported over {k:?}"
        ))),
    }
}

/// `dup_root_upper_bound(f, K)` over `ZZ`: the LMQ (Local Max Quadratic)
/// bound on the positive roots of `f`.
pub fn dup_root_upper_bound(f: &[Coef], k: &Dom) -> PResult<Option<BigRational>> {
    // The empty rational polynomial needs no coefficient conversion.
    if f.is_empty() && *k == Dom::QQ {
        return Ok(None);
    }
    let f = zz_poly(f, k, "LMQ bound")?;
    Ok(upper_bound_exp(&f).map(pow2))
}

/// `dup_root_lower_bound(f, K)` over `ZZ`.
pub fn dup_root_lower_bound(f: &[Coef], k: &Dom) -> PResult<Option<BigRational>> {
    if f.is_empty() && *k == Dom::QQ {
        return Ok(None);
    }
    let f = zz_poly(f, k, "LMQ bound")?;
    Ok(upper_bound_exp(&zpoly::reverse(&f)).map(|e| pow2(-e)))
}

fn rat_poly(f: &[Coef], k: &Dom, what: &str) -> PResult<Vec<BigRational>> {
    let f = match k {
        Dom::ZZ => dup_convert(f, k, &Dom::QQ),
        Dom::QQ => f.to_vec(),
        _ => {
            return Err(PolyError::Domain(format!(
                "{what} not supported over {k:?}"
            )));
        }
    };
    Ok(f.iter().map(|c| c.as_rat().clone()).collect())
}

/// `dup_cauchy_upper_bound(f, K)`: a bound on the absolute value of every
/// root of `f`, real or complex.
pub fn dup_cauchy_upper_bound(f: &[Coef], k: &Dom) -> PResult<BigRational> {
    if dup_degree(f) < 1 {
        return Err(PolyError::Other("Polynomial has no roots.".into()));
    }
    let mut f = rat_poly(f, k, "Cauchy bound")?;
    while f.last().is_some_and(Zero::is_zero) {
        f.pop();
    }
    if f.len() == 1 {
        return Ok(BigRational::zero());
    }
    let lc = f[0].clone();
    let m = f[1..].iter().map(|c| (c / &lc).abs()).max().unwrap();
    Ok(BigRational::one() + m)
}

/// `dup_cauchy_lower_bound(f, K)`: a lower bound on the absolute value of
/// every non-zero root.
///
/// Over `ZZ`, SymPy divides Python ints with `/` and fails adding the float
/// to a rational; that `TypeError` is reproduced.
pub fn dup_cauchy_lower_bound(f: &[Coef], k: &Dom) -> PResult<BigRational> {
    let g = bela_polys::densebasic::dup_reverse(f);
    if g.len() < 2 {
        return Err(PolyError::Other("Polynomial has no non-zero roots.".into()));
    }
    if *k == Dom::ZZ {
        // `dup_cauchy_upper_bound(g, QQ)` with `g` still holding ints.
        if dup_degree(&g) < 1 {
            return Err(PolyError::Other("Polynomial has no roots.".into()));
        }
        let mut g = g;
        while g.last().is_some_and(Coef::is_zero) {
            g.pop();
        }
        if g.len() == 1 {
            return Err(PolyError::ZeroDivision);
        }
        return Err(PolyError::Type(
            "unsupported operand type(s) for +: 'PythonMPQ' and 'float'".into(),
        ));
    }
    let b = dup_cauchy_upper_bound(&g, k)?;
    if b.is_zero() {
        return Err(PolyError::ZeroDivision);
    }
    Ok(b.recip())
}

/// `dup_mignotte_sep_bound_squared(f, K)`: the square of Mignotte's lower
/// bound on the distance between distinct roots of `f`.
pub fn dup_mignotte_sep_bound_squared(f: &[Coef], k: &Dom) -> PResult<BigRational> {
    let n = dup_degree(f);
    if n < 2 {
        return Err(PolyError::Other(
            "Polynomials of degree < 2 have no distinct roots.".into(),
        ));
    }
    let f: Vec<Coef> = rat_poly(f, k, "Mignotte bound")?
        .into_iter()
        .map(Coef::Rat)
        .collect();
    let q = Dom::QQ;
    let d = dup_discriminant(&f, &q)?.as_rat().abs();
    let l2sq = dup_l2_norm_squared(&f, &q).as_rat().clone();
    let n = n as i32;
    let nn = BigRational::from_integer(BigInt::from(n)).pow(n + 1);
    Ok(BigRational::from_integer(BigInt::from(3)) * d / (nn * l2sq.pow(n - 1)))
}
