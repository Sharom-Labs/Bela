//! Fully qualified isolating intervals that refine themselves:
//! `RealInterval` and `ComplexInterval`.

use std::fmt;
use std::sync::{Arc, OnceLock};

use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{One as _, Signed, Zero};

use super::bisect::{RealImag, Rect};
use super::refine::{mobius_from_interval, refine_once};
use super::zpoly::{self, ZPoly};
use super::{Interval, IsolatedRoot, Mobius, Point};
use bela_polys::domain::{Coef, PResult, PolyError};

fn two() -> BigRational {
    BigRational::from_integer(2.into())
}

/// A real isolating interval: a Möbius transform `(a, b, c, d)` taking the
/// positive reals onto the interval (of `-x` when `neg`), with `f` over `ZZ`
/// composed with it.
#[derive(Clone, PartialEq, Eq, Debug, Hash)]
pub struct RealInterval {
    mobius: Mobius,
    neg: bool,
    f: ZPoly,
    // A unimodular transform has coprime endpoint numerators/denominators.
    // Refinement without scaling preserves this, except for a collapsed root.
    unit_determinant: bool,
}

impl RealInterval {
    /// `RealInterval((s, t), f, ZZ)`: the interval `(s, t)` of a root of
    /// `f`, which must not contain zero in its interior.
    pub fn new(s: &BigRational, t: &BigRational, f: &[BigInt]) -> PResult<RealInterval> {
        let (mut s, mut t) = (s.clone(), t.clone());
        let mut f = f.to_vec();
        let mut neg = false;
        if s.is_negative() {
            if !t.is_positive() {
                f = zpoly::mirror(&f);
                (s, t, neg) = (-t, -s, true);
            } else {
                return Err(PolyError::Value(format!(
                    "Cannot refine a real root in ({s}, {t})"
                )));
            }
        }
        let mobius = mobius_from_interval(&s, &t);
        let f = zpoly::transform(&f, &mobius);
        Ok(Self::from_parts(mobius, neg, f))
    }

    /// `RealInterval(mobius + (neg,), f, ZZ)`: an interval from its parts.
    pub fn from_parts(mobius: Mobius, neg: bool, f: ZPoly) -> RealInterval {
        let [a, b, c, d] = &mobius;
        let unit_determinant = (a * d - b * c).abs().is_one();
        RealInterval {
            mobius,
            neg,
            f,
            unit_determinant,
        }
    }

    /// SymPy's `args`: `(mobius + (neg,), f, ZZ)`.
    pub fn args(&self) -> (&Mobius, bool, &[BigInt]) {
        (&self.mobius, self.neg, &self.f)
    }

    pub fn mobius(&self) -> &Mobius {
        &self.mobius
    }

    pub fn neg(&self) -> bool {
        self.neg
    }

    /// The transformed polynomial over `ZZ`.
    pub fn f(&self) -> &[BigInt] {
        &self.f
    }

    pub fn f_coefs(&self) -> Vec<Coef> {
        zpoly::to_coefs(&self.f)
    }

    /// The left end when `!neg`, minus the right end when `neg`.
    fn end(&self, neg: bool) -> BigRational {
        let [a, b, c, d] = &self.mobius;
        let (ad, bc) = (a * d, b * c);
        let reduced = |n: &BigInt, d: &BigInt| {
            if self.unit_determinant && d.is_positive() {
                BigRational::new_raw(n.clone(), d.clone())
            } else {
                BigRational::new(n.clone(), d.clone())
            }
        };
        let ac = || reduced(a, c);
        let bd = || reduced(b, d);
        if !neg {
            if ad < bc { ac() } else { bd() }
        } else if ad > bc {
            -ac()
        } else {
            -bd()
        }
    }

    /// The left end.
    pub fn a(&self) -> BigRational {
        self.end(self.neg)
    }

    /// The right end.
    pub fn b(&self) -> BigRational {
        -self.end(!self.neg)
    }

    pub fn dx(&self) -> BigRational {
        let [a, b, c, d] = &self.mobius;
        if c.is_positive() && d.is_positive() {
            if self.unit_determinant {
                return BigRational::new_raw(BigInt::one(), c * d);
            }
            // Endpoints are a/c and b/d (possibly mirrored). Form the
            // difference before reducing, rather than reducing both ends and
            // then their difference. This matters for refined, large bounds.
            return BigRational::new((a * d - b * c).abs(), c * d);
        }
        self.b() - self.a()
    }

    pub fn center(&self) -> BigRational {
        let [a, b, c, d] = &self.mobius;
        if c.is_positive() && d.is_positive() {
            let ad = a * d;
            let bc = b * c;
            let numerator = ad + bc;
            let numerator = if self.neg { -numerator } else { numerator };
            let denominator = c * d;
            if self.unit_determinant {
                // For a*d-b*c = +/-1, a*d+b*c is odd and coprime to c*d.
                // Continued-fraction refinement preserves this determinant,
                // so the center is already reduced: no large GCD needed.
                return BigRational::new_raw(numerator, denominator << 1usize);
            }
            return BigRational::new(numerator, denominator << 1usize);
        }
        (self.a() + self.b()) / two()
    }

    pub fn max_denom(&self) -> BigInt {
        let [_, _, c, d] = &self.mobius;
        if self.unit_determinant && c.is_positive() && d.is_positive() {
            return c.max(d).clone();
        }
        self.a().denom().clone().max(self.b().denom().clone())
    }

    pub fn as_tuple(&self) -> Interval {
        (self.a(), self.b())
    }

    /// `(re, im) in self`.
    pub fn contains(&self, re: &BigRational, im: &BigRational) -> bool {
        im.is_zero() && self.a() <= *re && *re <= self.b()
    }

    pub fn is_disjoint_real(&self, other: &RealInterval) -> bool {
        self.b() < other.a() || other.b() < self.a()
    }

    pub fn is_disjoint_complex(&self, other: &ComplexInterval) -> bool {
        self.b() < other.ax() || other.bx() < self.a() || (other.ay() * other.by()).is_positive()
    }

    pub fn is_disjoint(&self, other: &RootInterval) -> bool {
        match other {
            RootInterval::Real(r) => self.is_disjoint_real(r),
            RootInterval::Complex(c) => self.is_disjoint_complex(c),
        }
    }

    /// `_inner_refine`: one continued-fraction step.
    pub fn inner_refine(&self) -> RealInterval {
        let (f, mobius) = refine_once(self.f.clone(), self.mobius.clone(), false);
        // Every step with fast=false is a determinant-preserving shear or
        // sign-changing inversion. A rational root can collapse both ends,
        // which has determinant zero and must keep the generic reductions.
        let collapsed = mobius[0] == mobius[1] && mobius[2] == mobius[3];
        RealInterval {
            mobius,
            neg: self.neg,
            f,
            unit_determinant: self.unit_determinant && !collapsed,
        }
    }

    pub fn refine(&self) -> RealInterval {
        self.inner_refine()
    }

    /// Refine both intervals until they are disjoint.
    pub fn refine_disjoint(&self, other: &RealInterval) -> (RealInterval, RealInterval) {
        let (mut x, mut y) = (self.clone(), other.clone());
        while !x.is_disjoint_real(&y) {
            (x, y) = (x.inner_refine(), y.inner_refine());
        }
        (x, y)
    }

    /// Refine until narrower than `dx`.
    pub fn refine_size(&self, dx: &BigRational) -> RealInterval {
        let mut x = self.clone();
        while x.dx() >= *dx {
            x = x.inner_refine();
        }
        x
    }

    pub fn refine_step(&self, steps: usize) -> RealInterval {
        let mut x = self.clone();
        for _ in 0..steps {
            x = x.inner_refine();
        }
        x
    }
}

impl fmt::Display for RealInterval {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "({}, {})", self.a(), self.b())
    }
}

/// A complex isolating rectangle of a root in the upper half-plane (or, when
/// `conj`, of its conjugate), with everything the Collins-Krandick bisection
/// needs to refine it.
///
/// The boundary analysis (the roots of the real and imaginary parts on each
/// side) of a rectangle from [`ComplexInterval::shrink_certified`] is done
/// only when a bisection or a comparison needs it. It is a function of the
/// corners alone, so it comes out exactly as an eager analysis would have.
#[derive(Clone)]
pub struct ComplexInterval {
    /// The upper root's corners `(a, b)`.
    corners: Box<(Point, Point)>,
    /// The boundary analysis of `corners`, shared by clones.
    exact: Arc<OnceLock<Rect>>,
    parts: Arc<RealImag>,
    conj: bool,
}

impl PartialEq for ComplexInterval {
    fn eq(&self, other: &Self) -> bool {
        if self.conj != other.conj || self.corners != other.corners || self.parts != other.parts {
            return false;
        }
        if Arc::ptr_eq(&self.exact, &other.exact) {
            return true;
        }
        matches!((self.exact(), other.exact()), (Ok(x), Ok(y)) if x == y)
    }
}

impl Eq for ComplexInterval {}

impl fmt::Debug for ComplexInterval {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut d = f.debug_struct("ComplexInterval");
        match self.exact() {
            Ok(rect) => d.field("rect", rect),
            Err(_) => d.field("corners", &self.corners),
        };
        d.field("parts", &self.parts)
            .field("conj", &self.conj)
            .finish()
    }
}

impl ComplexInterval {
    pub(crate) fn from_rect(rect: Rect, parts: Arc<RealImag>, conj: bool) -> ComplexInterval {
        ComplexInterval {
            corners: Box::new((rect.a.clone(), rect.b.clone())),
            exact: Arc::new(OnceLock::from(rect)),
            parts,
            conj,
        }
    }

    /// The boundary analysis, done now if it was deferred.
    fn exact(&self) -> PResult<&Rect> {
        if let Some(rect) = self.exact.get() {
            return Ok(rect);
        }
        let (a, b) = &*self.corners;
        let rect = super::complex::boundary(&self.parts, a, b, super::quadrants::Exclude::Nothing)?;
        if rect.n != 1 {
            return Err(PolyError::Value(
                "refinement box must contain exactly one root".into(),
            ));
        }
        let _ = self.exact.set(rect);
        Ok(self.exact.get().expect("just set"))
    }

    /// The south-west corner of the upper root's rectangle.
    pub fn a(&self) -> &Point {
        &self.corners.0
    }

    /// The north-east corner of the upper root's rectangle.
    pub fn b(&self) -> &Point {
        &self.corners.1
    }

    pub fn conj(&self) -> bool {
        self.conj
    }

    /// The roots of `f1` and `f2` on the rectangle's sides (south, east,
    /// north, west), part of SymPy's `args`.
    pub fn side_roots(&self) -> PResult<&[Vec<IsolatedRoot>; 4]> {
        Ok(&self.exact()?.i)
    }

    pub fn ax(&self) -> BigRational {
        self.a().0.clone()
    }

    pub fn ay(&self) -> BigRational {
        if self.conj {
            -&self.b().1
        } else {
            self.a().1.clone()
        }
    }

    pub fn bx(&self) -> BigRational {
        self.b().0.clone()
    }

    pub fn by(&self) -> BigRational {
        if self.conj {
            -&self.a().1
        } else {
            self.b().1.clone()
        }
    }

    pub fn dx(&self) -> BigRational {
        &self.b().0 - &self.a().0
    }

    pub fn dy(&self) -> BigRational {
        &self.b().1 - &self.a().1
    }

    pub fn center(&self) -> Point {
        (
            (self.ax() + self.bx()) / two(),
            (self.ay() + self.by()) / two(),
        )
    }

    pub fn max_denom(&self) -> BigInt {
        [self.ax(), self.bx(), self.ay(), self.by()]
            .iter()
            .map(|x| x.denom().clone())
            .max()
            .unwrap()
    }

    /// `((ax, ay), (bx, by))`.
    pub fn as_tuple(&self) -> (Point, Point) {
        ((self.ax(), self.ay()), (self.bx(), self.by()))
    }

    /// The same root's conjugate, in the lower half-plane.
    pub fn conjugate(&self) -> ComplexInterval {
        ComplexInterval {
            conj: true,
            ..self.clone()
        }
    }

    /// `(re, im) in self`.
    pub fn contains(&self, re: &BigRational, im: &BigRational) -> bool {
        self.ax() <= *re && *re <= self.bx() && self.ay() <= *im && *im <= self.by()
    }

    pub fn is_disjoint_complex(&self, other: &ComplexInterval) -> bool {
        if self.conj != other.conj {
            return true;
        }
        if self.bx() < other.ax() || other.bx() < self.ax() {
            return true;
        }
        self.by() < other.ay() || other.by() < self.ay()
    }

    pub fn is_disjoint(&self, other: &RootInterval) -> bool {
        match other {
            RootInterval::Real(r) => r.is_disjoint_complex(self),
            RootInterval::Complex(c) => self.is_disjoint_complex(c),
        }
    }

    /// Replace this rectangle by a contained box with exactly one root.
    /// Analyse its boundary so all subsequent interval operations remain valid.
    pub fn refine_box(&self, a: &Point, b: &Point) -> PResult<ComplexInterval> {
        let shrunk = self.shrink_certified(a, b)?;
        shrunk.exact()?;
        Ok(shrunk)
    }

    /// [`ComplexInterval::refine_box`] for a box that certifiably holds this
    /// interval's root strictly inside (a certified disk around it, say).
    /// Above the real axis the box then holds exactly one root and none on
    /// its sides, as the rectangle isolates the root, so its boundary
    /// analysis waits until a bisection needs it.
    pub fn shrink_certified(&self, a: &Point, b: &Point) -> PResult<ComplexInterval> {
        if a.0 >= b.0
            || a.1 >= b.1
            || a.0 < self.ax()
            || b.0 > self.bx()
            || a.1 < self.ay()
            || b.1 > self.by()
        {
            return Err(PolyError::Value(
                "refinement box is not contained in the interval".into(),
            ));
        }
        let (a, b) = if self.conj {
            ((a.0.clone(), -&b.1), (b.0.clone(), -&a.1))
        } else {
            (a.clone(), b.clone())
        };
        let shrunk = ComplexInterval {
            corners: Box::new((a, b)),
            exact: Arc::new(OnceLock::new()),
            parts: self.parts.clone(),
            conj: self.conj,
        };
        // A box on the real axis may have real roots on its lower side,
        // which the analysis rejects: analyse it now, as `refine_box` does.
        if !shrunk.a().1.is_positive() {
            shrunk.exact()?;
        }
        Ok(shrunk)
    }

    /// `_inner_refine`: one bisection, keeping the half with the root.
    pub fn inner_refine(&self) -> PResult<ComplexInterval> {
        let (lo, hi) = self.exact()?.bisect(&self.parts)?;
        let rect = if lo.n == 1 { lo } else { hi };
        Ok(ComplexInterval::from_rect(
            rect,
            self.parts.clone(),
            self.conj,
        ))
    }

    pub fn refine(&self) -> PResult<ComplexInterval> {
        self.inner_refine()
    }

    /// Refine both intervals until they are disjoint.
    pub fn refine_disjoint(
        &self,
        other: &ComplexInterval,
    ) -> PResult<(ComplexInterval, ComplexInterval)> {
        let (mut x, mut y) = (self.clone(), other.clone());
        while !x.is_disjoint_complex(&y) {
            (x, y) = (x.inner_refine()?, y.inner_refine()?);
        }
        Ok((x, y))
    }

    /// Refine until narrower than `dx` and lower than `dy`.
    pub fn refine_size(&self, dx: &BigRational, dy: &BigRational) -> PResult<ComplexInterval> {
        let mut x = self.clone();
        while !(x.dx() < *dx && x.dy() < *dy) {
            x = x.inner_refine()?;
        }
        Ok(x)
    }

    pub fn refine_step(&self, steps: usize) -> PResult<ComplexInterval> {
        let mut x = self.clone();
        for _ in 0..steps {
            x = x.inner_refine()?;
        }
        Ok(x)
    }
}

impl fmt::Display for ComplexInterval {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "({}, {}) x ({}, {})",
            self.ax(),
            self.bx(),
            self.ay(),
            self.by()
        )
    }
}

/// A real or a complex isolating interval.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum RootInterval {
    Real(RealInterval),
    Complex(ComplexInterval),
}

impl RootInterval {
    pub fn is_disjoint(&self, other: &RootInterval) -> bool {
        match self {
            RootInterval::Real(r) => r.is_disjoint(other),
            RootInterval::Complex(c) => c.is_disjoint(other),
        }
    }

    pub fn inner_refine(&self) -> PResult<RootInterval> {
        Ok(match self {
            RootInterval::Real(r) => RootInterval::Real(r.inner_refine()),
            RootInterval::Complex(c) => RootInterval::Complex(c.inner_refine()?),
        })
    }

    pub fn refine(&self) -> PResult<RootInterval> {
        self.inner_refine()
    }

    /// Refine both intervals until they are disjoint.
    pub fn refine_disjoint(&self, other: &RootInterval) -> PResult<(RootInterval, RootInterval)> {
        let (mut x, mut y) = (self.clone(), other.clone());
        while !x.is_disjoint(&y) {
            (x, y) = (x.inner_refine()?, y.inner_refine()?);
        }
        Ok((x, y))
    }
}

impl fmt::Display for RootInterval {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RootInterval::Real(r) => r.fmt(f),
            RootInterval::Complex(c) => c.fmt(f),
        }
    }
}

#[cfg(test)]
#[path = "interval/interval_arithmetic_tests.rs"]
mod interval_arithmetic_tests;

#[cfg(test)]
#[path = "interval/deferred_boundary_tests.rs"]
mod deferred_boundary_tests;
