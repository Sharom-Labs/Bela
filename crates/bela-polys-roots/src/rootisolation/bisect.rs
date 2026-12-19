//! A rectangle of the Collins-Krandick algorithm with everything known about
//! its boundary, and its vertical and horizontal bisection.

use num_rational::BigRational;
use std::cmp::Ordering;

use super::disjoin::isolate_edge_basis;
use super::quadrants::{Exclude, Quad, intervals_to_quadrants, traverse_quadrants, winding_number};
use super::refine::{Refinement, refine_real_root_zz};
use super::{IsolatedRoot, Point, qcmp};
use bela_polys::densebasic::Dmp;
use bela_polys::densetools::dmp_eval_in;
use bela_polys::domain::{Coef, Dom, PResult};

/// `f = f1 + I*f2` at `x + I*y`, both in `QQ[x, y]`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct RealImag {
    pub f1: Dmp,
    pub f2: Dmp,
}

impl RealImag {
    /// `(f1, f2)` with `x_j` (`0` for `x`, `1` for `y`) set to `a`.
    pub(crate) fn eval_in(&self, a: &BigRational, j: usize) -> PResult<[Vec<Coef>; 2]> {
        let a = Coef::Rat(a.clone());
        let at =
            |f: &Dmp| -> PResult<Vec<Coef>> { Ok(dmp_eval_in(f, &a, j, 1, &Dom::QQ)?.into_leaf()) };
        Ok([at(&self.f1)?, at(&self.f2)?])
    }
}

/// A rectangle `[a, b]` (south-west and north-east corners) with the number
/// `n` of roots inside it and, for its sides in counterclockwise order
/// (south, east, north, west), the roots of `f1` and `f2` on them, the
/// quadrant sequences, and `f1` and `f2` restricted to them.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Rect {
    pub n: i64,
    pub a: Point,
    pub b: Point,
    pub i: [Vec<IsolatedRoot>; 4],
    pub q: [Vec<Quad>; 4],
    pub f1: [Vec<Coef>; 4],
    pub f2: [Vec<Coef>; 4],
}

/// `dup_isolate_real_roots_list([g1, g2], F, inf, sup, fast=True,
/// strict=True, basis=True)`.
pub(crate) fn isolate_side(
    g: &[Vec<Coef>; 2],
    inf: &BigRational,
    sup: &BigRational,
) -> PResult<Vec<IsolatedRoot>> {
    isolate_edge_basis(g, &Dom::QQ, inf, sup)
}

/// `_reverse_intervals`: for traversing a side backwards.
pub(crate) fn reverse_intervals(intervals: &[IsolatedRoot]) -> Vec<IsolatedRoot> {
    intervals
        .iter()
        .rev()
        .map(|r| IsolatedRoot {
            interval: (r.interval.1.clone(), r.interval.0.clone()),
            ..r.clone()
        })
        .collect()
}

/// Split the roots on a side cut at `x` into those on either part (a root
/// exactly at `x` goes to both), refining intervals that straddle `x`.
/// `reversed` sides store their intervals as `(hi, lo)`.
fn split_side(
    side: &[IsolatedRoot],
    x: &BigRational,
    reversed: bool,
) -> PResult<(Vec<IsolatedRoot>, Vec<IsolatedRoot>)> {
    let (mut lo, mut hi) = (vec![], vec![]);
    for r in side {
        let (a, b) = if reversed {
            (&r.interval.1, &r.interval.0)
        } else {
            (&r.interval.0, &r.interval.1)
        };
        if a == b {
            match qcmp(a, x) {
                Ordering::Equal => {
                    lo.push(r.clone());
                    hi.push(r.clone());
                }
                Ordering::Less => lo.push(r.clone()),
                Ordering::Greater => hi.push(r.clone()),
            }
        } else if qcmp(b, x).is_le() {
            lo.push(r.clone());
        } else if qcmp(a, x).is_ge() {
            hi.push(r.clone());
        } else {
            let refinement = Refinement {
                disjoint: Some(x),
                fast: true,
                ..Refinement::default()
            };
            let (a, b) = refine_real_root_zz(&r.basis, a, b, refinement)?;
            let refined = IsolatedRoot {
                interval: if reversed {
                    (b.clone(), a.clone())
                } else {
                    (a.clone(), b.clone())
                },
                ..r.clone()
            };
            if qcmp(&b, x).is_le() {
                lo.push(refined.clone());
            }
            if qcmp(&a, x).is_ge() {
                hi.push(refined);
            }
        }
    }
    Ok((lo, hi))
}

fn midpoint(a: &BigRational, b: &BigRational) -> BigRational {
    (a + b) / BigRational::from_integer(2.into())
}

fn count(q: &[Vec<Quad>; 4]) -> PResult<i64> {
    let sides = [&q[0][..], &q[1][..], &q[2][..], &q[3][..]];
    Ok(winding_number(&traverse_quadrants(
        sides,
        Exclude::Bisection,
    )?))
}

impl Rect {
    /// `_vertical_bisection`: the left and right halves.
    pub(crate) fn bisect_vertically(&self, f: &RealImag) -> PResult<(Rect, Rect)> {
        let ((u, v), (s, t)) = (&self.a, &self.b);
        let x = midpoint(u, s);
        let [f1v, f2v] = f.eval_in(&x, 0)?;
        let iv = isolate_side(&[f1v.clone(), f2v.clone()], v, t)?;
        let (i1l, i1r) = split_side(&self.i[0], &x, false)?;
        let (i3l, i3r) = split_side(&self.i[2], &x, true)?;
        let i4r = reverse_intervals(&iv);
        let (f1s, f2s) = (&self.f1, &self.f2);
        let quads =
            |i: &[IsolatedRoot], g1: &[Coef], g2: &[Coef], p: &BigRational, q: &BigRational| {
                intervals_to_quadrants(i, g1, g2, p, q)
            };
        let ql = [
            quads(&i1l, &f1s[0], &f2s[0], u, &x)?,
            quads(&iv, &f1v, &f2v, v, t)?,
            quads(&i3l, &f1s[2], &f2s[2], &x, u)?,
            self.q[3].clone(),
        ];
        let qr = [
            quads(&i1r, &f1s[0], &f2s[0], &x, s)?,
            self.q[1].clone(),
            quads(&i3r, &f1s[2], &f2s[2], s, &x)?,
            quads(&i4r, &f1v, &f2v, t, v)?,
        ];
        let left = Rect {
            n: count(&ql)?,
            a: (u.clone(), v.clone()),
            b: (x.clone(), t.clone()),
            i: [i1l, iv, i3l, self.i[3].clone()],
            q: ql,
            f1: [f1s[0].clone(), f1v.clone(), f1s[2].clone(), f1s[3].clone()],
            f2: [f2s[0].clone(), f2v.clone(), f2s[2].clone(), f2s[3].clone()],
        };
        let right = Rect {
            n: count(&qr)?,
            a: (x.clone(), v.clone()),
            b: (s.clone(), t.clone()),
            i: [i1r, self.i[1].clone(), i3r, i4r],
            q: qr,
            f1: [f1s[0].clone(), f1s[1].clone(), f1s[2].clone(), f1v],
            f2: [f2s[0].clone(), f2s[1].clone(), f2s[2].clone(), f2v],
        };
        Ok((left, right))
    }

    /// `_horizontal_bisection`: the bottom and upper halves.
    pub(crate) fn bisect_horizontally(&self, f: &RealImag) -> PResult<(Rect, Rect)> {
        let ((u, v), (s, t)) = (&self.a, &self.b);
        let y = midpoint(v, t);
        let [f1h, f2h] = f.eval_in(&y, 1)?;
        let ih = isolate_side(&[f1h.clone(), f2h.clone()], u, s)?;
        let (i2b, i2u) = split_side(&self.i[1], &y, false)?;
        let (i4b, i4u) = split_side(&self.i[3], &y, true)?;
        let i3b = reverse_intervals(&ih);
        let (f1s, f2s) = (&self.f1, &self.f2);
        let quads =
            |i: &[IsolatedRoot], g1: &[Coef], g2: &[Coef], p: &BigRational, q: &BigRational| {
                intervals_to_quadrants(i, g1, g2, p, q)
            };
        let qb = [
            self.q[0].clone(),
            quads(&i2b, &f1s[1], &f2s[1], v, &y)?,
            quads(&i3b, &f1h, &f2h, s, u)?,
            quads(&i4b, &f1s[3], &f2s[3], &y, v)?,
        ];
        let qu = [
            quads(&ih, &f1h, &f2h, u, s)?,
            quads(&i2u, &f1s[1], &f2s[1], &y, t)?,
            self.q[2].clone(),
            quads(&i4u, &f1s[3], &f2s[3], t, &y)?,
        ];
        let bottom = Rect {
            n: count(&qb)?,
            a: (u.clone(), v.clone()),
            b: (s.clone(), y.clone()),
            i: [self.i[0].clone(), i2b, i3b, i4b],
            q: qb,
            f1: [f1s[0].clone(), f1s[1].clone(), f1h.clone(), f1s[3].clone()],
            f2: [f2s[0].clone(), f2s[1].clone(), f2h.clone(), f2s[3].clone()],
        };
        let upper = Rect {
            n: count(&qu)?,
            a: (u.clone(), y.clone()),
            b: (s.clone(), t.clone()),
            i: [ih, i2u, self.i[2].clone(), i4u],
            q: qu,
            f1: [f1h, f1s[1].clone(), f1s[2].clone(), f1s[3].clone()],
            f2: [f2h, f2s[1].clone(), f2s[2].clone(), f2s[3].clone()],
        };
        Ok((bottom, upper))
    }

    /// Bisect across the longer side (vertically when wider than tall).
    pub(crate) fn bisect(&self, f: &RealImag) -> PResult<(Rect, Rect)> {
        let width = &self.b.0 - &self.a.0;
        let height = &self.b.1 - &self.a.1;
        if width > height {
            self.bisect_vertically(f)
        } else {
            self.bisect_horizontally(f)
        }
    }
}
