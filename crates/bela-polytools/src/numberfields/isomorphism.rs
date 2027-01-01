//! Isomorphisms of number fields (`field_isomorphism`,
//! `is_isomorphism_possible` of `sympy/polys/numberfields/subfield.py`).
#[allow(unused_imports)]
use crate::prelude::*;

use bela_mp::mpf::Mpf;
use bela_polys::densearith::dup_rem;
use bela_polys::densebasic::dup_convert;
use bela_polys::densetools::dup_compose;
use bela_polys::domain::{Coef, Dom};
use bela_polys::euclidtools::dup_discriminant;
use bela_polys::factorization::dup_factor_list;
use num_bigint::BigInt;
use num_traits::{Signed as _, Zero as _};

use super::{AlgNum, Q, to_coefs};
use crate::Result;
use crate::expr::{Context, Expr};
use crate::poly::{coef_to_expr, poly_err};

fn discriminant(f: &[Q]) -> Result<Q> {
    match dup_discriminant(&to_coefs(f), &Dom::QQ).map_err(poly_err)? {
        Coef::Rat(q) => Ok(q),
        Coef::Int(n) => Ok(Q::from_integer(n)),
        _ => unreachable!("a rational"),
    }
}

/// Python's `a % b` and `a // b` for rationals.
fn qmod(a: &Q, b: &Q) -> Q {
    a - b * (a / b).floor()
}

pub(crate) fn is_isomorphism_possible(_c: &Context, a: &AlgNum, b: &AlgNum) -> Result<bool> {
    let n = a.degree();
    let m = b.degree();
    if m % n != 0 {
        return Ok(false);
    }
    if n == m {
        return Ok(true);
    }
    let da = discriminant(&a.minpoly)?;
    let db = discriminant(&b.minpoly)?;
    let k = (m / n) as u32;
    let half = (&db / Q::from_integer(2.into())).floor();
    let mut i = 1;
    loop {
        let p = bela_ntheory::prime(i).map_err(crate::error::Error::InvalidArgument)?;
        let pp = Q::from_integer(num_traits::pow(p.clone(), k as usize));
        if pp > half {
            break;
        }
        let pq = Q::from_integer(p);
        let r = qmod(&qmod(&da, &pq), &Q::from_integer(2.into()));
        if !r.is_zero() && qmod(&db, &pp).is_zero() {
            return Ok(false);
        }
        i += 1;
    }
    Ok(true)
}

/// `field_isomorphism_pslq(a, b)`.
pub(crate) fn isomorphism_pslq(c: &Context, a: &AlgNum, b: &AlgNum) -> Result<Option<Vec<Q>>> {
    use crate::assume::{Fact, ask};
    if ask(&a.root, Fact::Real) != Some(true) || ask(&b.root, Fact::Real) != Some(true) {
        return Err(crate::error::Error::NotImplemented(
            "PSLQ doesn't support complex coefficients".into(),
        ));
    }
    let f = &a.minpoly;
    let g = &b.minpoly;
    let m = b.degree();
    let mut n: i64 = 100;
    let mut prev: Option<Vec<BigInt>> = None;
    for _ in 1..5 {
        let av = c
            .evalf(&a.root, n, &crate::EvalfOptions::default())
            .map_err(|e| crate::error::Error::InvalidArgument(format!("{e:?}")))?;
        let bv = c
            .evalf(&b.root, n, &crate::EvalfOptions::default())
            .map_err(|e| crate::error::Error::InvalidArgument(format!("{e:?}")))?;
        let prec = bela_mp::mpf::dps_to_prec(n);
        // Only the powers below the degree are independent.
        let mut basis = vec![c.int(1)];
        for i in 1..m {
            basis.push(c.pow(&bv, &c.int(i as i64))?);
        }
        basis.push(c.neg_(&av));
        let xs: Option<Vec<Mpf>> = basis
            .iter()
            .map(|e| match e.as_number() {
                Some(crate::number::Number::Integer(i)) => Some(bela_mp::mpf::from_int(
                    i.to_big(),
                    prec,
                    bela_mp::Rnd::Nearest,
                )),
                _ => crate::poly::number_mpf(e, prec),
            })
            .collect();
        let Some(xs) = xs else { return Ok(None) };
        let coeffs =
            bela_mp::identification::pslq(&xs, prec, None, &BigInt::from(10u64.pow(10)), 1000)
                .map_err(|e| crate::error::Error::InvalidArgument(format!("{e:?}")))?;
        let Some(coeffs) = coeffs else { break };
        if prev.as_ref() != Some(&coeffs) {
            prev = Some(coeffs.clone());
        } else {
            break;
        }
        let last = Q::from_integer(coeffs[coeffs.len() - 1].clone());
        if last.is_zero() {
            // A relation by rounding error, without `a`.
            break;
        }
        let mut cs: Vec<Q> = coeffs[..coeffs.len() - 1]
            .iter()
            .map(|x| Q::from_integer(x.clone()) / &last)
            .collect();
        while cs.last().is_some_and(Q::is_zero) {
            cs.pop();
        }
        cs.reverse();
        let h: Vec<Q> = super::strip(cs.clone());
        let comp = dup_compose(&to_coefs(f), &to_coefs(&h), &Dom::QQ);
        let r = dup_rem(&comp, &to_coefs(g), &Dom::QQ).map_err(poly_err)?;
        if r.is_empty() {
            return Ok(Some(cs));
        }
        n *= 2;
    }
    Ok(None)
}

/// `Poly.same_root(f, a, b)` for a polynomial over `QQ`: whether `a` and
/// `b` are within a third of the root separation bound of each other.
pub(crate) fn same_root(c: &Context, f: &[Q], a: &Expr, b: &Expr) -> Result<bool> {
    let n = f.len() - 1;
    let d = discriminant(f)?;
    let l2: Q = f.iter().map(|x| x * x).sum();
    let nn = Q::from_integer(BigInt::from(n));
    let delta_sq = Q::from_integer(3.into()) * d.abs()
        / (num_traits::pow(nn, n + 1) * num_traits::pow(l2, n - 1));
    let eps_sq = delta_sq / Q::from_integer(9.into());
    // Enough digits to tell distances below sqrt(eps_sq).
    let bits = (eps_sq.denom().bits() as i64 - eps_sq.numer().bits() as i64).max(0);
    let dps = bits / 6 + 30;
    // Each value separately: the difference of equal roots would make
    // `evalf` chase a relative precision for zero.
    let prec = bela_mp::mpf::dps_to_prec(dps);
    let parts = |e: &Expr| -> Result<(Q, Q)> {
        // 2^-absolute_bits < sqrt(eps_sq). Unlike a fixed 30-digit
        // evaluation this only refines isolating intervals as far as the
        // root-separation bound requires. Account for large values and
        // cancellation using the evaluator's component accuracy estimates.
        let absolute_bits = (bits + 1) / 2 + 2;
        if let Some((re, im)) = c.evalf_complex_bounded(e, absolute_bits) {
            return Ok((mpf_rational(&re)?, mpf_rational(&im)?));
        }
        let v = c
            .evalf(e, dps, &crate::EvalfOptions::default())
            .map_err(|e| crate::error::Error::InvalidArgument(format!("{e:?}")))?;
        let (re, im) = match c.pure_complex(&v) {
            Some((x, y)) => (x.expr(c), y.expr(c)),
            None => (v.clone(), c.zero()),
        };
        let q = |e: &Expr| -> Result<Q> {
            crate::poly::number_mpf(e, prec)
                .map(|m| mpf_rational(&m))
                .unwrap_or_else(|| Ok(Q::default()))
        };
        Ok((q(&re)?, q(&im)?))
    };
    let ((ax, ay), (bx, by)) = (parts(a)?, parts(b)?);
    let (x, y) = (ax - bx, ay - by);
    Ok(&x * &x + &y * &y < eps_sq)
}

fn mpf_rational(m: &Mpf) -> Result<Q> {
    let (p, q) = bela_mp::mpf::to_rational(m).map_err(crate::Error::from)?;
    Ok(Q::new(p, q))
}

/// `field_isomorphism_factor(a, b)`.
pub(crate) fn isomorphism_factor(c: &Context, a: &AlgNum, b: &AlgNum) -> Result<Option<Vec<Q>>> {
    let k = c.algnum_field(b);
    let kd = Dom::Alg(k.clone());
    let fk = dup_convert(&to_coefs(&a.minpoly), &Dom::QQ, &kd);
    let (_, factors) = dup_factor_list(&fk, &kd).map_err(poly_err)?;
    let ae = c.algnum_as_expr(a, None);
    for (f, _) in factors {
        if f.len() != 2 {
            continue;
        }
        let Coef::Alg(tc) = kd.neg(&f[1]) else {
            continue;
        };
        let coeffs: Vec<Q> = tc.to_vec();
        let d = coeffs.len().saturating_sub(1);
        let terms = coeffs
            .iter()
            .enumerate()
            .map(|(i, q)| {
                c.mul_(vec![
                    coef_to_expr(c, &Coef::Rat(q.clone())),
                    c.pow_(&b.root, &c.int((d - i) as i64)),
                ])
            })
            .collect();
        let r = c.add_(terms);
        if same_root(c, &a.minpoly, &r, &ae)? {
            return Ok(Some(coeffs));
        }
    }
    Ok(None)
}

pub(crate) fn field_isomorphism(
    c: &Context,
    a: &AlgNum,
    b: &AlgNum,
    fast: bool,
) -> Result<Option<Vec<Q>>> {
    let a = c.algnum_to_primitive(a)?;
    let b = c.algnum_to_primitive(b)?;
    if a.args(c) == b.args(c) {
        return Ok(Some(a.rep.clone()));
    }
    let n = a.degree();
    let m = b.degree();
    if n == 1 {
        let r = match a.root.as_number() {
            Some(crate::number::Number::Integer(i)) => Q::from_integer(i.to_big()),
            Some(crate::number::Number::Rational(q)) => {
                Q::new(q.numer().to_big(), q.denom().to_big())
            }
            _ => {
                // The root of a linear minimal polynomial.
                -&a.minpoly[1] / &a.minpoly[0]
            }
        };
        return Ok(Some(vec![r]));
    }
    if m % n != 0 {
        return Ok(None);
    }
    if fast {
        match isomorphism_pslq(c, &a, &b) {
            Ok(Some(r)) => return Ok(Some(r)),
            Ok(None) | Err(crate::error::Error::NotImplemented(_)) => {}
            Err(e) => return Err(e),
        }
    }
    isomorphism_factor(c, &a, &b)
}
