//! SymPy's `sympy.ntheory.elliptic_curve`: Weierstrass curves
//! `y**2 + a1*x*y + a3*y = x**3 + a2*x**2 + a4*x + a6` over the rationals or
//! a prime field `GF(p)`, the group law on their projective points, point
//! orders and the rational torsion points.
//!
//! Field elements are `BigRational`s; over `GF(p)` they are integers in
//! `0..p`. Arithmetic that SymPy's domain elements would refuse (a division
//! by zero over `QQ`, a non-invertible divisor over `GF(p)`) is a
//! [`FieldError`], which the bindings raise as Python does.

use num_bigint::BigInt;
use num_integer::Integer as _;
use num_rational::BigRational;
use num_traits::{FromPrimitive as _, One as _, Signed as _, ToPrimitive as _, Zero as _};

use crate::factor::divisors_unsorted;
use crate::modular::invert;
use crate::residue::quadratic_congruence;

pub type Elem = BigRational;

/// An arithmetic failure, as the Python domain element would raise it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FieldError {
    /// `a / 0` over `QQ` (a `ZeroDivisionError` on `Fraction`s), with the
    /// dividend `a`.
    ZeroDivision(Elem),
    /// A non-invertible divisor over `GF(p)` (`pow(b, -1, p)`'s
    /// `ValueError`).
    NotInvertible,
    /// Any other `ValueError`, with its message.
    Value(String),
    /// A discriminant divisor too large for a float square root
    /// (`OverflowError`).
    Overflow,
    /// The caller's interrupt check asked to stop.
    Interrupted,
}

type FResult<T> = Result<T, FieldError>;

/// The coefficient field: `QQ` (modulus 0) or `GF(p)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Field {
    Q,
    Gf(BigInt),
}

fn int(n: impl Into<BigInt>) -> Elem {
    Elem::from_integer(n.into())
}

impl Field {
    pub fn new(modulus: &BigInt) -> Self {
        if modulus.is_zero() {
            Field::Q
        } else {
            Field::Gf(modulus.clone())
        }
    }

    pub fn characteristic(&self) -> BigInt {
        match self {
            Field::Q => BigInt::zero(),
            Field::Gf(p) => p.clone(),
        }
    }

    /// An element from a rational (over `GF(p)` an integer, reduced).
    pub fn el(&self, x: Elem) -> Elem {
        match self {
            Field::Q => x,
            Field::Gf(p) => int(x.to_integer().mod_floor(p)),
        }
    }

    fn add(&self, a: &Elem, b: &Elem) -> Elem {
        self.el(a + b)
    }
    fn sub(&self, a: &Elem, b: &Elem) -> Elem {
        self.el(a - b)
    }
    fn mul(&self, a: &Elem, b: &Elem) -> Elem {
        self.el(a * b)
    }
    fn neg(&self, a: &Elem) -> Elem {
        self.el(-a)
    }
    fn sq(&self, a: &Elem) -> Elem {
        self.mul(a, a)
    }
    fn cube(&self, a: &Elem) -> Elem {
        self.mul(&self.sq(a), a)
    }
    fn k(&self, k: i64, a: &Elem) -> Elem {
        self.mul(&int(k), a)
    }

    fn div(&self, a: &Elem, b: &Elem) -> FResult<Elem> {
        match self {
            Field::Q => {
                if b.is_zero() {
                    return Err(FieldError::ZeroDivision(a.clone()));
                }
                Ok(a / b)
            }
            Field::Gf(p) => {
                let inv = invert(&b.to_integer(), p).ok_or(FieldError::NotInvertible)?;
                Ok(self.el(a * int(inv)))
            }
        }
    }

    /// Whether `x` is an integer (always over `GF(p)`).
    fn is_integral(&self, x: &Elem) -> bool {
        x.is_integer()
    }
}

/// A projective point `(x : y : z)` of a curve.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Point {
    pub x: Elem,
    pub y: Elem,
    pub z: Elem,
}

impl Point {
    pub fn new(x: Elem, y: Elem, z: Elem) -> Self {
        Point { x, y, z }
    }
    /// The canonical projective point at infinity `(0 : 1 : 0)`.
    pub fn infinity() -> Self {
        Point::new(int(0), int(1), int(0))
    }
}

/// The result of a point order: finite, or `oo`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Order {
    Finite(u64),
    Infinite,
}

/// A Weierstrass curve with its `b` invariants and discriminant.
#[derive(Debug, Clone)]
pub struct Curve {
    pub field: Field,
    pub a1: Elem,
    pub a2: Elem,
    pub a3: Elem,
    pub a4: Elem,
    pub a6: Elem,
    pub b2: Elem,
    pub b4: Elem,
    pub b6: Elem,
    pub b8: Elem,
    pub discrim: Elem,
}

impl Curve {
    /// The curve with coefficients already converted to `field`.
    pub fn new(field: Field, a1: Elem, a2: Elem, a3: Elem, a4: Elem, a6: Elem) -> Self {
        let f = &field;
        let (a1, a2, a3, a4, a6) = (f.el(a1), f.el(a2), f.el(a3), f.el(a4), f.el(a6));
        let a1sq = f.sq(&a1);
        let b2 = f.add(&a1sq, &f.k(4, &a2));
        let b4 = f.add(&f.k(2, &a4), &f.mul(&a1, &a3));
        let b6 = f.add(&f.sq(&a3), &f.k(4, &a6));
        // a1**2*a6 + 4*a2*a6 - a1*a3*a4 + a2*a3**2 - a4**2
        let b8 = f.sub(
            &f.add(
                &f.sub(
                    &f.add(&f.mul(&a1sq, &a6), &f.mul(&f.k(4, &a2), &a6)),
                    &f.mul(&f.mul(&a1, &a3), &a4),
                ),
                &f.mul(&a2, &f.sq(&a3)),
            ),
            &f.sq(&a4),
        );
        // -b2**2*b8 - 8*b4**3 - 27*b6**2 + 9*b2*b4*b6
        let discrim = f.add(
            &f.sub(
                &f.sub(&f.mul(&f.neg(&f.sq(&b2)), &b8), &f.k(8, &f.cube(&b4))),
                &f.k(27, &f.sq(&b6)),
            ),
            &f.mul(&f.mul(&f.k(9, &b2), &b4), &b6),
        );
        Curve {
            field,
            a1,
            a2,
            a3,
            a4,
            a6,
            b2,
            b4,
            b6,
            b8,
            discrim,
        }
    }

    /// `int(discriminant)` (truncated toward zero over `QQ`).
    pub fn discriminant(&self) -> BigInt {
        self.discrim.to_integer()
    }

    /// `c4**3 / discriminant`.
    pub fn j_invariant(&self) -> FResult<Elem> {
        let f = &self.field;
        let c4 = f.sub(&f.sq(&self.b2), &f.k(24, &self.b4));
        f.div(&f.cube(&c4), &self.discrim)
    }

    /// The curve's equation at `(x, y, z)`, zero on the curve.
    fn eval(&self, x: &Elem, y: &Elem, z: &Elem) -> Elem {
        let f = &self.field;
        let terms = [
            f.mul(&f.sq(y), z),
            f.mul(&f.mul(&f.mul(&self.a1, x), y), z),
            f.mul(&f.mul(&self.a3, y), &f.sq(z)),
        ];
        let negs = [
            f.cube(x),
            f.mul(&f.mul(&self.a2, &f.sq(x)), z),
            f.mul(&f.mul(&self.a4, x), &f.sq(z)),
            f.mul(&self.a6, &f.cube(z)),
        ];
        let mut v = int(0);
        for t in terms {
            v = f.add(&v, &t);
        }
        for t in negs {
            v = f.sub(&v, &t);
        }
        v
    }

    /// Whether `(x : y : z)` (field elements) lies on the curve; over `QQ`
    /// every point with `z == 0` does.
    pub fn contains(&self, x: &Elem, y: &Elem, z: &Elem) -> bool {
        if self.field == Field::Q && z.is_zero() {
            return true;
        }
        self.eval(x, y, z).is_zero()
    }

    /// `-P`: canonical infinity, or `(x, -y - a1*x - a3, z)`.
    pub fn neg(&self, p: &Point) -> Point {
        if p.z.is_zero() {
            return Point::infinity();
        }
        let f = &self.field;
        let y = f.sub(&f.sub(&f.neg(&p.y), &f.mul(&self.a1, &p.x)), &self.a3);
        Point::new(p.x.clone(), y, p.z.clone())
    }

    /// `P + Q` by the chord-and-tangent law, with the generalized
    /// Weierstrass inverse `-P = (x, -y - a1*x - a3)`.
    pub fn add(&self, p: &Point, q: &Point) -> FResult<Point> {
        if p.z.is_zero() {
            return Ok(q.clone());
        }
        if q.z.is_zero() {
            return Ok(p.clone());
        }
        let f = &self.field;
        let (x1, y1) = (f.div(&p.x, &p.z)?, f.div(&p.y, &p.z)?);
        let (x2, y2) = (f.div(&q.x, &q.z)?, f.div(&q.y, &q.z)?);
        let (a1, a2, a3, a4, a6) = (&self.a1, &self.a2, &self.a3, &self.a4, &self.a6);
        let (slope, yint) = if x1 != x2 {
            let slope = f.div(&f.sub(&y1, &y2), &f.sub(&x1, &x2))?;
            let yint = f.div(&f.sub(&f.mul(&y1, &x2), &f.mul(&y2, &x1)), &f.sub(&x2, &x1))?;
            (slope, yint)
        } else {
            if f.add(&f.add(&f.add(&y1, &y2), &f.mul(a1, &x1)), a3)
                .is_zero()
            {
                return Ok(Point::infinity());
            }
            let den = f.add(&f.add(&f.mul(a1, &x1), a3), &f.k(2, &y1));
            // 3*x1**2 + 2*a2*x1 + a4 - a1*y1
            let snum = f.sub(
                &f.add(&f.add(&f.k(3, &f.sq(&x1)), &f.mul(&f.k(2, a2), &x1)), a4),
                &f.mul(a1, &y1),
            );
            // -x1**3 + a4*x1 + 2*a6 - a3*y1
            let ynum = f.sub(
                &f.add(&f.add(&f.neg(&f.cube(&x1)), &f.mul(a4, &x1)), &f.k(2, a6)),
                &f.mul(a3, &y1),
            );
            (f.div(&snum, &den)?, f.div(&ynum, &den)?)
        };
        // x3 = slope**2 + a1*slope - a2 - x1 - x2
        let x3 = f.sub(
            &f.sub(&f.sub(&f.add(&f.sq(&slope), &f.mul(a1, &slope)), a2), &x1),
            &x2,
        );
        // y3 = -(slope + a1)*x3 - yint - a3
        let y3 = f.sub(&f.sub(&f.mul(&f.neg(&f.add(&slope, a1)), &x3), &yint), a3);
        Ok(Point::new(x3, y3, int(1)))
    }

    /// `n*P` by double-and-add (`n >= 0`).
    pub fn mul(&self, p: &Point, n: &BigInt) -> FResult<Point> {
        let mut r = Point::infinity();
        if n.is_zero() {
            return Ok(r);
        }
        if n.is_negative() {
            return self.mul(&self.neg(p), &-n);
        }
        let mut n = n.clone();
        let mut p = p.clone();
        while !n.is_zero() {
            if n.is_odd() {
                r = self.add(&r, &p)?;
            }
            n >>= 1;
            p = self.add(&p, &p)?;
        }
        Ok(r)
    }

    /// The order of `P` (`oo` past 12 over `QQ`, by Mazur's theorem, or as
    /// soon as a multiple has non-integral coordinates).
    pub fn order(&self, p: &Point) -> FResult<Order> {
        self.order_checked(p, &mut || true)
    }

    /// [`Curve::order`], calling `keep_going` every 1024 additions and
    /// stopping with [`FieldError::Interrupted`] when it returns false.
    /// Large finite-field order searches must remain interruptible.
    pub fn order_checked(&self, p: &Point, keep_going: &mut dyn FnMut() -> bool) -> FResult<Order> {
        if p.z.is_zero() {
            return Ok(Order::Finite(1));
        }
        if p.y.is_zero() {
            return Ok(Order::Finite(2));
        }
        let f = &self.field;
        let mut q = self.mul(p, &BigInt::from(2))?;
        if q.y == f.neg(&p.y) {
            return Ok(Order::Finite(3));
        }
        let mut i = 2u64;
        while f.is_integral(&q.x) && f.is_integral(&q.y) {
            q = self.add(p, &q)?;
            i += 1;
            if i % 1024 == 0 && !keep_going() {
                return Err(FieldError::Interrupted);
            }
            if self.field == Field::Q && i > 12 {
                return Ok(Order::Infinite);
            }
            if q.z.is_zero() {
                return Ok(Order::Finite(i));
            }
        }
        Ok(Order::Infinite)
    }

    /// The `y` on the curve at the integer `x`, over `GF(p)` (sorted).
    pub fn ys(&self, x: &BigInt) -> FResult<Vec<BigInt>> {
        let f = &self.field;
        let x = f.el(int(x.clone()));
        let b = f.add(&f.mul(&self.a1, &x), &self.a3);
        let c = f.neg(&self.rhs(&x));
        quadratic_congruence(
            &BigInt::one(),
            &b.to_integer(),
            &c.to_integer(),
            &f.characteristic(),
        )
        .map_err(FieldError::Value)
    }

    /// `x**3 + a2*x**2 + a4*x + a6`.
    fn rhs(&self, x: &Elem) -> Elem {
        let f = &self.field;
        f.add(
            &f.add(
                &f.add(&f.cube(x), &f.mul(&self.a2, &f.sq(x))),
                &f.mul(&self.a4, x),
            ),
            &self.a6,
        )
    }

    /// `(a1*x + a3, -(x**3 + a2*x**2 + a4*x + a6))` at `x`: the linear and
    /// constant coefficients of the quadratic in `y` at `x`.
    pub fn y_quadratic(&self, x: &Elem) -> (Elem, Elem) {
        let f = &self.field;
        let x = f.el(x.clone());
        let b = f.add(&f.mul(&self.a1, &x), &self.a3);
        (b, f.neg(&self.rhs(&x)))
    }

    /// Every affine point, over `GF(p)`, in `(x, y)` order.
    pub fn points(&self) -> FResult<Vec<(BigInt, BigInt)>> {
        let p = self.field.characteristic();
        let mut out = vec![];
        let mut i = BigInt::zero();
        while i < p {
            for y in self.ys(&i)? {
                out.push((i.clone(), y));
            }
            i += 1u32;
        }
        Ok(out)
    }

    /// The minimal-form coefficients `(a4, a6, a2)`, or `None` in
    /// characteristic 2 (the curve itself).
    pub fn minimal(&self) -> FResult<Option<(Elem, Elem, Elem)>> {
        let f = &self.field;
        let ch = f.characteristic();
        if ch == BigInt::from(2) {
            return Ok(None);
        }
        if ch == BigInt::from(3) {
            return Ok(Some((
                f.div(&self.b4, &int(2))?,
                f.div(&self.b6, &int(4))?,
                f.div(&self.b2, &int(4))?,
            )));
        }
        let c4 = f.sub(&f.sq(&self.b2), &f.k(24, &self.b4));
        // -b2**3 + 36*b2*b4 - 216*b6
        let c6 = f.sub(
            &f.add(
                &f.neg(&f.cube(&self.b2)),
                &f.mul(&f.k(36, &self.b2), &self.b4),
            ),
            &f.k(216, &self.b6),
        );
        Ok(Some((f.k(-27, &c4), f.k(-54, &c6), int(0))))
    }

    /// The rational torsion points: the identity, the points with `y = 0`,
    /// then for each square divisor `j**2` of the discriminant (in
    /// `divisors(generator=True)` order) the finite-order points at
    /// `y = j` and their negatives.
    pub fn torsion_points(&self) -> FResult<Vec<Point>> {
        if self.field != Field::Q {
            return Err(FieldError::Value(
                "No torsion point for Finite Field.".into(),
            ));
        }
        let at = |j: &Elem| {
            rational_roots(&[
                int(-1),
                -&self.a2,
                &self.a1 * j - &self.a4,
                j * j + &self.a3 * j - &self.a6,
            ])
        };
        let mut pts = vec![Point::infinity()];
        for xx in at(&int(0)) {
            pts.push(Point::new(xx, int(0), int(1)));
        }
        for i in divisors_unsorted(&self.discriminant().abs(), false) {
            let fl = i
                .to_f64()
                .filter(|v| v.is_finite())
                .ok_or(FieldError::Overflow)?;
            let j = num_bigint::BigInt::from_f64(fl.sqrt().trunc()).unwrap_or_default();
            if &j * &j == i {
                let j = int(j);
                for xx in at(&j) {
                    let p = Point::new(xx, j.clone(), int(1));
                    if self.order(&p)? != Order::Infinite {
                        let n = self.neg(&p);
                        pts.push(p);
                        pts.push(n);
                    }
                }
            }
        }
        Ok(pts)
    }
}

/// The distinct rational roots of the polynomial with rational `coeffs`
/// (leading first), ascending.
pub fn rational_roots(coeffs: &[Elem]) -> Vec<Elem> {
    let start = coeffs
        .iter()
        .position(|c| !c.is_zero())
        .unwrap_or(coeffs.len());
    let coeffs = &coeffs[start..];
    if coeffs.len() <= 1 {
        return vec![];
    }
    let den = coeffs.iter().fold(BigInt::one(), |l, c| l.lcm(c.denom()));
    let mut cs: Vec<BigInt> = coeffs
        .iter()
        .map(|c| (c * int(den.clone())).to_integer())
        .collect();
    let mut roots: Vec<Elem> = vec![];
    while cs.last().is_some_and(|c| c.is_zero()) {
        if !roots.contains(&int(0)) {
            roots.push(int(0));
        }
        cs.pop();
    }
    if cs.len() > 1 {
        let lead = cs[0].abs();
        let cst = cs[cs.len() - 1].abs();
        for q in divisors_unsorted(&lead, false) {
            for p in divisors_unsorted(&cst, false) {
                for r in [
                    Elem::new(p.clone(), q.clone()),
                    Elem::new(-p.clone(), q.clone()),
                ] {
                    let v = cs.iter().fold(int(0), |v, c| v * &r + int(c.clone()));
                    if v.is_zero() && !roots.contains(&r) {
                        roots.push(r);
                    }
                }
            }
        }
    }
    roots.sort();
    roots
}

#[cfg(test)]
#[path = "elliptic/tests.rs"]
mod tests;
