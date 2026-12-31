//! The numeric side of `Expr`: `round` (ties to even, as SymPy's),
//! `float()`, `complex()`, `int()`, `evalf`'s arguments, and the helpers
//! `_mag` and `_numeric_parts`.

use num_bigint::BigInt;
use pyo3::exceptions::{PyArithmeticError, PyTypeError};
use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::types::{PyFloat, PyInt};

use super::{inherits, s};
use crate::core::classes;
use crate::core::numbers::ratio;
use crate::{PyExpr, evalf_node, require};

fn attr_true(e: &Bound<'_, PyAny>, attr: &Bound<'_, pyo3::types::PyString>) -> PyResult<bool> {
    e.getattr(attr)?.is_truthy()
}

fn pair<'py>(r: Bound<'py, PyAny>) -> PyResult<(Bound<'py, PyAny>, Bound<'py, PyAny>)> {
    r.extract()
}

/// `e.as_real_imag()` for an evaluated number `a + b*I`.
#[pyfunction]
#[pyo3(name = "_numeric_parts")]
pub(crate) fn numeric_parts<'py>(
    e: &Bound<'py, PyAny>,
) -> PyResult<(Bound<'py, PyAny>, Bound<'py, PyAny>)> {
    let py = e.py();
    let value = crate::native::convert::retained_value(e);
    let number = crate::native::convert::retained_value(&classes::number(py)?);
    let result = crate::native::with_ctx(py, |c| {
        bela_native::ops::slim_co2_numeric::numeric_parts(c, &value, &number)
    })?;
    pair(crate::native::value_to_py(py, result, None)?)
}

// `(re, im)` of `h + c*I`, or `(h, 0)` of a real number with `or_real`;
// None for anything else.
// Python docstring: SymPy's (see crate::sympy_docs).
/// The decimal magnitude of a number: `_mag(12) == 2`, `_mag(0.012) ==
/// -1`.
#[pyfunction]
#[pyo3(name = "_mag")]
fn mag<'py>(x: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    let py = x.py();
    let value = crate::native::convert::retained_value(x);
    let resolver = crate::native::convert::retained_value(numeric_resolver(py)?);
    let result = crate::native::with_ctx(py, |c| {
        bela_native::ops::slim_co2_numeric::mag(c, &value, &resolver)
    })?;
    crate::native::value_to_py(py, result, None)
}

/// `float(e)`.
#[pyfunction]
fn to_float(e: &Bound<'_, PyAny>) -> PyResult<f64> {
    let py = e.py();
    if e.is_instance(&classes::number(py)?)? {
        let number = e.cast::<PyExpr>()?.get();
        determined(number)?;
        return number.float_value();
    }
    let result = evalf_default(e)?;
    if attr_true(&result, pyo3::intern!(py, "is_Number"))? {
        if let Ok(number) = result.cast::<PyExpr>() {
            determined(number.get())?;
        }
        return float_of(&result);
    }
    if attr_true(&result, pyo3::intern!(py, "is_number"))?
        && numeric_parts(&result)?.1.is_truthy()?
    {
        return Err(PyTypeError::new_err("Cannot convert complex to float"));
    }
    Err(PyTypeError::new_err("Cannot convert expression to float"))
}

/// An error for a number without digits.
fn determined(e: &PyExpr) -> PyResult<()> {
    match e.inner.as_number() {
        Some(n) if bela_core::numeric::is_undetermined(n) => Err(PyTypeError::new_err(
            "Cannot convert a number without accurate digits",
        )),
        _ => Ok(()),
    }
}

fn float_of(v: &Bound<'_, PyAny>) -> PyResult<f64> {
    v.py().get_type::<PyFloat>().call1((v,))?.extract()
}

/// `complex(e)`.
#[pyfunction]
fn to_complex(e: &Bound<'_, PyAny>) -> PyResult<num_complex::Complex64> {
    let py = e.py();
    if e.is_instance(&classes::number(py)?)? {
        // `as_real_imag()` of `nan` (`S.NaN` or `Float('nan')`) is
        // `(nan, nan)`; of any other number, `(e, 0)`.
        let re = to_float(e)?;
        let im = if re.is_nan() { f64::NAN } else { 0.0 };
        return Ok(num_complex::Complex64::new(re, im));
    }
    let (re, im) = numeric_parts(&evalf_default(e)?)?;
    if let (Ok(original), Ok(re), Ok(im)) =
        (e.cast::<PyExpr>(), re.cast::<PyExpr>(), im.cast::<PyExpr>())
    {
        let resolved = bela_core::numeric::resolve_evalf_components(
            &original.get().inner,
            [&re.get().inner, &im.get().inner],
        )
        .ok_or_else(|| PyTypeError::new_err("Cannot convert an unresolved complex value"))?;
        let [real, imag] = resolved;
        let real = if real.is_zero() {
            0.0
        } else {
            float_of(re.as_any())?
        };
        let imag = if imag.is_zero() {
            0.0
        } else {
            float_of(im.as_any())?
        };
        return Ok(num_complex::Complex64::new(real, imag));
    }
    Ok(num_complex::Complex64::new(float_of(&re)?, float_of(&im)?))
}

/// Python object-protocol transport for engine-owned integer conversion.
struct IntegerHost<'a, 'py>(&'a Bound<'py, PyAny>);

impl<'py> bela_core::integer_conversion::IntegerConversionHost for IntegerHost<'_, 'py> {
    type Value = Bound<'py, PyAny>;
    type Error = PyErr;

    fn input(&self) -> &Self::Value {
        self.0
    }

    fn rational_input(&self) -> PyResult<Option<(BigInt, BigInt)>> {
        if self.0.is_instance(&classes::rational(self.0.py())?)? {
            Ok(ratio(self.0))
        } else {
            Ok(None)
        }
    }

    fn flag(
        &self,
        value: &Self::Value,
        flag: bela_core::integer_conversion::NumericFlag,
    ) -> PyResult<bool> {
        use bela_core::integer_conversion::NumericFlag;
        let py = value.py();
        let name = match flag {
            NumericFlag::Number => pyo3::intern!(py, "is_number"),
            NumericFlag::NumberClass => pyo3::intern!(py, "is_Number"),
            NumericFlag::Comparable => pyo3::intern!(py, "is_comparable"),
            NumericFlag::Integer => pyo3::intern!(py, "is_Integer"),
            NumericFlag::Float => pyo3::intern!(py, "is_Float"),
        };
        attr_true(value, name)
    }

    fn round(&self, digits: i64) -> PyResult<Self::Value> {
        self.0
            .call_method1(pyo3::intern!(self.0.py(), "round"), (digits,))
    }

    fn integer(&self, value: &Self::Value) -> PyResult<BigInt> {
        value.py().get_type::<PyInt>().call1((value,))?.extract()
    }

    fn float_fraction(&self, value: &Self::Value) -> PyResult<(BigInt, BigInt)> {
        let mpf = crate::core::evalf::mpf_of(&value.getattr(pyo3::intern!(value.py(), "_mpf_"))?)?;
        bela_core::bela_mp::mpf::to_rational(&mpf).map_err(crate::mp_err)
    }

    fn is_special(
        &self,
        value: &Self::Value,
        kind: bela_core::integer_conversion::Nonfinite,
    ) -> PyResult<bool> {
        use bela_core::integer_conversion::Nonfinite;
        let name = match kind {
            Nonfinite::Nan => "NaN",
            Nonfinite::PositiveInfinity => "Infinity",
            Nonfinite::NegativeInfinity => "NegativeInfinity",
        };
        let special = s(value.py(), name)?;
        Ok(value.is(&special) || value.eq(&special)?)
    }

    fn display(&self, value: &Self::Value) -> PyResult<String> {
        Ok(value.str()?.to_str()?.to_owned())
    }

    fn compare_integer(
        &self,
        integer: &BigInt,
        relation: bela_core::integer_conversion::IntegerRelation,
    ) -> PyResult<bool> {
        let relation = match relation {
            bela_core::integer_conversion::IntegerRelation::Greater => pyo3::basic::CompareOp::Gt,
            bela_core::integer_conversion::IntegerRelation::Less => pyo3::basic::CompareOp::Lt,
        };
        let integer = integer.clone().into_pyobject(self.0.py())?;
        Ok(self
            .0
            .rich_compare(&integer, relation)?
            .is(&s(self.0.py(), "true")?))
    }

    fn equals_integer(&self, integer: &BigInt) -> PyResult<Option<bool>> {
        let value = self
            .0
            .call_method1(pyo3::intern!(self.0.py(), "equals"), (integer.clone(),))?;
        if value.is_none() {
            Ok(None)
        } else {
            Ok(Some(value.is_truthy()?))
        }
    }

    fn proved_zero(&self) -> bool {
        self.0.cast::<PyExpr>().is_ok_and(|e| {
            bela_core::ext::certified_sign::algebraic_zero(&e.get().inner) == Ok(Some(true))
        })
    }

    fn rounded_toward_zero(&self, positive: bool) -> Option<BigInt> {
        let e = &self.0.cast::<PyExpr>().ok()?.get().inner;
        Some(e.context().rounded_toward_zero(e, positive)?.to_big())
    }

    fn error(&self, error: bela_core::integer_conversion::ConversionError) -> PyErr {
        PyTypeError::new_err(error.message())
    }
}

/// `int(e)`: precision and truncation policy belongs to the engine.
#[pyfunction]
fn to_int<'py>(e: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    Ok(
        bela_core::integer_conversion::integer_from_protocol(&IntegerHost(e))?
            .into_pyobject(e.py())?
            .into_any(),
    )
}

/// `e.evalf(n, subs, ...)` of an object SymPy evaluates through its own
/// `_eval_evalf` (a non-`Basic` object, a control-system object): the
/// shared `evalf`'s host hook. `args` are `n, subs, maxn, chop, strict,
/// quad, verbose`. None when `e` has no `_eval_evalf`.
pub(crate) fn evalf_object<'py>(
    e: &Bound<'py, PyAny>,
    args: &[Bound<'py, PyAny>],
) -> PyResult<Option<Bound<'py, PyAny>>> {
    let py = e.py();
    let value = crate::native::convert::retained_value(e);
    let args = args
        .iter()
        .map(crate::native::convert::retained_value)
        .collect::<Vec<_>>();
    let resolver = crate::native::convert::retained_value(numeric_resolver(py)?);
    crate::native::with_ctx(py, |c| {
        bela_native::ops::slim_co2_numeric::evalf_object(c, &value, &args, &resolver)
    })?
    .map(|v| crate::native::value_to_py(py, v, None))
    .transpose()
}

/// The evaluation of `evalf`, its ArithmeticError raised as
/// PrecisionExhausted.
fn evalf_with<'py>(
    e: &Bound<'py, PyAny>,
    n: i64,
    subs: Option<Vec<(bela_core::Expr, bela_core::Expr)>>,
    maxn: i64,
    chop: Option<f64>,
    strict: bool,
    quad_osc: bool,
) -> PyResult<Bound<'py, PyAny>> {
    let py = e.py();
    let r = evalf_node(&require(e)?, n, subs, maxn, chop, strict, quad_osc)
        .and_then(|r| r.into_pyobject(py));
    match r {
        // Only the native precision marker is translated; ZeroDivisionError
        // and other ArithmeticError subclasses are real numeric exceptions.
        Err(err) if err.get_type(py).is(py.get_type::<PyArithmeticError>()) => {
            let msg = err.value(py).str()?;
            Err(PyErr::from_value(
                classes::precision_exhausted(py)?.call1((msg,))?,
            ))
        }
        r => r,
    }
}

/// `e.evalf()`, natively unless the class has its own `evalf`.
fn evalf_default<'py>(e: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    let name = pyo3::intern!(e.py(), "evalf");
    if e.is_instance_of::<PyExpr>() && inherits(e, name)? {
        return evalf_with(e, 15, None, 100, None, false, false);
    }
    e.call_method0(name)
}

/// `e.is_comparable`: a real number whose value can be computed with
/// significance (`evalf(2)` of its real and imaginary parts).
#[pyfunction]
fn is_comparable(e: &Bound<'_, PyAny>) -> PyResult<bool> {
    let value = bela_core::is_comparable(&require(e)?);
    crate::take_callback_error()?;
    Ok(value)
}

pub(super) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(numeric_parts, m)?)?;
    m.add_function(wrap_pyfunction!(mag, m)?)?;
    m.add_function(wrap_pyfunction!(to_float, m)?)?;
    m.add_function(wrap_pyfunction!(to_complex, m)?)?;
    m.add_function(wrap_pyfunction!(to_int, m)?)?;
    crate::native::add_functions(m, &["N"])?;
    m.add_function(wrap_pyfunction!(is_comparable, m)?)?;
    Ok(())
}

#[pyfunction]
fn numeric_callee<'py>(py: Python<'py>, name: &str) -> PyResult<Bound<'py, PyAny>> {
    match name {
        "abs" => classes::py_abs(py),
        "ceil" => classes::math_ceil(py),
        "log10" => classes::math_log10(py),
        "sympy_log" => classes::log(py),
        "math_log" => classes::math_log(py),
        "Integer" => classes::integer(py),
        "Basic" => classes::basic(py),
        _ => Err(PyTypeError::new_err("unknown numeric callee")),
    }
}
fn numeric_resolver(py: Python<'_>) -> PyResult<&Bound<'_, PyAny>> {
    static CELL: PyOnceLock<Py<PyAny>> = PyOnceLock::new();
    Ok(CELL
        .get_or_try_init(py, || {
            wrap_pyfunction!(numeric_callee, py).map(|f| f.into_any().unbind())
        })?
        .bind(py))
}
