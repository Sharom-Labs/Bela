//! The interval versions of elementary functions (`lib_interval`): each maps
//! a number to a point interval and an interval to an enclosure of its
//! image, flagging arguments partly or wholly outside the domain.

use super::Interval;
use super::float::{Result, divmod, floordiv, libm, py_max, py_min};

/// A function argument: a number or an interval.
#[derive(Clone, Debug)]
pub enum Arg {
    Num(f64),
    Iv(Interval),
}

fn pt(a: f64, b: f64, v: Option<bool>) -> Interval {
    Interval::new2(a, b, v)
}

fn bad(v: Option<bool>) -> Interval {
    Interval::everything(v)
}

/// A function whose number case is a point and whose interval case maps
/// both endpoints, keeping validity (`exp`, `atan`, `sinh`, `tanh`).
pub fn monotone(x: &Arg, mut f: impl FnMut(f64) -> f64) -> Interval {
    match x {
        Arg::Num(v) => pt(f(*v), f(*v), Some(true)),
        Arg::Iv(i) => pt(f(i.start), f(i.end), i.is_valid),
    }
}

/// `Abs(x)`.
pub fn abs(x: &Arg) -> Interval {
    match x {
        Arg::Num(v) => Interval::point(v.abs()),
        Arg::Iv(i) if i.start < 0.0 && i.end > 0.0 => {
            pt(0.0, py_max(&[i.start.abs(), i.end.abs()]), i.is_valid)
        }
        Arg::Iv(i) => pt(i.start.abs(), i.end.abs(), Some(true)),
    }
}

/// `exp` of an interval.
pub fn exp(x: &Interval) -> Interval {
    pt(x.start.exp(), x.end.exp(), x.is_valid)
}

/// `log` (`f = ln`) or `log10` of an interval.
pub fn log_with(x: &Interval, f: fn(f64) -> f64) -> Interval {
    if x.is_valid != Some(true) {
        bad(x.is_valid)
    } else if x.end <= 0.0 {
        bad(Some(false))
    } else if x.start <= 0.0 {
        bad(None)
    } else {
        pt(f(x.start), f(x.end), Some(true))
    }
}

/// `log` (`f = ln`) or `log10`.
pub fn log_like(x: &Arg, f: fn(f64) -> f64) -> Interval {
    match x {
        Arg::Num(v) if *v <= 0.0 => bad(Some(false)),
        Arg::Num(v) => Interval::point(f(*v)),
        Arg::Iv(i) => log_with(i, f),
    }
}

fn sin_iv(x: &Interval) -> Result<Interval> {
    if x.is_valid != Some(true) {
        return Ok(pt(-1.0, 1.0, x.is_valid));
    }
    let q = std::f64::consts::PI / 2.0;
    let na = divmod(x.start, q)?.0;
    let nb = divmod(x.end, q)?.0;
    let (s0, s1) = (x.start.sin(), x.end.sin());
    let mut start = py_min(&[s0, s1]);
    let mut end = py_max(&[s0, s1]);
    if nb - na > 4.0 {
        return Ok(pt(-1.0, 1.0, x.is_valid));
    }
    if na == nb {
        return Ok(pt(start, end, x.is_valid));
    }
    if floordiv(na - 1.0, 4.0)? != floordiv(nb - 1.0, 4.0)? {
        end = 1.0;
    }
    if floordiv(na - 3.0, 4.0)? != floordiv(nb - 3.0, 4.0)? {
        start = -1.0;
    }
    Ok(pt(start, end, Some(true)))
}

fn cos_iv(x: &Interval) -> Result<Interval> {
    if !(x.start.is_finite() && x.end.is_finite()) {
        return Ok(pt(-1.0, 1.0, x.is_valid));
    }
    let q = std::f64::consts::PI / 2.0;
    let na = divmod(x.start, q)?.0;
    let nb = divmod(x.end, q)?.0;
    let (c0, c1) = (x.start.cos(), x.end.cos());
    let mut start = py_min(&[c0, c1]);
    let mut end = py_max(&[c0, c1]);
    if nb - na > 4.0 {
        return Ok(pt(-1.0, 1.0, x.is_valid));
    }
    if na == nb {
        return Ok(pt(start, end, x.is_valid));
    }
    if floordiv(na, 4.0)? != floordiv(nb, 4.0)? {
        end = 1.0;
    }
    if floordiv(na - 2.0, 4.0)? != floordiv(nb - 2.0, 4.0)? {
        start = -1.0;
    }
    Ok(pt(start, end, x.is_valid))
}

/// `sin(x)`.
pub fn sin(x: &Arg) -> Result<Interval> {
    match x {
        Arg::Num(v) => Ok(Interval::point(v.sin())),
        Arg::Iv(i) => sin_iv(i),
    }
}

/// `cos(x)`.
pub fn cos(x: &Arg) -> Result<Interval> {
    match x {
        // The source maps a number through sin here.
        Arg::Num(v) => Ok(Interval::point(v.sin())),
        Arg::Iv(i) => cos_iv(i),
    }
}

/// `sqrt(x)`.
pub fn sqrt(x: &Arg) -> Interval {
    match x {
        Arg::Num(v) if *v > 0.0 => Interval::point(v.sqrt()),
        Arg::Num(_) => bad(Some(false)),
        Arg::Iv(i) if i.end < 0.0 => bad(Some(false)),
        Arg::Iv(i) if i.start < 0.0 => bad(None),
        Arg::Iv(i) => pt(i.start.sqrt(), i.end.sqrt(), i.is_valid),
    }
}

/// `imin(*args)` (`pick = py_min`) or `imax(*args)` (`pick = py_max`).
pub fn extremum(args: &[Arg], pick: fn(&[f64]) -> f64) -> Interval {
    let kept: Vec<&Arg> = args
        .iter()
        .filter(|a| match a {
            Arg::Num(_) => true,
            Arg::Iv(i) => i.is_valid == Some(true),
        })
        .collect();
    if kept.is_empty() {
        let all_false = args
            .iter()
            .all(|a| matches!(a, Arg::Iv(i) if i.is_valid == Some(false)));
        return bad(if all_false { Some(false) } else { None });
    }
    let ends = |f: fn(&Interval) -> f64| -> Vec<f64> {
        kept.iter()
            .map(|a| match a {
                Arg::Num(v) => *v,
                Arg::Iv(i) => f(i),
            })
            .collect()
    };
    pt(pick(&ends(|i| i.start)), pick(&ends(|i| i.end)), Some(true))
}

/// `cosh(x)`.
pub fn cosh(x: &Arg) -> Interval {
    match x {
        Arg::Num(v) => pt(v.cosh(), v.cosh(), Some(true)),
        Arg::Iv(i) if i.start < 0.0 && i.end > 0.0 => {
            pt(1.0, py_max(&[i.start.cosh(), i.end.cosh()]), i.is_valid)
        }
        Arg::Iv(i) => pt(i.start.cosh(), i.end.cosh(), i.is_valid),
    }
}

/// `asin` or `acos`.
pub fn arc(x: &Arg, f: fn(f64) -> f64) -> Interval {
    match x {
        Arg::Num(v) if v.abs() > 1.0 => bad(Some(false)),
        Arg::Num(v) => pt(f(*v), f(*v), Some(true)),
        Arg::Iv(i) if i.is_valid == Some(false) || i.start > 1.0 || i.end < -1.0 => {
            bad(Some(false))
        }
        Arg::Iv(i) if i.start < -1.0 || i.end > 1.0 => bad(None),
        Arg::Iv(i) => pt(f(i.start), f(i.end), i.is_valid),
    }
}

/// `ceil` or `floor`.
pub fn step(x: &Arg, f: fn(f64) -> f64) -> Interval {
    match x {
        Arg::Num(v) => Interval::point(f(*v)),
        Arg::Iv(i) if i.is_valid == Some(false) => bad(Some(false)),
        Arg::Iv(i) => {
            let (s, e) = (f(i.start), f(i.end));
            pt(s, e, if s == e { i.is_valid } else { None })
        }
    }
}

/// `acosh(x)`.
pub fn acosh(x: &Arg) -> Interval {
    match x {
        Arg::Num(v) if *v < 1.0 => bad(Some(false)),
        Arg::Num(v) => Interval::point(libm::acosh(*v)),
        Arg::Iv(i) if i.end < 1.0 => bad(Some(false)),
        Arg::Iv(i) if i.start < 1.0 => bad(None),
        Arg::Iv(i) => pt(libm::acosh(i.start), libm::acosh(i.end), i.is_valid),
    }
}

/// `asinh(x)`.
pub fn asinh(x: &Arg) -> Interval {
    match x {
        Arg::Num(v) => Interval::point(libm::asinh(*v)),
        Arg::Iv(i) => pt(libm::asinh(i.start), libm::asinh(i.end), i.is_valid),
    }
}

/// `atanh(x)`.
pub fn atanh(x: &Arg) -> Interval {
    match x {
        Arg::Num(v) if v.abs() >= 1.0 => bad(Some(false)),
        Arg::Num(v) => Interval::point(libm::atanh(*v)),
        Arg::Iv(i) if i.is_valid == Some(false) || i.start >= 1.0 || i.end <= -1.0 => {
            bad(Some(false))
        }
        Arg::Iv(i) if i.start <= -1.0 || i.end >= 1.0 => bad(None),
        Arg::Iv(i) => pt(libm::atanh(i.start), libm::atanh(i.end), i.is_valid),
    }
}
