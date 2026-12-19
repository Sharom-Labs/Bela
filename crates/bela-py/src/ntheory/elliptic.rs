//! `sympy.ntheory.elliptic_curve`: the curve arithmetic behind the
//! `EllipticCurve` / `EllipticCurvePoint` shells. Field elements cross as
//! `(numerator, denominator)` pairs; a division the Python domain element
//! would refuse comes back as `ZeroDivisionError` carrying the dividend
//! pair (the shell re-raises it with `Fraction`'s own message) or as
//! `ValueError`.

use crate::pyint::{Int, Ints};
use num_bigint::BigInt;
use num_traits::Zero as _;
use pyo3::exceptions::{PyOverflowError, PyValueError, PyZeroDivisionError};
use pyo3::prelude::*;
use bela_ntheory::elliptic::{Curve, Elem, Field, FieldError, Point};

use super::with_factor_cache;

type Q = (Int, Int);
type Pt = (Q, Q, Q);

fn el(q: Q) -> PyResult<Elem> {
    if q.1.is_zero() {
        return Err(PyZeroDivisionError::new_err("zero denominator"));
    }
    Ok(Elem::new(q.0.0, q.1.0))
}

fn out(e: &Elem) -> Q {
    (Int(e.numer().clone()), Int(e.denom().clone()))
}

fn pt_out(p: &Point) -> Pt {
    (out(&p.x), out(&p.y), out(&p.z))
}

fn err(e: FieldError) -> PyErr {
    match e {
        FieldError::ZeroDivision(a) => PyZeroDivisionError::new_err(out(&a)),
        FieldError::NotInvertible => {
            PyValueError::new_err("base is not invertible for the given modulus")
        }
        FieldError::Value(m) => PyValueError::new_err(m),
        FieldError::Overflow => PyOverflowError::new_err("int too large to convert to float"),
        FieldError::Interrupted => crate::host_attach(|py| {
            py.check_signals()
                .err()
                .unwrap_or_else(|| pyo3::exceptions::PyKeyboardInterrupt::new_err(()))
        }),
    }
}

#[pyclass(name = "EllipticCurveCore", module = "sympy_bela._sympy_bela", frozen)]
struct PyCurve(Curve);

impl PyCurve {
    fn pt(&self, p: Pt) -> PyResult<Point> {
        let f = &self.0.field;
        Ok(Point::new(f.el(el(p.0)?), f.el(el(p.1)?), f.el(el(p.2)?)))
    }
}

#[pymethods]
impl PyCurve {
    /// The curve `(a1, a2, a3, a4, a6)` over `QQ` (`modulus == 0`) or
    /// `GF(modulus)`.
    #[new]
    fn new(a1: Q, a2: Q, a3: Q, a4: Q, a6: Q, modulus: Int) -> PyResult<Self> {
        Ok(PyCurve(Curve::new(
            Field::new(&modulus),
            el(a1)?,
            el(a2)?,
            el(a3)?,
            el(a4)?,
            el(a6)?,
        )))
    }

    /// `(a1, a2, a3, a4, a6)` as field elements.
    fn coefficients(&self) -> (Q, Q, Q, Q, Q) {
        let c = &self.0;
        (out(&c.a1), out(&c.a2), out(&c.a3), out(&c.a4), out(&c.a6))
    }

    /// The field element of a rational (reduced over `GF(p)`).
    fn element(&self, x: Q) -> PyResult<Q> {
        Ok(out(&self.0.field.el(el(x)?)))
    }

    fn characteristic(&self) -> Ints<BigInt> {
        Ints(self.0.field.characteristic())
    }

    fn discriminant(&self) -> Ints<BigInt> {
        Ints(self.0.discriminant())
    }

    fn j_invariant(&self) -> PyResult<Q> {
        self.0.j_invariant().map(|e| out(&e)).map_err(err)
    }

    fn contains(&self, p: Pt) -> PyResult<bool> {
        let p = self.pt(p)?;
        Ok(self.0.contains(&p.x, &p.y, &p.z))
    }

    fn add(&self, p: Pt, q: Pt) -> PyResult<Pt> {
        let (p, q) = (self.pt(p)?, self.pt(q)?);
        self.0.add(&p, &q).map(|r| pt_out(&r)).map_err(err)
    }

    fn neg(&self, p: Pt) -> PyResult<Pt> {
        Ok(pt_out(&self.0.neg(&self.pt(p)?)))
    }

    fn mul(&self, p: Pt, n: Int) -> PyResult<Pt> {
        let p = self.pt(p)?;
        self.0.mul(&p, &n).map(|r| pt_out(&r)).map_err(err)
    }

    fn ys(&self, x: Int) -> PyResult<Ints<Vec<BigInt>>> {
        self.0.ys(&x).map_err(err).map(Ints)
    }

    fn y_quadratic(&self, x: Q) -> PyResult<(Q, Q)> {
        let (b, c) = self.0.y_quadratic(&el(x)?);
        Ok((out(&b), out(&c)))
    }

    fn points(&self) -> PyResult<Ints<Vec<(BigInt, BigInt)>>> {
        self.0.points().map_err(err).map(Ints)
    }

    /// `(a4, a6, a2)` of the minimal form, or `None` (characteristic 2).
    fn minimal(&self) -> PyResult<Option<(Q, Q, Q)>> {
        Ok(self
            .0
            .minimal()
            .map_err(err)?
            .map(|(a, b, c)| (out(&a), out(&b), out(&c))))
    }

    fn torsion_points(&self, py: Python<'_>) -> PyResult<Vec<Pt>> {
        let pts = py
            .detach(|| with_factor_cache(|| self.0.torsion_points()))
            .map_err(err)?;
        Ok(pts.iter().map(pt_out).collect())
    }
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<PyCurve>()
}
