//! convert adapter support.

use crate::*;

pub(crate) fn integer_from_py(v: BigInt) -> Integer {
    Integer::from_big(v)
}

/// Convert a Python value to an expression, or `None` if it isn't convertible.
pub(crate) fn convert(obj: &Bound<'_, PyAny>) -> PyResult<Option<Expr>> {
    if let Ok(e) = obj.cast::<PyExpr>() {
        return Ok(Some(operand(e)));
    }
    if let Ok(e) = obj.cast::<expression::Expression>() {
        return Ok(Some(e.get().node(obj.py()).clone()));
    }
    if obj.is_instance_of::<pyo3::types::PyBool>() {
        return Ok(None);
    }
    if obj.is_instance_of::<pyo3::types::PyInt>() {
        if let Some(i) = core::exact_integer(obj)? {
            return Ok(Some(ctx().integer(i)));
        }
        return Ok(Some(
            ctx().integer(integer_from_py(pyint::big_from_py(obj)?)),
        ));
    }
    if obj.is_instance_of::<pyo3::types::PyFloat>() {
        return Ok(Some(ctx().float(obj.extract::<f64>()?)));
    }
    if let Ok(q) = obj.cast::<polys::domains::mpq::Mpq>() {
        // `sympify(PythonMPQ)`: a Rational.
        let q = &q.get().q;
        let e = ctx()
            .rational(
                integer_from_py(q.numer().clone()),
                integer_from_py(q.denom().clone()),
            )
            .map_err(err)?;
        return Ok(Some(e));
    }
    if let Ok(z) = obj.cast::<pyo3::types::PyComplex>() {
        // re + im*I, as sympify(complex) builds it.
        let c = ctx();
        let im = c
            .mul([c.float(z.imag()), c.special(Special::ImaginaryUnit)])
            .map_err(err)?;
        return Ok(Some(c.add([c.float(z.real()), im]).map_err(err)?));
    }
    // `QQ`'s elements, as SymPy's `_sympy_converter[PythonMPQ]`.
    if let Ok(q) = obj.cast::<polys::domains::mpq::Mpq>() {
        let q = &q.get().q;
        let (n, d) = (q.numer().clone(), q.denom().clone());
        let r = ctx().rational(integer_from_py(n), integer_from_py(d));
        return Ok(Some(r.map_err(err)?));
    }
    Ok(None)
}

/// Whether the operand is already an expression in either public view.
pub(crate) fn is_expression(value: &Bound<'_, PyAny>) -> bool {
    value.is_instance_of::<PyExpr>() || value.is_instance_of::<expression::Expression>()
}

/// Read the Python literal types that participate in native numeric key
/// equality; an Expression (including the dialect view) is not a literal.
pub(crate) fn numeric_literal(value: &Bound<'_, PyAny>) -> PyResult<Option<Expr>> {
    use pyo3::sync::PyOnceLock;
    use pyo3::types::{PyBool, PyComplex, PyFloat, PyInt, PyType};

    if value.is_instance_of::<PyBool>() {
        return Ok(None);
    }
    if value.is_instance_of::<PyInt>() || value.is_instance_of::<PyFloat>() {
        return convert(value);
    }
    if let Ok(z) = value.cast::<PyComplex>() {
        let c = ctx();
        let (real, imag) = (z.real(), z.imag());
        if imag == 0.0 {
            return Ok(Some(c.float(real)));
        }
        // No numeric expression key has an infinite imaginary component
        // or a finite nonzero imaginary component beside a real infinity.
        if !real.is_finite() || !imag.is_finite() {
            return Ok(Some(c.special(Special::NaN)));
        }
        return convert(value);
    }
    if is_expression(value) {
        return Ok(None);
    }
    static FRACTION: PyOnceLock<Py<PyType>> = PyOnceLock::new();
    let py = value.py();
    let fraction = FRACTION.get_or_try_init(py, || -> PyResult<_> {
        Ok(py
            .import("fractions")?
            .getattr("Fraction")?
            .cast_into::<PyType>()?
            .unbind())
    })?;
    if value.get_type().is(fraction.bind(py)) {
        let p = integer_from_py(value.getattr("numerator")?.extract()?);
        let q = integer_from_py(value.getattr("denominator")?.extract()?);
        return ctx().rational(p, q).map(Some).map_err(err);
    }
    Ok(None)
}

pub(crate) fn require(obj: &Bound<'_, PyAny>) -> PyResult<Expr> {
    convert(obj)?.ok_or_else(|| {
        PyTypeError::new_err(format!(
            "cannot convert {} to an sympy_bela expression",
            obj.get_type().name().map_or("?".into(), |n| n.to_string())
        ))
    })
}

pub(crate) fn integer_to_py<'py>(py: Python<'py>, i: &Integer) -> PyResult<Bound<'py, PyAny>> {
    // Most symbolic integers fit in a machine word. Avoid allocating a
    // BigInt and exporting its byte representation just to build a PyLong.
    if let Some(value) = i.to_i64() {
        return Ok(value.into_pyobject(py)?.into_any());
    }
    Ok(i.to_big().into_pyobject(py)?.into_any())
}

/// The expression of `obj`, given as an operand or an argument: an object
/// of an instance of a user class becomes its node's object, as SymPy's
/// containers keep the object they are given (see `opaque::crossed`).
#[inline]
pub(crate) fn operand(obj: &Bound<'_, PyExpr>) -> Expr {
    let e = obj.get().inner.clone();
    opaque::crossed(obj.as_any(), &e);
    e
}

pub(crate) fn exprs(values: &Bound<'_, PyAny>) -> PyResult<Vec<Expr>> {
    values.try_iter()?.map(|v| require(&v?)).collect()
}

pub(crate) fn require_all(xs: &[Bound<'_, PyAny>]) -> PyResult<Vec<Expr>> {
    xs.iter().map(|x| require(x)).collect()
}
