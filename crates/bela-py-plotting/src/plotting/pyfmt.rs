//! Python's float formatting (`"%g"`) and `round(x, n)`, digit for digit.

/// `"%g" % x`: six significant digits, trailing zeros stripped, scientific
/// notation outside `1e-4 <= |x| < 1e6`.
pub(crate) fn fmt_g(x: f64) -> String {
    if x.is_nan() {
        return "nan".into();
    }
    if x.is_infinite() {
        return if x > 0.0 { "inf".into() } else { "-inf".into() };
    }
    if x == 0.0 {
        return if x.is_sign_negative() {
            "-0".into()
        } else {
            "0".into()
        };
    }
    let p = 6usize;
    // The exponent after rounding to p significant digits.
    let sci = format!("{:.*e}", p - 1, x);
    let (mant, exp) = sci.split_once('e').expect("exponent");
    let exp: i32 = exp.parse().expect("exponent value");
    if exp < -4 || exp >= p as i32 {
        let mant = strip(mant);
        let sign = if exp < 0 { '-' } else { '+' };
        format!("{mant}e{sign}{:02}", exp.abs())
    } else {
        let decimals = (p as i32 - 1 - exp).max(0) as usize;
        strip(&format!("{x:.decimals$}")).to_owned()
    }
}

fn strip(s: &str) -> &str {
    if s.contains('.') {
        s.trim_end_matches('0').trim_end_matches('.')
    } else {
        s
    }
}

/// Python's `round(x, ndigits)` for a float: correctly rounded, ties to
/// even on the exact binary value.
pub(crate) fn py_round(x: f64, ndigits: i64) -> f64 {
    if !x.is_finite() || x == 0.0 {
        return x;
    }
    if ndigits >= 0 {
        if ndigits > 330 {
            return x;
        }
        return format!("{x:.*}", ndigits as usize).parse().unwrap_or(x);
    }
    // Negative ndigits: round to a multiple of 10**-ndigits.
    let k = (-ndigits) as i32;
    let mag = x.abs().log10().floor() as i32;
    let sig = mag + 1 - k;
    if sig > 0 {
        let s = format!("{:.*e}", (sig - 1) as usize, x);
        return s.parse().unwrap_or(x);
    }
    let unit = 10f64.powi(k);
    let r = if sig == 0 && x.abs() > unit / 2.0 {
        unit
    } else {
        0.0
    };
    r.copysign(x)
}
