//! How much a function of one real argument magnifies a relative change of
//! it, from an elementary bound on the derivative. Cheaper than measuring.

use super::*;

/// Log2 of a bound for `f` near `x`.
pub(super) enum Slope {
    /// On `|x f'(x)/f(x)|`: the loss itself.
    Relative(f64),
    /// On `|x f'(x)|`: the loss is what it exceeds the value by.
    Absolute(f64),
}

impl Slope {
    /// The bits that a value of this size loses.
    pub(super) fn loss(&self, size: &bela_mp::exponent::Exponent) -> i64 {
        let bits = match self {
            Slope::Relative(bits) => *bits,
            // `size` is up to one more than log2 of the value.
            Slope::Absolute(bits) => bits - size.to_f64() + 1.0,
        };
        bits.ceil().clamp(0.0, 1e15) as i64
    }
}

/// The bound for `f` with its last argument `x` and the orders or other
/// parameters before it, which are exact.
pub(super) fn slope(f: Func, before: &[Expr], x: &Mpf) -> Option<Slope> {
    use Slope::{Absolute, Relative};
    use std::f64::consts::LOG2_E;
    let size = fastlog(Some(x)).to_i64().filter(|size| *size < 1000)?;
    let x = mp::to_float(x, RND);
    let a = x.abs();
    let relative = |bound: f64| Some(Relative(bound.max(1.0).log2()));
    let absolute = |bound: f64| (bound > 0.0).then(|| Absolute(bound.log2()));
    let order = || match before {
        [Expr { .. }] => match before[0].as_number()? {
            Number::Integer(n) => n.to_i64().filter(|n| *n >= 0).map(|n| n as f64),
            _ => None,
        },
        _ => None,
    };
    // exp(y) of a y that may be out of range
    let exp = |log: f64| Some(Absolute(log * LOG2_E));
    let positive = x > 0.0;
    if before.is_empty() {
        return match f {
            Func::Exp | Func::Sinh | Func::Cosh | Func::Csch | Func::Sech => relative(a + 1.0),
            Func::Tanh | Func::Coth | Func::Atan | Func::Asinh | Func::Acot | Func::Erf => {
                relative(1.0)
            }
            // At most 1/d at the distance d of a branch point.
            Func::Asin | Func::Atanh | Func::Acosh => {
                let distance = (a - 1.0).abs();
                (distance > 1e-6).then(|| Relative((2.0 / distance).max(1.0).log2()))
            }
            Func::Tan | Func::Cot => near(a, (2.0 * x).sin(), 2.0),
            Func::Sin | Func::Csc => near(a, x.tan(), 1.0),
            Func::Cos | Func::Sec => absolute_ratio(a, x.tan()),
            // x psi(x), without a zero for x > 0: below 2 + x log(x)
            Func::Gamma if positive => relative(2.0 + a * a.ln().max(1.0)),
            Func::LogGamma if positive => absolute(1.0 + a * a.ln().abs()),
            Func::Digamma if positive => absolute(1.0 + 1.0 / a),
            Func::Trigamma if positive => relative(3.0),
            Func::Zeta if x > 1.0 + 1e-6 => relative(a / (a - 1.0)),
            Func::LambertW if positive => relative(1.0),
            // 2 x**2 + 1 on the right
            Func::Erfc => relative(if positive { 2.0 * a * a + 1.0 } else { 1.2 }),
            // At most about 2 x**2, x and x past the first terms, where both
            // the value and the slope may be out of range.
            Func::Erfi if a > 2.0 => relative(2.0 * a * a + 1.0),
            Func::Ei if x > 2.0 => relative(a + 1.0),
            Func::Chi if x > 2.0 => relative(a + 1.0),
            Func::Shi if a > 2.0 => relative(a + 1.0),
            Func::Erfi => Some(Absolute(a.log2() + 0.18 + a * a * LOG2_E)),
            Func::Airyai => absolute(a * (1.0 + a.powf(0.25))),
            Func::Airybi if positive => relative(1.0 + a.powf(1.5)),
            Func::Airybi => absolute(a * (1.0 + a.powf(0.25))),
            Func::Ei if positive => exp(a),
            Func::Ci if positive => absolute(1.0),
            Func::Si => absolute(1.0),
            Func::Chi if positive => exp(a),
            Func::Shi => exp(a),
            Func::LogIntegral if positive && (a - 1.0).abs() > 1e-6 => absolute(a / a.ln().abs()),
            Func::Fresnels | Func::Fresnelc => absolute(a),
            // (E/K - (1 - m))/(2 (1 - m))
            Func::EllipticK if x < 1.0 - 1e-6 => relative(1.0 / (1.0 - x)),
            Func::EllipticE if x < 0.99 => relative(4.0),
            _ => None,
        };
    }
    // A change of a huge argument is past the range of these bounds.
    if size > 200 {
        return None;
    }
    let n = order()?;
    match f {
        // |J_n'| <= 1
        Func::Besselj => absolute(a),
        // x |Y_1(x)|
        Func::Bessely if n == 0.0 && positive => absolute(1.0 + a),
        // n + x I_(n+1)/I_n, and n + x K_(n-1)/K_n
        Func::Besseli => relative(n + a),
        Func::Besselk if positive => relative(n + a + 1.0),
        Func::Polygamma if positive && n == 0.0 => absolute(1.0 + 1.0 / a),
        Func::Polygamma if positive => relative(n + 2.0),
        // Li_(n-1)(x), at most Li_1(|x|)
        Func::Polylog if n >= 2.0 && a < 0.999 => absolute(-(-a).ln_1p()),
        // E_(n-1)(x) < exp(-x)/x and E_n(x) > exp(-x)/(x + n)
        Func::Expint if n >= 1.0 && positive => relative(a + n),
        _ => None,
    }
}

/// The loss `factor*|x|/|d|`, for a value whose zeros or poles are those of
/// `d`: none where `d` is too small for a double to tell.
fn near(a: f64, d: f64, factor: f64) -> Option<Slope> {
    (d.abs() > 1e-6 && a < 1e6).then(|| Slope::Relative((factor * a / d.abs()).max(1.0).log2()))
}

/// The loss `|x tan(x)|`.
fn absolute_ratio(a: f64, tan: f64) -> Option<Slope> {
    (tan.abs() < 1e6 && a < 1e6).then(|| Slope::Relative((a * tan.abs()).max(1.0).log2()))
}
