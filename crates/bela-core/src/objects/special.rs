//! Double-precision values of the gamma family (`gamma`, `loggamma`,
//! `polygamma`, `zeta`, the factorials and `binomial`), for the fast `f64`
//! and `Complex64` evaluators. These are approximations (about 14 digits);
//! the exact, mpmath-identical values come from `evalf`.

use num_complex::Complex64;
use std::f64::consts::PI;

const LANCZOS_G: f64 = 7.0;
const LANCZOS: [f64; 9] = [
    0.999_999_999_999_809_9,
    676.520_368_121_885_1,
    -1_259.139_216_722_402_8,
    771.323_428_777_653_1,
    -176.615_029_162_140_6,
    12.507_343_278_686_905,
    -0.138_571_095_265_720_12,
    9.984_369_578_019_572e-6,
    1.505_632_735_149_311_6e-7,
];

/// `B_2k` for k = 1..
const BERN: [f64; 10] = [
    1.0 / 6.0,
    -1.0 / 30.0,
    1.0 / 42.0,
    -1.0 / 30.0,
    5.0 / 66.0,
    -691.0 / 2730.0,
    7.0 / 6.0,
    -3617.0 / 510.0,
    43867.0 / 798.0,
    -174611.0 / 330.0,
];

fn c(re: f64) -> Complex64 {
    Complex64::new(re, 0.0)
}

fn is_nonpositive_integer(z: Complex64) -> bool {
    z.im == 0.0 && z.re <= 0.0 && z.re.fract() == 0.0
}

/// The gamma function; `None` at the poles.
pub fn gamma(z: Complex64) -> Option<Complex64> {
    if is_nonpositive_integer(z) {
        return None;
    }
    if z.im == 0.0 && z.re.fract() == 0.0 && z.re <= 171.0 {
        let mut r = 1.0;
        let mut k = 2.0;
        while k < z.re {
            r *= k;
            k += 1.0;
        }
        return Some(c(r));
    }
    if z.re < 0.5 {
        // reflection: pi / (sin(pi z) gamma(1 - z))
        let s = (z * PI).sin();
        return Some(c(PI) / (s * gamma(c(1.0) - z)?));
    }
    if z.im == 0.0 && z.re > 171.7 {
        return Some(c(f64::INFINITY));
    }
    let z = z - 1.0;
    let mut x = c(LANCZOS[0]);
    for (i, &v) in LANCZOS.iter().enumerate().skip(1) {
        x += v / (z + i as f64);
    }
    let t = z + LANCZOS_G + 0.5;
    Some((2.0 * PI).sqrt() * t.powc(z + 0.5) * (-t).exp() * x)
}

/// The principal branch of the log-gamma function.
pub fn loggamma(z: Complex64) -> Option<Complex64> {
    if is_nonpositive_integer(z) {
        return None;
    }
    if z.im == 0.0 && z.re > 0.0 {
        return Some(c(lgamma_pos(z.re)));
    }
    // logGamma(z) = logGamma(z + n) - sum(log(z + k))
    let mut shift = c(0.0);
    let mut w = z;
    while w.norm() < 15.0 || w.re < 15.0 {
        shift += w.ln();
        w += 1.0;
    }
    Some(stirling_lgamma(w) - shift)
}

fn stirling_lgamma(w: Complex64) -> Complex64 {
    let mut s = (w - 0.5) * w.ln() - w + 0.5 * (2.0 * PI).ln();
    let w2 = w * w;
    let mut p = w;
    for (k, b) in BERN.iter().enumerate().take(8) {
        let k = (k + 1) as f64;
        s += b / (2.0 * k * (2.0 * k - 1.0) * p);
        p *= w2;
    }
    s
}

fn lgamma_pos(x: f64) -> f64 {
    if x < 15.0 {
        let mut shift = 0.0;
        let mut w = x;
        while w < 15.0 {
            shift += w.ln();
            w += 1.0;
        }
        return stirling_lgamma(c(w)).re - shift;
    }
    stirling_lgamma(c(x)).re
}

/// The polygamma function `psi^(n)(z)` for an integer `n >= 0`.
pub fn polygamma(n: u32, z: Complex64) -> Option<Complex64> {
    if is_nonpositive_integer(z) {
        return None;
    }
    if z.re < 0.5 && n == 0 {
        // psi(1 - z) - pi*cot(pi*z)
        let t = (z * PI).tan();
        return Some(polygamma(0, c(1.0) - z)? - PI / t);
    }
    let nf = n as f64;
    let fact = |m: u32| (1..=m).fold(1.0, |a, k| a * k as f64);
    let mut s = c(0.0);
    let mut w = z;
    let mut guard = 0;
    while (w.norm() < 20.0 + nf || w.re < 10.0) && guard < 100_000 {
        s += if n == 0 {
            -w.inv()
        } else {
            w.powi(-(n as i32) - 1) * fact(n)
        };
        w += 1.0;
        guard += 1;
    }
    let tail = if n == 0 {
        let mut t = w.ln() - 0.5 / w;
        let w2 = w * w;
        let mut p = w2;
        for (k, b) in BERN.iter().enumerate() {
            let k = (k + 1) as f64;
            t -= b / (2.0 * k * p);
            p *= w2;
        }
        t
    } else {
        // (n-1)!/w^n + n!/(2 w^(n+1)) + sum B_2k (2k+n-1)!/((2k)! w^(2k+n))
        let mut t = fact(n - 1) / w.powi(n as i32) + fact(n) / (2.0 * w.powi(n as i32 + 1));
        for (k, b) in BERN.iter().enumerate() {
            let k2 = 2 * (k as u32 + 1);
            t += b * fact(k2 + n - 1) / fact(k2) / w.powi((k2 + n) as i32);
        }
        if n % 2 == 0 { -t } else { t }
    };
    // psi^(n)(z) = psi^(n)(w) + (-1)^(n+1) * s
    Some(if n % 2 == 0 && n > 0 {
        tail - s
    } else {
        s + tail
    })
}

/// The Hurwitz zeta function `zeta(s, a)` for real `s != 1` and `a > 0`.
pub fn zeta(s: f64, a: f64) -> Option<f64> {
    if s == 1.0 || a <= 0.0 {
        return None;
    }
    if s < 0.5 && a == 1.0 {
        // reflection
        let t = 1.0 - s;
        let g = gamma(c(t))?.re;
        return Some(2.0f64.powf(s) * PI.powf(s - 1.0) * (PI * s / 2.0).sin() * g * zeta(t, 1.0)?);
    }
    if s < 0.5 {
        return None;
    }
    // Euler-Maclaurin with N terms
    let n = 20usize;
    let mut sum = 0.0;
    for k in 0..n {
        sum += (a + k as f64).powf(-s);
    }
    let x = a + n as f64;
    sum += x.powf(1.0 - s) / (s - 1.0) + 0.5 * x.powf(-s);
    let mut fac = s;
    let mut p = x.powf(-s - 1.0);
    for (k, b) in BERN.iter().enumerate() {
        let k2 = 2.0 * (k as f64 + 1.0);
        sum += b / fac_f(k2) * fac * p;
        fac *= (s + k2 - 1.0) * (s + k2);
        p /= x * x;
    }
    Some(sum)
}

fn fac_f(n: f64) -> f64 {
    let mut r = 1.0;
    let mut k = 2.0;
    while k <= n {
        r *= k;
        k += 1.0;
    }
    r
}

/// `gamma(a) / gamma(b)` for `rf`, `ff` and `binomial`: zero at a pole
/// of the denominator, `None` at a pole of the numerator.
fn gamma_ratio(a: Complex64, b: Complex64) -> Option<Complex64> {
    if is_nonpositive_integer(b) && !is_nonpositive_integer(a) {
        return Some(c(0.0));
    }
    Some(gamma(a)? / gamma(b)?)
}

/// The value of one of the gamma-family functions, by name.
pub fn value(f: crate::expr::Func, a: &[Complex64]) -> Option<Complex64> {
    use crate::expr::Func;
    let one = c(1.0);
    Some(match f {
        Func::Gamma => gamma(a[0])?,
        Func::LogGamma => loggamma(a[0])?,
        Func::Factorial => gamma(a[0] + one)?,
        Func::Factorial2 => {
            let x = a[0];
            let cp = (x * PI).cos();
            c(2.0).powc(x / 2.0) * c(PI / 2.0).powc((cp - 1.0) / 4.0) * gamma(x / 2.0 + one)?
        }
        Func::Binomial => {
            let (n, k) = (a[0], a[1]);
            let nk = n - k + one;
            let r = gamma_ratio(n + one, k + one)?;
            if is_nonpositive_integer(nk) {
                if is_nonpositive_integer(n + one) {
                    return None;
                }
                return Some(c(0.0));
            }
            r / gamma(nk)?
        }
        Func::RisingFactorial => gamma_ratio(a[0] + a[1], a[0])?,
        Func::FallingFactorial => gamma_ratio(a[0] + one, a[0] - a[1] + one)?,
        Func::Polygamma => {
            let n = a[0];
            if n.im != 0.0 || n.re < 0.0 || n.re.fract() != 0.0 || n.re > 60.0 {
                return None;
            }
            polygamma(n.re as u32, a[1])?
        }
        Func::Beta => {
            let (x, y) = (a[0], a.get(1).copied().unwrap_or(a[0]));
            gamma(x)? * gamma(y)? / gamma(x + y)?
        }
        Func::Catalan => {
            let n = a[0];
            c(4.0).powc(n) * gamma(n + 0.5)? / (PI.sqrt() * gamma(n + 2.0)?)
        }
        Func::Zeta => {
            let s = a[0];
            let q = a.get(1).copied().unwrap_or(one);
            if s.im != 0.0 || q.im != 0.0 {
                return None;
            }
            c(zeta(s.re, q.re)?)
        }
        f if f.is_orthopoly() => return orthopoly_value(f, a),
        _ => return None,
    })
}

/// An integer degree, from a real integer-valued argument.
fn degree(z: Complex64) -> Option<i64> {
    if z.im != 0.0 || z.re.fract() != 0.0 || z.re.abs() > 1e6 {
        return None;
    }
    Some(z.re as i64)
}

/// `c0, c1` and the recurrence `p_k = step(k, p_{k-1}, p_{k-2})` up to `n`.
fn recur(
    n: i64,
    c0: Complex64,
    c1: Complex64,
    step: impl Fn(f64, Complex64, Complex64) -> Complex64,
) -> Complex64 {
    if n == 0 {
        return c0;
    }
    let (mut p2, mut p1) = (c0, c1);
    for k in 2..=n {
        let p = step(k as f64, p1, p2);
        p2 = p1;
        p1 = p;
    }
    p1
}

/// The coefficients of the Legendre polynomial `P_n`, lowest degree first.
fn legendre_coeffs(n: usize) -> Vec<f64> {
    let (mut p2, mut p1) = (vec![1.0], vec![0.0, 1.0]);
    if n == 0 {
        return p2;
    }
    for k in 2..=n {
        let kf = k as f64;
        let mut p = vec![0.0; k + 1];
        for (i, v) in p1.iter().enumerate() {
            p[i + 1] += (2.0 * kf - 1.0) / kf * v;
        }
        for (i, v) in p2.iter().enumerate() {
            p[i] -= (kf - 1.0) / kf * v;
        }
        p2 = std::mem::replace(&mut p1, p);
    }
    p1
}

fn factorial_f64(n: i64) -> f64 {
    (1..=n).map(|k| k as f64).product()
}

/// Double-precision values of the orthogonal polynomials of
/// `sympy/functions/special/polynomials.py` at an integer degree (`None`
/// where SymPy leaves the function unevaluated).
pub fn orthopoly_value(f: crate::expr::Func, a: &[Complex64]) -> Option<Complex64> {
    use crate::expr::Func;
    let one = c(1.0);
    let two = c(2.0);
    let x = *a.last()?;
    Some(match f {
        Func::ChebyshevT => {
            let n = degree(a[0])?.abs();
            recur(n, one, x, |_, p1, p2| two * x * p1 - p2)
        }
        Func::ChebyshevU => {
            let n = degree(a[0])?;
            let u = |n: i64| recur(n, one, two * x, |_, p1, p2| two * x * p1 - p2);
            match n {
                -1 => c(0.0),
                n if n < -1 => -u(-n - 2),
                n => u(n),
            }
        }
        Func::Legendre => {
            let mut n = degree(a[0])?;
            if n < 0 {
                n = -n - 1;
            }
            recur(n, one, x, |k, p1, p2| {
                ((2.0 * k - 1.0) * x * p1 - (k - 1.0) * p2) / k
            })
        }
        Func::Hermite | Func::HermiteProb => {
            let n = degree(a[0])?;
            if n < 0 {
                return None;
            }
            if f == Func::Hermite {
                recur(n, one, two * x, |k, p1, p2| {
                    two * x * p1 - 2.0 * (k - 1.0) * p2
                })
            } else {
                recur(n, one, x, |k, p1, p2| x * p1 - (k - 1.0) * p2)
            }
        }
        Func::Laguerre | Func::AssocLaguerre => {
            let n = degree(a[0])?;
            let al = if f == Func::AssocLaguerre {
                a[1]
            } else {
                c(0.0)
            };
            let lag = |n: i64, x: Complex64| {
                recur(n, one, one + al - x, |k, p1, p2| {
                    ((2.0 * k - 1.0 + al - x) * p1 - (k - 1.0 + al) * p2) / k
                })
            };
            if n < 0 {
                if f == Func::AssocLaguerre {
                    return None;
                }
                x.exp() * lag(-n - 1, -x)
            } else {
                lag(n, x)
            }
        }
        Func::Gegenbauer => {
            let n = degree(a[0])?;
            let al = a[1];
            if n < 0 {
                return Some(c(0.0));
            }
            recur(n, one, two * al * x, |k, p1, p2| {
                (two * x * (k + al - 1.0) * p1 - (k + two * al - 2.0) * p2) / k
            })
        }
        Func::Jacobi => {
            let n = degree(a[0])?;
            if n < 0 {
                return None;
            }
            let (p, q) = (a[1], a[2]);
            let ab = p + q;
            let p1 = (ab / 2.0 + 1.0) * x + (p - q) / 2.0;
            recur(n, one, p1, |i, m1, m2| {
                let den = i * (ab + i) * (ab + 2.0 * i - 2.0);
                let s = ab + 2.0 * i;
                let f0 = (s - 1.0) * (p * p - q * q) / (2.0 * den);
                let f1 = (s - 1.0) * (s - 2.0) * s / (2.0 * den);
                let f2 = (p + i - 1.0) * (q + i - 1.0) * s / den;
                (f0 + f1 * x) * m1 - f2 * m2
            })
        }
        Func::AssocLegendre => {
            let n = degree(a[0])?;
            let m = degree(a[1])?;
            if n < 0 || m.abs() > n {
                return None;
            }
            let ma = m.unsigned_abs() as usize;
            let mut cs = legendre_coeffs(n as usize);
            for _ in 0..ma {
                cs = cs
                    .iter()
                    .enumerate()
                    .skip(1)
                    .map(|(i, v)| i as f64 * v)
                    .collect();
            }
            let p = cs.iter().rev().fold(c(0.0), |acc, &v| acc * x + v);
            let sign = if ma % 2 == 0 { 1.0 } else { -1.0 };
            let v = sign * (one - x * x).powf(ma as f64 / 2.0) * p;
            if m < 0 {
                let s = if ma % 2 == 0 { 1.0 } else { -1.0 };
                v * s * factorial_f64(n + m) / factorial_f64(n - m)
            } else {
                v
            }
        }
        Func::ChebyshevTRoot | Func::ChebyshevURoot => {
            let (n, k) = (a[0], a[1]);
            if n.im != 0.0 || k.im != 0.0 || !(0.0 <= k.re && k.re < n.re) {
                return None;
            }
            if f == Func::ChebyshevTRoot {
                c((PI * (2.0 * k.re + 1.0) / (2.0 * n.re)).cos())
            } else {
                c((PI * (k.re + 1.0) / (n.re + 1.0)).cos())
            }
        }
        _ => return None,
    })
}

/// The value of a special function of `build/special` at complex
/// arguments, or `None` where there is none (the special functions are
/// evaluated through `evalf`).
pub fn special_value(_f: crate::expr::Func, _a: &[Complex64]) -> Option<Complex64> {
    None
}

/// The real value of a special function at real arguments, or NaN.
pub fn special_value_f64(f: crate::expr::Func, a: &[f64]) -> f64 {
    let z: Vec<Complex64> = a.iter().map(|&v| c(v)).collect();
    match special_value(f, &z) {
        Some(v) if v.im == 0.0 => v.re,
        _ => f64::NAN,
    }
}
