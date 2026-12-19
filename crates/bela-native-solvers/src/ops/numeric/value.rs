//! The certified number of `e.numeric()` and `e.find_root(...)`: a ball
//! (an exact interval that contains the value) that prints only its
//! certified digits. Arithmetic is ball arithmetic: the result contains the
//! true result, with exact operands (ints, rationals, exact constants) and
//! binary floats entering as points. A comparison that the enclosures
//! cannot decide raises `UndecidableComparison`, and an operation that
//! cannot keep a certified value (a divisor whose enclosure holds zero)
//! raises `NotCertified`.
use std::sync::Arc;

use bela_ball::{ComplexBall, Precision, Truth};
use bela_ball_eval::{
    Ball, Decimal, Dyadic, Int, MAX_PRECISION, bound_text, certified_decimal, decimal_text,
    evaluate_at,
};
use bela_core::{Context, Error, Expr, Integer, Node, Number};

use crate::payload::{
    Attempt, BinaryOp, CompareOp, Exposure, OperandSide, Payload, PayloadSpec, PayloadType,
    UnaryOp, ValueFlags, ValueProtocols,
};
use crate::{Ctx, NativeError, Result, Value};

/// Significant digits shown for a root found over an interval: its
/// enclosure comes from binary64 trial points, so no more are certain.
pub const ROOT_DIGITS: u32 = 17;

pub struct NumericValue {
    /// None for an approximate value (a root searched from `start=`).
    ball: Option<Ball>,
    /// Present for complex values; `ball` is then the real component.
    imaginary: Option<Ball>,
    /// The most significant digits shown.
    cap: u32,
    /// The certified digits shown (0 for a proved zero or a bound).
    digits: u32,
    text: String,
    /// The approximate value, when there is no ball.
    approximate: Option<Expr>,
    evidence: Option<Value>,
}

impl NumericValue {
    /// A certified value from a ball, showing at most `cap` digits.
    pub fn certified(ball: Ball, cap: u32, evidence: Option<Value>) -> Result<Self> {
        let (text, digits) = display(&ball, cap)?;
        Ok(Self {
            ball: Some(ball),
            imaginary: None,
            cap,
            digits,
            text,
            approximate: None,
            evidence,
        })
    }

    /// A certified rectangle. A proved real result retains the real API shape.
    pub fn certified_complex(ball: ComplexBall, cap: u32, evidence: Option<Value>) -> Result<Self> {
        if exact_zero(&ball.im) {
            return Self::certified(ball.re, cap, evidence);
        }
        Self::rectangular(ball, cap, evidence)
    }

    fn rectangular(ball: ComplexBall, cap: u32, evidence: Option<Value>) -> Result<Self> {
        let (re, re_digits) = display(&ball.re, cap)?;
        let (im, im_digits) = display(&ball.im, cap)?;
        let real_zero = exact_zero(&ball.re);
        let imag_zero = exact_zero(&ball.im);
        let digits = if real_zero {
            im_digits
        } else if imag_zero {
            re_digits
        } else {
            re_digits.min(im_digits)
        };
        let text = if (!real_zero && re_digits == 0) || (!imag_zero && im_digits == 0) {
            format!("real: {re}; imaginary: {im}")
        } else if let Some(magnitude) = im.strip_prefix('-') {
            format!("{re} - {magnitude}*I")
        } else {
            format!("{re} + {im}*I")
        };
        Ok(Self {
            ball: Some(ball.re),
            imaginary: Some(ball.im),
            cap,
            digits,
            text,
            approximate: None,
            evidence,
        })
    }

    pub fn from_binary_complex(re: f64, im: f64, digits: u32) -> Result<Value> {
        let point = |x| {
            Dyadic::from_f64(x).map(Ball::exact).ok_or_else(|| {
                Error::InvalidArgument("Float() takes a finite complex number".into())
            })
        };
        Ok(Self::rectangular(
            ComplexBall {
                re: point(re)?,
                im: point(im)?,
            },
            digits,
            None,
        )?
        .value())
    }

    /// The best enclosure of a failed computation (`partial_result`): its
    /// certified digits, or, when it certifies none, the enclosure itself
    /// as `[lo, hi]` (more useful than a magnitude bound).
    pub fn partial(ball: Ball, cap: u32) -> Result<Self> {
        let mut value = Self::certified(ball, cap, None)?;
        if value.digits == 0
            && let Some(ball) = &value.ball
            && !(ball.is_exact() && ball.midpoint().is_zero())
            && let Some(text) = enclosure_text(ball)
        {
            value.text = text;
        }
        Ok(value)
    }

    /// A value whose display was decided by `numeric()` (same digits).
    pub fn shown(ball: Ball, cap: u32, digits: u32, text: String, evidence: Option<Value>) -> Self {
        Self {
            ball: Some(ball),
            imaginary: None,
            cap,
            digits,
            text,
            approximate: None,
            evidence,
        }
    }

    /// An approximate, uncertified value with its evidence.
    pub fn approximate(value: Expr, text: String, evidence: Value) -> Self {
        Self {
            ball: None,
            imaginary: None,
            cap: 0,
            digits: 0,
            text,
            approximate: Some(value),
            evidence: Some(evidence),
        }
    }

    pub fn value(self) -> Value {
        NUMERIC_VALUE.value(Arc::new(self))
    }

    pub fn ball(&self) -> Option<&Ball> {
        if self.imaginary.is_none() {
            self.ball.as_ref()
        } else {
            None
        }
    }

    pub fn text(&self) -> &str {
        &self.text
    }
}

fn exact_zero(ball: &Ball) -> bool {
    ball.is_exact() && ball.midpoint().is_zero()
}

/// The printed form and the number of certified digits of `ball`.
fn display(ball: &Ball, cap: u32) -> Result<(String, u32)> {
    if ball.is_exact() && ball.midpoint().is_zero() {
        return Ok(("0".into(), 0));
    }
    match certified_decimal(ball, cap) {
        Some(decimal) => Ok((decimal_text(&decimal), decimal.digits)),
        None => Ok((bound_text(ball).map_err(ball_error)?, 0)),
    }
}

/// `[lo, hi]` with short decimals rounded outward (compared exactly), so
/// the printed interval contains the enclosure; None when a bound is
/// outside the binary64 range, where a size says more.
fn enclosure_text(ball: &Ball) -> Option<String> {
    let (lo, hi) = ball.bounds().ok()?;
    Some(format!(
        "[{}, {}]",
        outward(&lo, true)?,
        outward(&hi, false)?
    ))
}

/// The shortest decimal (3 to 17 digits) at or beyond `x`: below it when
/// `down`, else above it.
fn outward(x: &Dyadic, down: bool) -> Option<String> {
    let v = x.round_f64();
    if !v.is_finite() || (v == 0.0 && *x.coefficient() != Int::from(0u8)) {
        return None;
    }
    (3..=17usize).find_map(|digits| {
        let text = format!("{:.*e}", digits - 1, v);
        let (mantissa, exponent) = text.split_once('e')?;
        let exponent: i64 = exponent.parse().ok()?;
        let fraction = mantissa.split_once('.').map_or(0, |(_, f)| f.len()) as i64;
        let mut significand: Int = mantissa.replace('.', "").parse().ok()?;
        let exponent = exponent - fraction;
        // One decimal unit outward when rounding to nearest went inward.
        let wrong_side = |m: &Int| {
            let order = compare_decimal(m, exponent, x);
            if down { order.is_gt() } else { order.is_lt() }
        };
        if wrong_side(&significand) {
            significand += Int::from(if down { -1 } else { 1 });
        }
        if wrong_side(&significand) {
            return None;
        }
        let ten = Int::from(10u8);
        let (mut significand, mut exponent) = (significand, exponent);
        while significand != Int::from(0u8) && (&significand % &ten) == Int::from(0u8) {
            significand /= &ten;
            exponent += 1;
        }
        Some(decimal_text(&Decimal {
            significand,
            exponent,
            digits: digits as u32,
        }))
    })
}

/// The exact order of `m * 10^e` against the dyadic `x`.
fn compare_decimal(m: &Int, e: i64, x: &Dyadic) -> std::cmp::Ordering {
    // Scale both sides by 10^max(-e, 0) * 2^max(-x_e, 0) to integers.
    let (c, xe) = (x.coefficient(), x.exponent());
    let ten = Int::from(10u8);
    let pow10 = |n: i64| num_traits::Pow::pow(&ten, n.max(0).unsigned_abs());
    let left = m * pow10(e) << (-xe).max(0).unsigned_abs() as usize;
    let right = c * pow10(-e) << xe.max(0).unsigned_abs() as usize;
    left.cmp(&right)
}

pub(super) fn ball_error(e: impl std::fmt::Display) -> NativeError {
    Error::InvalidArgument(format!("ball arithmetic failed: {e}")).into()
}

fn raised(class: &'static str, message: String, partial: Option<Value>) -> NativeError {
    let mut args = vec![Value::str(&message)];
    if let Some(partial) = partial {
        args.push(partial);
    }
    NativeError::Raised {
        module: "sympy_bela._errors",
        class,
        args,
        message,
    }
}

/// `NotCertified` (a `ValueError`), with the partial result when there is one.
pub fn not_certified(message: String, partial: Option<Value>) -> NativeError {
    raised("NotCertified", message, partial)
}

fn undecidable(message: String) -> NativeError {
    raised("UndecidableComparison", message, None)
}

fn view(p: &Payload) -> &NumericValue {
    NUMERIC_VALUE.borrow(p).expect("numeric value payload")
}

fn certified_ball(v: &NumericValue) -> Result<&Ball> {
    v.ball.as_ref().ok_or_else(|| {
        not_certified(
            format!(
                "{} is an approximate root (from start=) with no certified enclosure; \
                 search with over= for a certified root",
                v.text
            ),
            None,
        )
    })
}

fn rectangle(v: &NumericValue) -> Result<ComplexBall> {
    let re = certified_ball(v)?.clone();
    match &v.imaginary {
        Some(im) => Ok(ComplexBall { re, im: im.clone() }),
        None => ComplexBall::real(re).map_err(ball_error),
    }
}

fn bits_for(cap: u32) -> u32 {
    (cap.saturating_mul(3322) / 1000 + 64).min(MAX_PRECISION)
}

/// A ball for an operand at `bits` of precision, or None when the operand
/// is not a number (the other operand's type may handle the operation).
fn operand(c: &Ctx<'_>, other: &Value, bits: u32) -> Result<Option<(ComplexBall, Option<u32>)>> {
    if let Some(v) = NUMERIC_VALUE.get(other) {
        return Ok(Some((rectangle(v)?, Some(v.cap))));
    }
    let expr = match other {
        Value::Int(n) => {
            let ball = Ball::integer(n.to_big())
                .and_then(ComplexBall::real)
                .map_err(ball_error)?;
            return Ok(Some((ball, None)));
        }
        Value::Float(x) => {
            let d = Dyadic::from_f64(*x)
                .ok_or_else(|| Error::InvalidArgument(format!("{x} is not a finite number")))?;
            return Ok(Some((
                ComplexBall::real(Ball::exact(d)).map_err(ball_error)?,
                None,
            )));
        }
        Value::Bool(_) => return Ok(None),
        Value::Expr(e) => e.clone(),
        Value::Foreign(_) => {
            if let Some((re, im)) = c.host.primitive_complex(other)? {
                crate::bind::floats::exact_complex(c.core, re, im)?
            } else {
                match c.sympify_expr(other) {
                    Ok(e) if e.as_number().is_some() => e,
                    _ => return Ok(None),
                }
            }
        }
        _ => return Ok(None),
    };
    if super::free_symbol(&expr, &mut vec![], &mut std::collections::HashSet::new()).is_some() {
        return Ok(None);
    }
    let bits = bits.saturating_add(32).min(MAX_PRECISION);
    let ball = match evaluate_at(&expr, bits) {
        Ok(ball) => ComplexBall::real(ball).map_err(ball_error)?,
        Err(bela_ball_eval::Failure::Unsupported(_)) => super::complex::at(&expr, bits)?,
        Err(error) => return Err(super::failure(0, error, None)),
    };
    Ok(Some((ball, None)))
}

fn integer_exponent(other: &Value) -> Option<i64> {
    match other {
        Value::Int(n) => n.to_i64(),
        Value::Expr(e) => match e.node() {
            Node::Number(Number::Integer(n)) => n.to_i64(),
            _ => None,
        },
        _ => None,
    }
}

fn integer_power(base: &Ball, n: i64, p: Precision) -> bela_ball::Result<Ball> {
    let mut exponent = n.unsigned_abs();
    let mut factor = base.clone();
    let mut product = Ball::integer(1)?;
    while exponent != 0 {
        if exponent & 1 != 0 {
            product = product.mul(&factor, p)?;
        }
        exponent >>= 1;
        if exponent != 0 {
            factor = factor.mul(&factor, p)?;
        }
    }
    if n < 0 {
        Ball::integer(1)?.div(&product, p)
    } else {
        Ok(product)
    }
}

fn arithmetic_failure(e: bela_ball::Error, divisor: Option<&Ball>) -> NativeError {
    match e {
        bela_ball::Error::DivisionByZero
            if divisor.is_some_and(|d| d.is_exact() && d.midpoint().is_zero()) =>
        {
            Error::ZeroDivision("division by zero".into()).into()
        }
        bela_ball::Error::DivisionByZero => not_certified(
            "cannot divide: the divisor's enclosure contains zero".into(),
            None,
        ),
        e => not_certified(format!("the result cannot be certified: {e}"), None),
    }
}

fn binary(
    p: &Payload,
    c: &Ctx<'_>,
    other: &Value,
    op: BinaryOp,
    side: OperandSide,
) -> Result<Attempt<Value>> {
    if !matches!(
        op,
        BinaryOp::Add | BinaryOp::Sub | BinaryOp::Mul | BinaryOp::TrueDiv | BinaryOp::Pow
    ) {
        return Ok(Attempt::Declined);
    }
    let this = view(p);
    let mine = rectangle(this)?;
    let width = |b: &ComplexBall| {
        b.re.midpoint()
            .coefficient()
            .bits()
            .max(b.im.midpoint().coefficient().bits()) as u32
    };
    let bits = bits_for(this.cap).max(width(&mine)).min(MAX_PRECISION);
    let Some((theirs, their_cap)) = operand(c, other, bits)? else {
        return Ok(Attempt::Declined);
    };
    let cap = their_cap.map_or(this.cap, |cap| cap.max(this.cap));
    let bits = bits
        .max(bits_for(cap))
        .max(width(&theirs))
        .min(MAX_PRECISION);
    let precision = Precision::new(bits).map_err(ball_error)?;
    let (a, b) = match side {
        OperandSide::Left => (&mine, &theirs),
        OperandSide::Right => (&theirs, &mine),
    };
    if this.imaginary.is_some()
        || NUMERIC_VALUE
            .get(other)
            .is_some_and(|other| other.imaginary.is_some())
        || !exact_zero(&a.im)
        || !exact_zero(&b.im)
    {
        let result = match op {
            BinaryOp::Add => a.add(b, precision),
            BinaryOp::Sub => a.sub(b, precision),
            BinaryOp::Mul => a.mul(b, precision),
            BinaryOp::TrueDiv => a.div(b, precision),
            _ => match integer_exponent(other).filter(|_| matches!(side, OperandSide::Left)) {
                Some(n) => a.pow_integer(n, precision),
                None => a.pow(b, precision),
            },
        }
        .map_err(|e| arithmetic_failure(e, exact_zero(&b.im).then_some(&b.re)))?;
        return Ok(Attempt::Handled(
            NumericValue::rectangular(result, cap, None)?.value(),
        ));
    }
    let (a, b) = (&a.re, &b.re);
    let result = match op {
        BinaryOp::Add => a.add(b, precision),
        BinaryOp::Sub => a.sub(b, precision),
        BinaryOp::Mul => a.mul(b, precision),
        BinaryOp::TrueDiv => a.div(b, precision),
        _ => {
            let exponent = match side {
                OperandSide::Left => integer_exponent(other),
                OperandSide::Right => None,
            };
            match exponent {
                Some(n) => integer_power(a, n, precision),
                None if a.is_exact() && a.midpoint().is_zero() => {
                    return Err(not_certified(
                        "0 to a non-integer power is not certified".into(),
                        None,
                    ));
                }
                None => a
                    .log(precision)
                    .and_then(|l| l.mul(b, precision)?.exp(precision)),
            }
        }
    }
    .map_err(|e| arithmetic_failure(e, Some(b)))?;
    Ok(Attempt::Handled(
        NumericValue::certified(result, cap, None)?.value(),
    ))
}

fn compare(p: &Payload, c: &Ctx<'_>, other: &Value, op: CompareOp) -> Result<Attempt<Value>> {
    let this = view(p);
    let mine = rectangle(this)?;
    let bits = bits_for(this.cap).max(mine.re.midpoint().coefficient().bits() as u32);
    let Some((theirs, _)) = operand(c, other, bits.min(MAX_PRECISION))? else {
        return Ok(Attempt::Declined);
    };
    let complex = this.imaginary.is_some()
        || NUMERIC_VALUE
            .get(other)
            .is_some_and(|other| other.imaginary.is_some())
        || !exact_zero(&theirs.im);
    let truth = match op {
        CompareOp::Eq | CompareOp::Ne => {
            let re = mine.re.equal(&theirs.re).map_err(ball_error)?;
            let im = mine.im.equal(&theirs.im).map_err(ball_error)?;
            match (re, im) {
                (Truth::False, _) | (_, Truth::False) => Truth::False,
                (Truth::True, Truth::True) => Truth::True,
                _ => Truth::Unknown,
            }
        }
        _ if complex => {
            return Err(Error::Type("complex numeric values cannot be ordered".into()).into());
        }
        CompareOp::Lt => mine.re.less_than(&theirs.re).map_err(ball_error)?,
        CompareOp::Le => mine.re.less_equal(&theirs.re).map_err(ball_error)?,
        CompareOp::Gt => theirs.re.less_than(&mine.re).map_err(ball_error)?,
        CompareOp::Ge => theirs.re.less_equal(&mine.re).map_err(ball_error)?,
    };
    let answer = match truth {
        Truth::True => true,
        Truth::False => false,
        Truth::Unknown => {
            return Err(undecidable(format!(
                "cannot decide the comparison: the enclosures of {} and {} overlap; \
                 compute more digits with numeric(digits=...)",
                this.text,
                other.py_str().unwrap_or_else(|_| "the other value".into())
            )));
        }
    };
    Ok(Attempt::Handled(Value::Bool(
        answer == !matches!(op, CompareOp::Ne),
    )))
}

fn unary(p: &Payload, _: &Ctx<'_>, op: UnaryOp) -> Result<Attempt<Value>> {
    let this = view(p);
    if this.imaginary.is_some() {
        let ball = rectangle(this)?;
        let result = match op {
            UnaryOp::Neg => ball.neg(),
            UnaryOp::Pos => return Ok(Attempt::Handled(Value::Payload(p.clone()))),
            UnaryOp::Abs => {
                let p = Precision::new(bits_for(this.cap)).map_err(ball_error)?;
                return Ok(Attempt::Handled(
                    NumericValue::certified(
                        ball.abs(p).map_err(ball_error)?,
                        this.cap,
                        this.evidence.clone(),
                    )?
                    .value(),
                ));
            }
            UnaryOp::Invert => return Ok(Attempt::Declined),
        };
        return Ok(Attempt::Handled(
            NumericValue::rectangular(result, this.cap, this.evidence.clone())?.value(),
        ));
    }
    let ball = certified_ball(this)?;
    let result = match op {
        UnaryOp::Neg => ball.neg(),
        UnaryOp::Pos => return Ok(Attempt::Handled(Value::Payload(p.clone()))),
        UnaryOp::Abs => ball.abs().map_err(ball_error)?,
        UnaryOp::Invert => return Ok(Attempt::Declined),
    };
    Ok(Attempt::Handled(
        NumericValue::certified(result, this.cap, this.evidence.clone())?.value(),
    ))
}

fn truth(p: &Payload, _: &Ctx<'_>) -> Result<bool> {
    let this = view(p);
    let ball = rectangle(this)?;
    let zero = Ball::integer(0).map_err(ball_error)?;
    let re = ball.re.equal(&zero).map_err(ball_error)?;
    let im = ball.im.equal(&zero).map_err(ball_error)?;
    if re == Truth::True && im == Truth::True {
        return Ok(false);
    }
    if re == Truth::False || im == Truth::False {
        Ok(true)
    } else {
        Err(undecidable(format!(
            "cannot decide whether {} is 0; compute more digits with numeric(digits=...)",
            this.text
        )))
    }
}

fn rational(c: &Context, x: &Dyadic) -> Result<Value> {
    let (n, e) = (x.coefficient(), x.exponent());
    if e.unsigned_abs() > 1 << 20 {
        return Err(Error::InvalidArgument(
            "numeric enclosure exceeds the exact output size limit".into(),
        )
        .into());
    }
    let value = if e >= 0 {
        c.integer(Integer::from_big(n << e as usize))
    } else {
        c.rational(
            Integer::from_big(n.clone()),
            Integer::from_big(Int::from(1u8) << (-e) as usize),
        )?
    };
    Ok(Value::Expr(value))
}

fn enclosure(c: &Ctx<'_>, v: &NumericValue) -> Result<Value> {
    let Some(ball) = &v.ball else {
        return Ok(Value::None);
    };
    let bounds = |ball: &Ball| {
        let (lo, hi) = ball.bounds().map_err(ball_error)?;
        Ok::<_, NativeError>(Value::Tuple(vec![
            rational(c.core, &lo)?,
            rational(c.core, &hi)?,
        ]))
    };
    let re = bounds(ball)?;
    match &v.imaginary {
        Some(im) => Ok(Value::Tuple(vec![re, bounds(im)?])),
        None => Ok(re),
    }
}

fn to_float(v: &NumericValue) -> Result<f64> {
    if v.imaginary.is_some() {
        return Err(Error::Type("a complex numeric value has no real float value".into()).into());
    }
    if let Some(value) = &v.approximate {
        return evaluate_at(value, 64)
            .map(|b| b.midpoint().round_f64())
            .map_err(|_| Error::Type(format!("{} has no float value", v.text)).into());
    }
    let ball = certified_ball(v)?;
    if ball.is_exact() && ball.midpoint().is_zero() {
        return Ok(0.0);
    }
    if v.digits == 0 {
        return Err(Error::InvalidArgument(format!("no certified digits: {}", v.text)).into());
    }
    Ok(ball.midpoint().round_f64())
}

/// The dunder methods, for callers without operator syntax (C).
fn call_method(
    p: &Payload,
    c: &Ctx<'_>,
    name: &str,
    args: Vec<Value>,
    kwargs: Vec<(String, Value)>,
) -> Result<Attempt<Value>> {
    if !kwargs.is_empty() {
        return Ok(Attempt::Declined);
    }
    let binary_op = |name: &str| {
        Some(
            match name.trim_start_matches("__r").trim_start_matches("__") {
                "add__" => BinaryOp::Add,
                "sub__" => BinaryOp::Sub,
                "mul__" => BinaryOp::Mul,
                "truediv__" => BinaryOp::TrueDiv,
                "pow__" => BinaryOp::Pow,
                _ => return None,
            },
        )
    };
    let compare_op = match name {
        "__lt__" => Some(CompareOp::Lt),
        "__le__" => Some(CompareOp::Le),
        "__gt__" => Some(CompareOp::Gt),
        "__ge__" => Some(CompareOp::Ge),
        "__eq__" => Some(CompareOp::Eq),
        "__ne__" => Some(CompareOp::Ne),
        _ => None,
    };
    match (name, args.as_slice()) {
        ("__float__", []) => Ok(Attempt::Handled(Value::Float(to_float(view(p))?))),
        ("__bool__", []) => Ok(Attempt::Handled(Value::Bool(truth(p, c)?))),
        ("__neg__", []) => unary(p, c, UnaryOp::Neg),
        ("__abs__", []) => unary(p, c, UnaryOp::Abs),
        (_, [other]) if let Some(op) = compare_op => compare(p, c, other, op),
        (_, [other]) if let Some(op) = binary_op(name) => {
            let side = if name.starts_with("__r") {
                OperandSide::Right
            } else {
                OperandSide::Left
            };
            binary(p, c, other, op, side)
        }
        _ => Ok(Attempt::Declined),
    }
}

const NAME: &str = "NumericValue";

/// The public attributes of a `NumericValue`, for `dir()`.
pub const NUMERIC_VALUE_ATTRIBUTES: &[&str] = &["digits", "enclosure", "evidence"];

static PROTOCOLS: ValueProtocols = ValueProtocols {
    mro: None,
    flags: ValueFlags::EMPTY,
    type_name: |_| NAME,
    class: |_| None,
    identity: |_| None,
    c_kind: |_| 0,
    render: |p, _, _| Ok(view(p).text.clone()),
    to_expr: |_, _| Ok(None),
    truth: Some(truth),
    hash: None,
    compare: Some(compare),
    binary: Some(binary),
    unary: Some(unary),
    len: None,
    item: None,
    iter: None,
    get_attr: Some(|p, c, name| {
        let v = view(p);
        Ok(match name {
            "enclosure" => Attempt::Handled(enclosure(c, v)?),
            "digits" => Attempt::Handled(Value::int(i64::from(v.digits))),
            "evidence" => Attempt::Handled(v.evidence.clone().unwrap_or(Value::None)),
            _ => Attempt::Declined,
        })
    }),
    call_method: Some(call_method),
    copy: |p, _, _, _| Ok(Value::Payload(p.clone())),
};

/// A certified (or, for `start=` roots, approximate) number.
pub static NUMERIC_VALUE: PayloadType<NumericValue> = PayloadType::new(PayloadSpec {
    legacy_mro: None,
    fallible_conversion: false,
    key: "sympy_bela.NumericValue",
    exposure: Exposure::Public,
    protocols: &PROTOCOLS,
    legacy_render: |p, _| Ok(view(p).text.clone()),
    debug: |p, f| f.write_str(&view(p).text),
    legacy_expr: |_| None,
    legacy_truth: None,
    context: |_, _| Ok(()),
    runtime_free: |_| true,
    trace_unique: |_, _| true,
    clear_unique: None,
    stream: None,
    legacy_type_name: |_| Some(NAME),
});
