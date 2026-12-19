//! Python float semantics the interval code relies on: `//`, `divmod`,
//! `/` and `%f` formatting behave as CPython's, NaNs and errors included.

/// Python's `ZeroDivisionError` with its message.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ZeroDivision(pub &'static str);

impl std::fmt::Display for ZeroDivision {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.0)
    }
}

pub type Result<T> = std::result::Result<T, ZeroDivision>;

/// CPython's `float_divmod(a, b)`.
pub fn divmod(a: f64, b: f64) -> Result<(f64, f64)> {
    if b == 0.0 {
        return Err(ZeroDivision("division by zero"));
    }
    let mut m = a % b;
    let mut div = (a - m) / b;
    if m != 0.0 {
        if (b < 0.0) != (m < 0.0) {
            m += b;
            div -= 1.0;
        }
    } else {
        m = 0.0_f64.copysign(b);
    }
    let floordiv = if div != 0.0 {
        let mut f = div.floor();
        if div - f > 0.5 {
            f += 1.0;
        }
        f
    } else {
        0.0_f64.copysign(a / b)
    };
    Ok((floordiv, m))
}

/// `a // b` for floats.
pub fn floordiv(a: f64, b: f64) -> Result<f64> {
    Ok(divmod(a, b)?.0)
}

/// `a / b` for floats.
pub fn div(a: f64, b: f64) -> Result<f64> {
    if b == 0.0 {
        return Err(ZeroDivision("float division by zero"));
    }
    Ok(a / b)
}

/// `"%f" % x`.
pub fn fmt_f(x: f64) -> String {
    if x.is_nan() {
        "nan".into()
    } else if x.is_infinite() {
        if x > 0.0 { "inf".into() } else { "-inf".into() }
    } else {
        format!("{x:.6}")
    }
}

/// Python's `min`/`max` over a list (the first extreme wins; NaNs stick only
/// in first place).
pub fn py_min(v: &[f64]) -> f64 {
    v[1..].iter().fold(v[0], |m, &x| if x < m { x } else { m })
}

pub fn py_max(v: &[f64]) -> f64 {
    v[1..].iter().fold(v[0], |m, &x| if x > m { x } else { m })
}

/// The C library's inverse hyperbolic functions, which NumPy calls (Rust's
/// own formulas round differently).
pub mod libm {
    unsafe extern "C" {
        #[link_name = "asinh"]
        fn c_asinh(x: f64) -> f64;
        #[link_name = "acosh"]
        fn c_acosh(x: f64) -> f64;
        #[link_name = "atanh"]
        fn c_atanh(x: f64) -> f64;
    }
    pub fn asinh(x: f64) -> f64 {
        // SAFETY: a pure libm function of one double.
        unsafe { c_asinh(x) }
    }
    pub fn acosh(x: f64) -> f64 {
        // SAFETY: a pure libm function of one double.
        unsafe { c_acosh(x) }
    }
    pub fn atanh(x: f64) -> f64 {
        // SAFETY: a pure libm function of one double.
        unsafe { c_atanh(x) }
    }
}
