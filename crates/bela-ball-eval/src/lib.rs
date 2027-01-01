//! Opt-in certified real evaluation, independent of SymPy's evalf/N.
//!
//! Digits are certified only when both exact endpoints round to the same
//! n-significant-digit decimal under nearest/ties-even rounding and zero is
//! excluded. Every precision retry starts from the original expression DAG.
mod algebraic_zero;
mod complex_tree;
mod decimal;
mod held;
mod kernel_sign;
pub use algebraic_zero::algebraic_zero;
pub use kernel_sign::install;
mod numeric;
mod principal;
mod taylor;
mod taylor_remainder;
pub use numeric::{
    Numeric, bound_text, certified_decimal, decimal_text, numeric, numeric_or_enclosure,
    precision_cap,
};
pub use taylor_remainder::taylor_remainder;
mod special;
mod tree;
use bela_ball::Precision;
pub use bela_ball::{Ball, ComplexBall, Dyadic, Int};
use bela_core::Expr;
use complex_tree::OnCuts;
pub use special::supports_special;
use std::cmp::Ordering;

pub const MAX_PRECISION: u32 = 131_072;
pub const MAX_DIGITS: u32 = 10_000;
pub const MAX_NODES: usize = 10_000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failure {
    InvalidOptions,
    Unsupported(&'static str),
    NodeBudget,
    Ball(bela_ball::Error),
    DecimalBudget,
    ZeroNotExcluded,
    RoundingDisagreement,
}
impl std::fmt::Display for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for Failure {}
impl From<bela_ball::Error> for Failure {
    fn from(value: bela_ball::Error) -> Self {
        Self::Ball(value)
    }
}
pub type Result<T> = std::result::Result<T, Failure>;

#[derive(Clone, Copy, Debug)]
pub struct Options {
    pub digits: u32,
    pub max_bits: u32,
}
impl Default for Options {
    fn default() -> Self {
        Self {
            digits: 15,
            max_bits: 4096,
        }
    }
}
impl Options {
    fn validate(self) -> Result<Self> {
        if self.digits == 0
            || self.digits > MAX_DIGITS
            || !(16..=MAX_PRECISION).contains(&self.max_bits)
        {
            return Err(Failure::InvalidOptions);
        }
        Ok(self)
    }
}

/// Rounded decimal = significand * 10^exponent, with `digits` significant
/// digits, including retained trailing zeros. No binary float is involved.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Decimal {
    pub significand: Int,
    pub exponent: i64,
    pub digits: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sign {
    Positive,
    Negative,
    ZeroExcluded,
    Unknown,
}
impl Sign {
    /// Result checkers needing only a nonzero proof can discard orientation.
    pub fn without_orientation(self) -> Self {
        match self {
            Self::Positive | Self::Negative => Self::ZeroExcluded,
            other => other,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Positive => "positive",
            Self::Negative => "negative",
            Self::ZeroExcluded => "zero-excluded",
            Self::Unknown => "unknown",
        }
    }
}
pub fn ball_sign(ball: &Ball) -> Result<Sign> {
    let (lo, hi) = ball.bounds()?;
    let zero = Dyadic::integer(0)?;
    Ok(if lo.compare(&zero)? == Ordering::Greater {
        Sign::Positive
    } else if hi.compare(&zero)? == Ordering::Less {
        Sign::Negative
    } else {
        Sign::Unknown
    })
}

#[derive(Clone, Debug)]
pub struct Evaluation {
    pub ball: Option<Ball>,
    pub decimal: Option<Decimal>,
    pub failure: Option<Failure>,
    pub working_bits: u32,
    pub attempts: u32,
    pub sign: Sign,
}
impl Evaluation {
    /// Whether the requested query (decimal digits or sign only) was proved.
    pub fn certified(&self) -> bool {
        self.failure.is_none()
    }
}

/// Evaluate a scalar expression in finite complex rectangles, rejecting
/// branch-cut intersections instead of choosing a side by rounding.
pub fn evaluate_complex_at(
    expression: &Expr,
    bindings: &[(Expr, ComplexBall)],
    bits: u32,
) -> Result<ComplexBall> {
    complex_at(expression, bindings, bits, OnCuts::Nothing)
}

/// [`evaluate_complex_at`] with the principal values of powers, logarithms, and
/// inverse functions whose arguments are known to lie on a branch cut.
pub fn evaluate_principal_at(
    expression: &Expr,
    bindings: &[(Expr, ComplexBall)],
    bits: u32,
) -> Result<ComplexBall> {
    complex_at(expression, bindings, bits, OnCuts::Everything)
}

fn complex_at(
    expression: &Expr,
    bindings: &[(Expr, ComplexBall)],
    bits: u32,
    on_cuts: OnCuts,
) -> Result<ComplexBall> {
    if !(16..=MAX_PRECISION).contains(&bits) {
        return Err(Failure::InvalidOptions);
    }
    let precision = Precision::new(bits)?;
    complex_tree::evaluate(expression, precision, bindings, on_cuts)
}

/// Compare two scalar values at explicit finite bindings. Each tree must
/// be defined independently, even when subtraction would cancel a pole.
/// A power on the negative real axis uses its principal value.
pub fn proves_complex_unequal(
    a: &Expr,
    at_a: &[(Expr, ComplexBall)],
    b: &Expr,
    at_b: &[(Expr, ComplexBall)],
) -> bool {
    let difference = || -> Result<ComplexBall> {
        let p = Precision::new(64)?;
        let a = complex_tree::evaluate(a, p, at_a, OnCuts::Powers)?;
        let b = complex_tree::evaluate(b, p, at_b, OnCuts::Powers)?;
        Ok(a.sub(&b, p)?)
    };
    difference().is_ok_and(|v| {
        [&v.re, &v.im]
            .into_iter()
            .any(|part| matches!(ball_sign(part), Ok(Sign::Positive | Sign::Negative)))
    })
}

/// Evaluate once at an explicit binary working precision. Unsupported heads,
/// non-real domains and budget failures are errors, not numeric guesses.
pub fn evaluate_at(expression: &Expr, bits: u32) -> Result<Ball> {
    evaluate_bound_at(expression, &Default::default(), bits)
}

/// Evaluate an expression with real symbol bindings, without substituting or
/// rebuilding the expression (which could round intermediate symbolic Floats).
pub fn evaluate_bound_at(
    expression: &Expr,
    bindings: &std::collections::HashMap<Expr, Ball>,
    bits: u32,
) -> Result<Ball> {
    if !(16..=MAX_PRECISION).contains(&bits) {
        return Err(Failure::InvalidOptions);
    }
    tree::evaluate(expression, bindings, Precision::new(bits)?, false)
}

/// Evaluate the original tree at exact dyadic symbol bindings, without rebuilding
/// or simplifying it. Restrict non-integer powers to the open positive-base
/// branch, so these enclosures can also witness local derivative obligations.
pub fn evaluate_at_point(
    expression: &Expr,
    bindings: &[(Expr, Dyadic)],
    bits: u32,
) -> Result<Ball> {
    if !(16..=MAX_PRECISION).contains(&bits) {
        return Err(Failure::InvalidOptions);
    }
    let bindings = bindings
        .iter()
        .rev()
        .map(|(x, v)| (x.clone(), Ball::exact(v.clone())))
        .collect();
    tree::evaluate(expression, &bindings, Precision::new(bits)?, true)
}

/// Certify decimal rounding by exact endpoint arithmetic, or report why the
/// requested digits could not be certified within the explicit precision cap.
/// Exact zero is deliberately not a nonzero significant-digit certificate.
pub fn certify(expression: &Expr, options: Options) -> Result<Evaluation> {
    let options = options.validate()?;
    let start = (options.digits * 3322).div_ceil(1000) + 32;
    adaptive(
        expression,
        start.max(64).min(options.max_bits),
        options.max_bits,
        Some(options.digits),
    )
}

/// A sign-only proof has no decimal-rounding requirement. Zero-excluded is
/// obtained by calling `without_orientation()` on the returned evidence.
pub fn certified_sign(expression: &Expr, max_bits: u32) -> Result<Evaluation> {
    Options {
        digits: 1,
        max_bits,
    }
    .validate()?;
    adaptive(expression, 64.min(max_bits), max_bits, None)
}

fn adaptive(expression: &Expr, mut bits: u32, cap: u32, digits: Option<u32>) -> Result<Evaluation> {
    let mut attempts = 0;
    let mut last_ball = None;
    let mut last_sign = Sign::Unknown;
    loop {
        attempts += 1;
        let mut exact_zero = false;
        let attempt = evaluate_at(expression, bits)
            .and_then(|ball| ball_sign(&ball).map(|sign| (ball, sign)));
        let failure = match attempt {
            Ok((ball, sign)) => {
                exact_zero = ball.is_exact() && ball.midpoint().is_zero();
                let certificate = if sign == Sign::Unknown {
                    Err(Failure::ZeroNotExcluded)
                } else if let Some(digits) = digits {
                    decimal::certify(&ball, digits).map(Some)
                } else {
                    Ok(None)
                };
                last_ball = Some(ball);
                last_sign = sign;
                match certificate {
                    Ok(decimal) => {
                        return Ok(Evaluation {
                            ball: last_ball,
                            decimal,
                            failure: None,
                            working_bits: bits,
                            attempts,
                            sign,
                        });
                    }
                    Err(reason) => reason,
                }
            }
            Err(Failure::Unsupported(name)) => {
                return Ok(Evaluation {
                    ball: None,
                    decimal: None,
                    failure: Some(Failure::Unsupported(name)),
                    working_bits: bits,
                    attempts,
                    sign: Sign::Unknown,
                });
            }
            Err(Failure::NodeBudget) => {
                return Ok(Evaluation {
                    ball: None,
                    decimal: None,
                    failure: Some(Failure::NodeBudget),
                    working_bits: bits,
                    attempts,
                    sign: Sign::Unknown,
                });
            }
            Err(reason) => reason,
        };
        if bits == cap || exact_zero {
            return Ok(Evaluation {
                ball: last_ball,
                decimal: None,
                failure: Some(failure),
                working_bits: bits,
                attempts,
                sign: last_sign,
            });
        }
        bits = bits.saturating_mul(2).min(cap);
    }
}
