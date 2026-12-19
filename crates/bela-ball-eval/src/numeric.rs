//! `e.numeric(digits=n)`: certified significant digits, a proved zero, or an
//! honest bound on a value that could not be told apart from zero.
use crate::{Ball, Decimal, Failure, Int, MAX_DIGITS, MAX_PRECISION, Options, Result, certify};
use bela_ball::Dyadic;
use bela_core::Expr;

#[derive(Clone, Debug)]
pub enum Numeric {
    /// Every one of `decimal.digits` significant digits is certified;
    /// `ball` contains the value.
    Digits { decimal: Decimal, ball: Ball },
    /// The value is exactly zero.
    Zero,
    /// Zero was not excluded at the precision cap: |value| < 10^exponent.
    Bound { ball: Ball, exponent: i64 },
}

/// Bits tried before giving up on separating the value from zero.
pub fn precision_cap(digits: u32) -> u32 {
    (4096 + digits.saturating_mul(14)).min(MAX_PRECISION)
}

/// Raise precision until `digits` significant digits are certain. A value
/// whose enclosure still contains zero at the cap is reported as a bound.
/// Other failures (unsupported functions, non-real values, a tie that
/// stays unresolved) are errors.
pub fn numeric(expression: &Expr, digits: u32) -> Result<Numeric> {
    numeric_or_enclosure(expression, digits).map_err(|(failure, _)| failure)
}

/// [`numeric`], keeping the last enclosure computed (if any) when the
/// digits could not be certified.
pub fn numeric_or_enclosure(
    expression: &Expr,
    digits: u32,
) -> std::result::Result<Numeric, (Failure, Option<Ball>)> {
    if digits == 0 || digits > MAX_DIGITS {
        return Err((Failure::InvalidOptions, None));
    }
    let evaluation = certify(
        expression,
        Options {
            digits,
            max_bits: precision_cap(digits),
        },
    )
    .map_err(|failure| (failure, None))?;
    match (evaluation.failure, evaluation.ball, evaluation.decimal) {
        (None, Some(ball), Some(decimal)) => Ok(Numeric::Digits { decimal, ball }),
        (Some(Failure::ZeroNotExcluded), Some(ball), _) => {
            if ball.is_exact() && ball.midpoint().is_zero() {
                return Ok(Numeric::Zero);
            }
            let bound = ball.abs().and_then(|a| a.bounds());
            match bound {
                Ok((_, upper)) => {
                    let exponent = decimal_exponent_above(&upper);
                    Ok(Numeric::Bound { ball, exponent })
                }
                Err(e) => Err((e.into(), Some(ball))),
            }
        }
        (Some(failure), ball, _) => Err((failure, ball)),
        (None, ball, _) => Err((Failure::RoundingDisagreement, ball)),
    }
}

/// The most significant digits, at most `cap`, to which both ends of `ball`
/// round alike (nearest, ties to even); None when not even one digit is
/// certain or the ball contains zero. Starts from the digits the ball's
/// relative width allows and steps down past rounding-boundary ties.
pub fn certified_decimal(ball: &Ball, cap: u32) -> Option<Decimal> {
    let (lo, hi) = ball.bounds().ok()?;
    let zero = Dyadic::integer(0).ok()?;
    if lo.compare(&zero).ok()?.is_le() && hi.compare(&zero).ok()?.is_ge() {
        return None;
    }
    let cap = cap.min(MAX_DIGITS);
    let estimate = if ball.is_exact() {
        cap
    } else {
        let magnitude = log10_upper(ball.midpoint());
        let width = log10_upper(&ball.radius().add(ball.radius()).ok()?);
        (magnitude - width + 2).clamp(1, i64::from(cap)) as u32
    };
    (1..=estimate)
        .rev()
        .find_map(|digits| crate::decimal::certify(ball, digits).ok())
}

/// An upper estimate of log10(|x|) for x != 0, from its binary exponent.
fn log10_upper(x: &Dyadic) -> i64 {
    let binary = x.coefficient().bits() as i64 + x.exponent();
    (binary as f64 * std::f64::consts::LOG10_2).ceil() as i64
}

/// `|value| < 10ᵏ` for a value known only to lie in `ball`, or its size from
/// both sides, `10ʲ < value < 10ᵏ`, when `ball` excludes zero.
pub fn bound_text(ball: &Ball) -> Result<String> {
    let (lo, hi) = ball.bounds()?;
    let zero = Dyadic::integer(0)?;
    let positive = lo.compare(&zero)?.is_gt();
    if positive || hi.compare(&zero)?.is_lt() {
        let (small, large, name) = if positive {
            (lo, hi, "value")
        } else {
            (hi, lo, "-value")
        };
        return Ok(format!(
            "10{} < {name} < 10{}",
            superscript(powers_around(&small).0),
            superscript(powers_around(&large).1)
        ));
    }
    let exponent = decimal_exponent_above(&ball.abs()?.bounds()?.1);
    Ok(format!("|value| < 10{}", superscript(exponent)))
}

/// `(j, k)` with `10^j < |x| < 10^k`, for x != 0: at most two apart.
fn powers_around(x: &Dyadic) -> (i64, i64) {
    // log10(2) between LOW and LOW + 1, in units of 10^-18.
    const LOW: i128 = 301_029_995_663_981_195;
    const UNIT: i128 = 1_000_000_000_000_000_000;
    // 2^(binary - 1) <= |x| < 2^binary
    let binary = i128::from(x.coefficient().bits()) + i128::from(x.exponent());
    let scaled = |n: i128, upper: bool| n * (LOW + i128::from(upper == (n > 0)));
    let below = scaled(binary - 1, false).div_euclid(UNIT);
    let above = -(-scaled(binary, true)).div_euclid(UNIT);
    // A power of two is a power of ten only at 1.
    let below = if binary == 1 { -1 } else { below };
    (below as i64, above as i64)
}

/// The least k (up to a conservative margin) with 0 <= x < 10^k.
fn decimal_exponent_above(x: &Dyadic) -> i64 {
    // x = c * 2^e < 2^(bits(c) + e), and log10(2) < 0.30103.
    let binary = x.coefficient().bits() as i64 + x.exponent();
    let k = (binary as f64 * std::f64::consts::LOG10_2).ceil() as i64;
    k + 1
}

fn superscript(n: i64) -> String {
    n.to_string()
        .chars()
        .map(|ch| match ch {
            '-' => '⁻',
            '0' => '⁰',
            '1' => '¹',
            '2' => '²',
            '3' => '³',
            '4' => '⁴',
            '5' => '⁵',
            '6' => '⁶',
            '7' => '⁷',
            '8' => '⁸',
            _ => '⁹',
        })
        .collect()
}

/// Positional notation for leading-digit exponents -5..digits, otherwise
/// scientific; trailing zeros are kept because they are certified.
pub fn decimal_text(d: &Decimal) -> String {
    let negative = d.significand < Int::from(0);
    let digits = d.significand.to_string().trim_start_matches('-').to_owned();
    let n = digits.len() as i64;
    let leading = d.exponent + n - 1;
    let body = if (-5..n).contains(&leading) {
        if leading >= 0 {
            let (whole, fraction) = digits.split_at(leading as usize + 1);
            if fraction.is_empty() {
                whole.to_owned()
            } else {
                format!("{whole}.{fraction}")
            }
        } else {
            format!("0.{}{digits}", "0".repeat((-leading - 1) as usize))
        }
    } else {
        let (first, rest) = digits.split_at(1);
        let sign = if leading < 0 { '-' } else { '+' };
        let point = if rest.is_empty() {
            String::new()
        } else {
            format!(".{rest}")
        };
        format!("{first}{point}e{sign}{}", leading.abs())
    };
    if negative { format!("-{body}") } else { body }
}

impl Numeric {
    pub fn text(&self) -> String {
        match self {
            Numeric::Digits { decimal, .. } => decimal_text(decimal),
            Numeric::Zero => "0".into(),
            Numeric::Bound { exponent, .. } => format!("|value| < 10{}", superscript(*exponent)),
        }
    }
}
