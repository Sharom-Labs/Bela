//! Complex root counting and isolation by the Collins-Krandick algorithm.

use std::sync::Arc;

use num_rational::BigRational;
use num_traits::{Signed, Zero};

use super::bisect::{RealImag, Rect, isolate_side, reverse_intervals};
use super::interval::{ComplexInterval, RealInterval};
use super::quadrants::{Exclude, intervals_to_quadrants, traverse_quadrants, winding_number};
use super::real::{
    dup_count_real_roots, dup_isolate_real_roots_sqf, dup_isolate_real_roots_sqf_blackbox,
};
use super::{Interval, Point};
use bela_polys::densearith::dup_div;
use bela_polys::densebasic::{dup_convert, dup_degree};
use bela_polys::densetools::dup_real_imag;
use bela_polys::domain::{Coef, Dom, PResult, PolyError};
use bela_polys::euclidtools::dup_gcd;
use bela_polys::sqfreetools::dup_sqf_list;

/// `f` over `QQ`, for the complex algorithms.
fn to_qq(f: &[Coef], k: &Dom, what: &str) -> PResult<Vec<Coef>> {
    match k {
        Dom::ZZ => Ok(dup_convert(f, k, &Dom::QQ)),
        Dom::QQ => Ok(f.to_vec()),
        _ => Err(PolyError::Domain(format!(
            "{what} is not supported over {k:?}"
        ))),
    }
}

/// `2*max(|c|/|lc|)`: twice the largest coefficient ratio, a bound on the
/// absolute values of the roots.
fn root_box(f: &[Coef]) -> BigRational {
    let lc = f[0].as_rat().abs();
    let m = f.iter().map(|c| c.as_rat().abs() / &lc).max().unwrap();
    m * BigRational::from_integer(2.into())
}

/// The rectangle `[(u, v), (s, t)]` with its boundary analysed.
pub(super) fn boundary(
    f: &RealImag,
    (u, v): &Point,
    (s, t): &Point,
    exclude: Exclude<'_>,
) -> PResult<Rect> {
    let [f1l1, f2l1] = f.eval_in(v, 1)?;
    let [f1l2, f2l2] = f.eval_in(s, 0)?;
    let [f1l3, f2l3] = f.eval_in(t, 1)?;
    let [f1l4, f2l4] = f.eval_in(u, 0)?;
    let i1 = isolate_side(&[f1l1.clone(), f2l1.clone()], u, s)?;
    let i2 = isolate_side(&[f1l2.clone(), f2l2.clone()], v, t)?;
    let i3 = reverse_intervals(&isolate_side(&[f1l3.clone(), f2l3.clone()], u, s)?);
    let i4 = reverse_intervals(&isolate_side(&[f1l4.clone(), f2l4.clone()], v, t)?);
    let q = [
        intervals_to_quadrants(&i1, &f1l1, &f2l1, u, s)?,
        intervals_to_quadrants(&i2, &f1l2, &f2l2, v, t)?,
        intervals_to_quadrants(&i3, &f1l3, &f2l3, s, u)?,
        intervals_to_quadrants(&i4, &f1l4, &f2l4, t, v)?,
    ];
    let rules = traverse_quadrants([&q[0], &q[1], &q[2], &q[3]], exclude)?;
    Ok(Rect {
        n: winding_number(&rules),
        a: (u.clone(), v.clone()),
        b: (s.clone(), t.clone()),
        i: [i1, i2, i3, i4],
        q,
        f1: [f1l1, f1l2, f1l3, f1l4],
        f2: [f2l1, f2l2, f2l3, f2l4],
    })
}

fn real_imag(f: &[Coef]) -> RealImag {
    let (f1, f2) = dup_real_imag(f, &Dom::QQ);
    RealImag { f1, f2 }
}

/// `dup_count_complex_roots(f, K, inf, sup, exclude)`: the number of roots
/// of `f` in the rectangle with corners `inf` and `sup` (by default one
/// containing all roots).
pub fn dup_count_complex_roots(
    f: &[Coef],
    k: &Dom,
    inf: Option<&Point>,
    sup: Option<&Point>,
    exclude: Exclude<'_>,
) -> PResult<i64> {
    if !matches!(k, Dom::ZZ | Dom::QQ) {
        return Err(PolyError::Domain(format!(
            "complex root counting is not supported over {k:?}"
        )));
    }
    let f = to_qq(f, k, "complex root counting")?;
    let b = if inf.is_none() || sup.is_none() {
        if f.is_empty() {
            return Err(PolyError::Value("max() iterable argument is empty".into()));
        }
        root_box(&f)
    } else {
        BigRational::zero()
    };
    let a = inf.cloned().unwrap_or_else(|| (-b.clone(), -b.clone()));
    let c = sup.cloned().unwrap_or_else(|| (b.clone(), b.clone()));
    // A point rectangle has no boundary to wind around. Evaluate in
    // QQ(i) and divide by the linear factor until the remainder is nonzero.
    if a == c && matches!(exclude, Exclude::Nothing) {
        let k = Dom::QQ_I;
        let root = Coef::GRat(Box::new(a));
        let divisor = [k.one(), k.neg(&root)];
        let mut g = dup_convert(&f, &Dom::QQ, &k);
        let mut n = 0;
        while dup_degree(&g) > 0 {
            let (quotient, remainder) = dup_div(&g, &divisor, &k)?;
            if !remainder.is_empty() {
                break;
            }
            n += 1;
            g = quotient;
        }
        return Ok(n);
    }
    if !matches!(exclude, Exclude::Nothing) || dup_degree(&f) <= 0 {
        return Ok(boundary(&real_imag(&f), &a, &c, exclude)?.n);
    }
    // The rules for a root on the boundary hold for simple roots only.
    let (_, parts) = dup_sqf_list(&f, &Dom::QQ, false)?;
    let mut n = 0;
    for (part, multiplicity) in &parts {
        let parts = real_imag(part);
        let count = if a.0 == c.0 || a.1 == c.1 {
            count_on_segment(&parts, &a, &c)?
        } else {
            boundary(&parts, &a, &c, Exclude::Nothing)?.n
        };
        n += count * *multiplicity as i64;
    }
    Ok(n)
}

/// The number of roots of the square-free `f` on the horizontal or vertical
/// segment from `a` to `b`, which has no inside to wind around: the common
/// real roots of the real and the imaginary part on it.
fn count_on_segment(f: &RealImag, a: &Point, b: &Point) -> PResult<i64> {
    let ([re, im], s, t) = if a.0 == b.0 {
        (f.eval_in(&a.0, 0)?, &a.1, &b.1)
    } else {
        (f.eval_in(&a.1, 1)?, &a.0, &b.0)
    };
    let common = dup_gcd(&re, &im, &Dom::QQ)?;
    let n = dup_count_real_roots(&common, &Dom::QQ, Some(s.min(t)), Some(s.max(t)))?;
    Ok(n as i64)
}

/// The rectangles each holding one root (in the upper half-plane), sorted
/// by their south-west corner, and the polynomial's real and imaginary parts.
fn isolate_upper_roots(
    f: &[Coef],
    k: &Dom,
    eps: Option<&BigRational>,
    inf: Option<&BigRational>,
    sup: Option<&BigRational>,
) -> PResult<Vec<ComplexInterval>> {
    let what = "isolation of complex roots";
    if !matches!(k, Dom::ZZ | Dom::QQ) {
        return Err(PolyError::Domain(format!(
            "{what} is not supported over {k:?}"
        )));
    }
    if dup_degree(f) <= 0 {
        return Ok(vec![]);
    }
    let f = to_qq(f, k, what)?;
    let b = root_box(&f);
    let (mut u, v, mut s, t) = (-b.clone(), BigRational::zero(), b.clone(), b);
    if let Some(x) = inf {
        u = x.clone();
    }
    if let Some(x) = sup {
        s = x.clone();
    }
    if v.is_negative() || t <= v || s <= u {
        return Err(PolyError::Value(
            "not a valid complex isolation rectangle".into(),
        ));
    }
    let parts = Arc::new(real_imag(&f));
    let rect = boundary(&parts, &(u, v), &(s, t), Exclude::Nothing)?;
    if rect.n == 0 {
        return Ok(vec![]);
    }
    let small = |r: &Rect| match eps {
        Some(eps) => &r.b.0 - &r.a.0 < *eps && &r.b.1 - &r.a.1 < *eps,
        None => true,
    };
    let (mut rects, mut roots) = (vec![rect], vec![]);
    while !rects.is_empty() {
        // `_depth_first_select`: the first rectangle of least area.
        let area = |r: &Rect| (&r.b.0 - &r.a.0) * (&r.b.1 - &r.a.1);
        let mut j = 0;
        for i in 1..rects.len() {
            if area(&rects[i]) < area(&rects[j]) {
                j = i;
            }
        }
        let rect = rects.remove(j);
        let (lo, hi) = rect.bisect(&parts)?;
        for half in [lo, hi] {
            if half.n >= 1 {
                if half.n == 1 && small(&half) {
                    roots.push(ComplexInterval::from_rect(half, parts.clone(), false));
                } else {
                    rects.push(half);
                }
            }
        }
    }
    roots.sort_by_key(|r| (r.ax(), r.ay()));
    Ok(roots)
}

/// `dup_isolate_complex_roots_sqf(f, K, eps, inf, sup, blackbox=True)`:
/// isolating rectangles of the non-real roots of a square-free `f` over `ZZ`
/// or `QQ`, each conjugate pair as the lower root then the upper one.
/// `inf` and `sup` bound the real parts.
pub fn dup_isolate_complex_roots_sqf_blackbox(
    f: &[Coef],
    k: &Dom,
    eps: Option<&BigRational>,
    inf: Option<&BigRational>,
    sup: Option<&BigRational>,
) -> PResult<Vec<ComplexInterval>> {
    let roots = isolate_upper_roots(f, k, eps, inf, sup)?;
    Ok(roots.into_iter().flat_map(|r| [r.conjugate(), r]).collect())
}

/// `dup_isolate_complex_roots_sqf(f, K, eps, inf, sup)`: the rectangles as
/// their `((ax, ay), (bx, by))` corners.
pub fn dup_isolate_complex_roots_sqf(
    f: &[Coef],
    k: &Dom,
    eps: Option<&BigRational>,
    inf: Option<&BigRational>,
    sup: Option<&BigRational>,
) -> PResult<Vec<(Point, Point)>> {
    Ok(dup_isolate_complex_roots_sqf_blackbox(f, k, eps, inf, sup)?
        .iter()
        .map(ComplexInterval::as_tuple)
        .collect())
}

/// `dup_isolate_all_roots_sqf(f, K, eps, inf, sup, fast)`: the real and the
/// complex isolating intervals of a square-free `f`.
#[allow(clippy::type_complexity)]
pub fn dup_isolate_all_roots_sqf(
    f: &[Coef],
    k: &Dom,
    eps: Option<&BigRational>,
    inf: Option<&BigRational>,
    sup: Option<&BigRational>,
    fast: bool,
) -> PResult<(Vec<Interval>, Vec<(Point, Point)>)> {
    Ok((
        dup_isolate_real_roots_sqf(f, k, eps, inf, sup, fast)?,
        dup_isolate_complex_roots_sqf(f, k, eps, inf, sup)?,
    ))
}

/// `dup_isolate_all_roots_sqf(..., blackbox=True)`.
#[allow(clippy::type_complexity)]
pub fn dup_isolate_all_roots_sqf_blackbox(
    f: &[Coef],
    k: &Dom,
    eps: Option<&BigRational>,
    inf: Option<&BigRational>,
    sup: Option<&BigRational>,
    fast: bool,
) -> PResult<(Vec<RealInterval>, Vec<ComplexInterval>)> {
    Ok((
        dup_isolate_real_roots_sqf_blackbox(f, k, eps, inf, sup, fast)?,
        dup_isolate_complex_roots_sqf_blackbox(f, k, eps, inf, sup)?,
    ))
}

/// `dup_isolate_all_roots(f, K, eps, inf, sup, fast)`: as
/// [`dup_isolate_all_roots_sqf`] with the multiplicity, for `f` a power of a
/// square-free polynomial (SymPy raises `NotImplementedError` otherwise).
#[allow(clippy::type_complexity)]
pub fn dup_isolate_all_roots(
    f: &[Coef],
    k: &Dom,
    eps: Option<&BigRational>,
    inf: Option<&BigRational>,
    sup: Option<&BigRational>,
    fast: bool,
) -> PResult<(Vec<(Interval, usize)>, Vec<((Point, Point), usize)>)> {
    if !matches!(k, Dom::ZZ | Dom::QQ) {
        return Err(PolyError::Domain(format!(
            "isolation of real and complex roots is not supported over {k:?}"
        )));
    }
    let (_, factors) = dup_sqf_list(f, k, false)?;
    let [(g, m)] = &factors[..] else {
        return Err(PolyError::NotImplemented(
            "only trivial square-free polynomials are supported".into(),
        ));
    };
    let (real, complex) = dup_isolate_all_roots_sqf(g, k, eps, inf, sup, fast)?;
    Ok((
        real.into_iter().map(|i| (i, *m)).collect(),
        complex.into_iter().map(|i| (i, *m)).collect(),
    ))
}
