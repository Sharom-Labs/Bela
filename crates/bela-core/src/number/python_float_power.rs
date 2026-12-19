//! Builtin float power, separate from symbolic Float/Pow semantics.
//! Special-case order follows CPython 3.14 floatobject.c (PSF-2.0).
use crate::{Error, Result};
use num_complex::Complex64;

pub enum Output {
    Float(f64),
    Complex(Complex64),
}
fn overflow() -> Error {
    // CPython uses PyErr_SetFromErrno(ERANGE), including the platform strerror.
    #[cfg(windows)]
    let message = "Result too large".to_owned();
    #[cfg(not(windows))]
    let message = std::io::Error::from_raw_os_error(34)
        .to_string()
        .trim_end_matches(" (os error 34)")
        .to_owned();
    Error::Overflow(format!(
        "(34, {})",
        crate::display::strings::py_str_repr(&message)
    ))
}
pub fn power(a: f64, b: f64) -> Result<Output> {
    let float = |n| Ok(Output::Float(n));
    if b == 0.0 {
        return float(1.0);
    }
    if a.is_nan() {
        return float(a);
    }
    if b.is_nan() {
        return float(if a == 1.0 { 1.0 } else { b });
    }
    if b.is_infinite() {
        return float(if a.abs() == 1.0 {
            1.0
        } else if (b > 0.0) == (a.abs() > 1.0) {
            f64::INFINITY
        } else {
            0.0
        });
    }
    let odd = b.abs() % 2.0 == 1.0;
    if a.is_infinite() {
        return float(if b > 0.0 {
            if odd { a } else { a.abs() }
        } else if odd {
            0.0_f64.copysign(a)
        } else {
            0.0
        });
    }
    if a == 0.0 {
        if b < 0.0 {
            return Err(Error::ZeroDivision("zero to a negative power".into()));
        }
        return float(if odd { a } else { 0.0 });
    }
    if a < 0.0 && b != b.floor() {
        return super::python_complex_scalar::power(Complex64::new(a, 0.0), Complex64::new(b, 0.0))
            .map(Output::Complex);
    }
    let negative = a < 0.0 && odd;
    if a.abs() == 1.0 {
        return float(if negative { -1.0 } else { 1.0 });
    }
    let magnitude = a.abs().powf(b);
    if magnitude.is_infinite() {
        return Err(overflow());
    }
    float(if negative { -magnitude } else { magnitude })
}

#[cfg(test)]
#[path = "python_float_power/tests.rs"]
mod tests;
