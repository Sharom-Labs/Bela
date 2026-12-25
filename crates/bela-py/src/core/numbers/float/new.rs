//! Python numeric protocols and allocation-preserving Float codecs.
use crate::attr::AttrExt as _;
use bela_core::Special;
use bela_native::ops::slim_co1_float::{
    self as native, FloatClass, Literal, Prec, StringPrecision,
};
use num_bigint::BigInt;
use pyo3::types::{PyBool, PyFloat, PyInt, PyString, PyTuple};

use super::super::*;
use crate::core::sympify::sympify_value;
use crate::ctx;

/// `Float(num, dps=None, precision=None)`.
#[pyfunction]
#[pyo3(signature = (_cls, num, dps=None, precision=None))]
pub(crate) fn float_new<'py>(
    _cls: &Bound<'py, PyAny>,
    num: &Bound<'py, PyAny>,
    dps: Option<Bound<'py, PyAny>>,
    precision: Option<Bound<'py, PyAny>>,
) -> PyResult<Bound<'py, PyAny>> {
    float_from(num, dps, precision)
}

fn precision_arg(v: Option<Bound<'_, PyAny>>) -> PyResult<Prec> {
    let Some(v) = v.filter(|v| !v.is_none()) else {
        return Ok(Prec::None);
    };
    if let Ok(s) = v.cast::<PyString>()
        && s.to_str()?.is_empty()
    {
        return Ok(Prec::Null);
    }
    Ok(Prec::Value(
        v.py().get_type::<PyInt>().call1((v,))?.extract()?,
    ))
}

enum FloatArg<'py> {
    F64(f64),
    Str(String),
    Other(Bound<'py, PyAny>),
}

pub(crate) fn float_from<'py>(
    num: &Bound<'py, PyAny>,
    dps: Option<Bound<'py, PyAny>>,
    precision: Option<Bound<'py, PyAny>>,
) -> PyResult<Bound<'py, PyAny>> {
    let py = num.py();
    let dps = precision_arg(dps)?;
    let mut precision = precision_arg(precision)?;
    if dps == Prec::None && precision == Prec::None {
        if num.is_exact_instance_of::<PyFloat>() {
            let v: f64 = num.extract()?;
            if v.is_finite() {
                return if v == 0.0 {
                    float_str(py, "0", 53)
                } else {
                    float_f64(py, v, 53)
                };
            }
        }
        if num.is_exact_instance_of::<PyInt>() {
            let v: BigInt = num.extract()?;
            let precision = native::integer_default_precision(&v);
            return float_str(py, &v.to_string(), precision);
        }
    }
    native::validate_precision(dps, precision).map_err(crate::err)?;
    let mut arg = FloatArg::Other(num.clone());
    if let Ok(s) = num.cast::<PyString>() {
        arg = match native::normalize_literal(s.to_str()?).map_err(crate::err)? {
            Literal::Text(t) => FloatArg::Str(t),
            Literal::Special(s) => return obj(py, ctx().special(s)),
        };
    } else if num.is_instance_of::<PyFloat>() {
        let v: f64 = num.extract()?;
        arg = match native::classify_float(v) {
            FloatClass::Zero => FloatArg::Str("0".into()),
            FloatClass::Special(s) => return obj(py, ctx().special(s)),
            FloatClass::Finite if is_numpy(num)? => FloatArg::Other(convert_numpy_float(num)?),
            FloatClass::Finite => FloatArg::F64(v),
        };
    } else if (num.is_instance_of::<PyInt>() && !num.is_instance_of::<PyBool>())
        || integer_value(num).is_some()
    {
        arg = FloatArg::Str(num.str()?.to_string());
    } else if is_special(num, Special::Infinity)
        || is_special(num, Special::NegativeInfinity)
        || is_special(num, Special::NaN)
    {
        return Ok(num.clone());
    } else if is_numpy(num)? {
        arg = FloatArg::Other(convert_numpy_float(num)?);
    } else if num.has_attr("_mpf_")? && !num.is_instance(&basic_cls(py)?)? {
        if precision == Prec::None && dps == Prec::None {
            precision = Prec::Value(num.getattr("context")?.getattr("prec")?.extract()?);
        }
        arg = FloatArg::Other(num.getattr("_mpf_")?);
    }
    let precision = match native::string_precision(dps, precision) {
        StringPrecision::Fixed(p) => p,
        mode => {
            let automatic = matches!(mode, StringPrecision::Automatic);
            match &arg {
                FloatArg::Str(s) => {
                    if let Some((mpf, prec)) =
                        bela_core::number::decimal::infer_decimal_float(s, automatic)
                            .map_err(crate::err)?
                    {
                        return obj(py, ctx().float_mpf(mpf, prec, false));
                    }
                    if automatic {
                        return Err(crate::err(native::decimal_unrecognized(s)));
                    }
                }
                _ if automatic => return Err(crate::err(native::null_precision_error())),
                FloatArg::Other(o) if float_mpf(o).is_some() => return Ok(o.clone()),
                _ => {}
            }
            native::default_precision()
        }
    };
    match arg {
        FloatArg::F64(v) => float_f64(py, v, precision),
        FloatArg::Str(s) => float_str(py, &s.replace('_', ""), precision),
        FloatArg::Other(o) => float_other(&o, precision),
    }
}

fn float_other<'py>(num: &Bound<'py, PyAny>, precision: i64) -> PyResult<Bound<'py, PyAny>> {
    let py = num.py();
    if num.is_instance_of::<PyFloat>() {
        return float_f64(py, num.extract()?, precision);
    }
    let decimal = py.import("decimal")?.getattr("Decimal")?;
    if num.is_instance(&decimal)? {
        if num.call_method0("is_finite")?.is_truthy()? {
            return float_str(py, &num.str()?.to_string(), precision);
        }
        if num.call_method0("is_nan")?.is_truthy()? {
            return special(py, "nan");
        }
        if num.call_method0("is_infinite")?.is_truthy()? {
            return special(py, if num.gt(0)? { "oo" } else { "-oo" });
        }
        return Err(crate::err(native::decimal_unexpected(num.str()?)));
    }
    if let Ok(t) = num.cast::<PyTuple>()
        && (t.len() == 3 || t.len() == 4)
    {
        let man = t.get_item(1)?;
        if let Ok(hex) = man.cast::<PyString>() {
            let man = native::hex_mantissa(hex.to_str()?).map_err(crate::err)?;
            let (sign, _, exp, bc): (
                Bound<'py, PyAny>,
                Bound<'py, PyAny>,
                Bound<'py, PyAny>,
                Bound<'py, PyAny>,
            ) = t.extract()?;
            let mpf = PyTuple::new(py, [sign, man.into_pyobject(py)?.into_any(), exp, bc])?;
            return float_tuple(&mpf, precision, false);
        }
        if t.len() == 4 {
            return float_tuple(t, precision, true);
        }
        let well_formed = t.iter().all(|i| i.is_exact_instance_of::<PyInt>())
            && native::mpf_sign(&t.get_item(0)?.extract()?)
            && native::mpf_mantissa(&t.get_item(1)?.extract()?);
        if !well_formed {
            return Err(crate::err(native::malformed_mpf(t.repr()?)));
        }
        let m: BigInt = t.get_item(1)?.extract()?;
        let mpf = PyTuple::new(
            py,
            [
                t.get_item(0)?,
                t.get_item(1)?,
                t.get_item(2)?,
                native::mantissa_bits(&m).into_pyobject(py)?.into_any(),
            ],
        )?;
        return float_tuple(&mpf, precision, true);
    }
    if num.is_instance(&basic_cls(py)?)? {
        let mpf = num.call_method1("_as_mpf_val", (precision,))?;
        if !mpf.is_none() {
            return float_tuple(&mpf, precision, false);
        }
        return Err(crate::err(native::cannot_mpf(num.repr()?)));
    }
    let precision_obj = Some(precision.into_pyobject(py)?.into_any());
    if num.is_instance(&py.import("fractions")?.getattr("Fraction")?)? {
        let p = num.getattr("numerator")?.extract()?;
        let q = num.getattr("denominator")?.extract()?;
        return float_from(&rational_obj(py, p, q)?, None, precision_obj);
    }
    float_from(&num.str()?.into_any(), None, precision_obj)
}

pub(crate) fn float_f64(py: Python<'_>, v: f64, prec: i64) -> PyResult<Bound<'_, PyAny>> {
    crate::_float_from_f64(v, prec).into_pyobject(py)
}
pub(crate) fn float_str<'py>(py: Python<'py>, s: &str, prec: i64) -> PyResult<Bound<'py, PyAny>> {
    crate::_float_from_str(s, prec)?.into_pyobject(py)
}

fn is_numpy(a: &Bound<'_, PyAny>) -> PyResult<bool> {
    Ok(a.get_type()
        .getattr("__module__")?
        .extract::<String>()
        .is_ok_and(|m| m == "numpy"))
}

fn convert_numpy_float<'py>(a: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    let py = a.py();
    let np = py.import("numpy")?;
    if !a.is_instance(&np.getattr("floating")?)? {
        return sympify_value(&a.call_method0("item")?);
    }
    let prec = native::numpy_precision(
        np.call_method1("finfo", (a,))?
            .getattr("nmant")?
            .extract()?,
    );
    if np.call_method1("isposinf", (a,))?.is_truthy()? {
        return special(py, "oo");
    }
    if np.call_method1("isneginf", (a,))?.is_truthy()? {
        return special(py, "-oo");
    }
    if np.call_method1("isnan", (a,))?.is_truthy()? {
        return special(py, "nan");
    }
    let (p, q): (BigInt, BigInt) = a.call_method0("as_integer_ratio")?.extract()?;
    float_from(
        &rational_obj(py, p, q)?,
        None,
        Some(prec.into_pyobject(py)?.into_any()),
    )
}

/// A Float of precision `precision` from an mpf tuple `(sign, man, exp,
/// bc)`, or `nan`, `oo` or `-oo` for mpmath's encodings of them. With
/// `zero`, a zero mantissa makes a Float zero.
#[pyfunction]
#[pyo3(name = "_float_tuple")]
pub(crate) fn float_tuple<'py>(
    mpf: &Bound<'py, PyAny>,
    precision: i64,
    zero: bool,
) -> PyResult<Bound<'py, PyAny>> {
    let py = mpf.py();
    let int = py.get_type::<PyInt>();
    let (sign, man, exp, bc): (
        Bound<'py, PyAny>,
        Bound<'py, PyAny>,
        Bound<'py, PyAny>,
        Bound<'py, PyAny>,
    ) = mpf.extract()?;
    let man: BigInt = int.call1((man,))?.extract()?;
    let bc: i64 = int.call1((bc,))?.extract()?;
    if let Some(s) = bela_native::ops::slim_co1_numbers::float_tuple_special(&man, bc) {
        return obj(py, ctx().special(s));
    }
    let sign: u8 = int.call1((sign,))?.extract()?;
    let exp: BigInt = int.call1((exp,))?.extract()?;
    obj(
        py,
        bela_native::ops::slim_co1_numbers::float_tuple(
            ctx(),
            (sign, man, exp, bc),
            precision,
            zero,
        ),
    )
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(float_new, m)?)?;
    m.add_function(wrap_pyfunction!(float_tuple, m)?)?;
    Ok(())
}
