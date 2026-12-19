//! Source construction state of PythonMPQ, separate from its reduced value.
use num_bigint::BigInt;
use num_integer::Integer as _;
use num_rational::BigRational;
use num_traits::{One as _, Zero as _};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Metadata {
    pub boolean_numerator: Option<bool>,
}
impl Metadata {
    pub fn numerator_text(self, q: &BigRational) -> String {
        match self.boolean_numerator {
            Some(true) => "True".into(),
            Some(false) => "False".into(),
            None => q.numer().to_string(),
        }
    }
    pub fn str(self, q: &BigRational) -> String {
        let numerator = self.numerator_text(q);
        if q.denom().is_one() {
            numerator
        } else {
            format!("{numerator}/{}", q.denom())
        }
    }
    pub fn repr(self, q: &BigRational) -> String {
        format!("MPQ({},{})", self.numerator_text(q), q.denom())
    }
}
#[derive(Clone, Debug)]
pub enum Input {
    Integer(BigInt),
    Boolean(bool),
    Rational(BigRational, Metadata),
    StoredRatio(BigInt, BigInt, Metadata),
    Float(f64),
    String(String),
    Ratio(BigInt, BigInt),
    Other,
}
#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    Type,
    ZeroDivision(String),
    Value(String),
    Overflow(String),
    InvalidLiteral(String),
}
pub type Constructed = (BigRational, Metadata);
pub trait ConstructorHost {
    type Value;
    type Error;
    fn is_none(&self, value: &Self::Value) -> bool;
    fn input(&self, value: &Self::Value, numeric: bool) -> Result<Input, Self::Error>;
    fn error(&self, error: Error) -> Self::Error;
}
pub fn construct_source<H: ConstructorHost>(
    h: &H,
    n: &H::Value,
    d: &H::Value,
) -> Result<Constructed, H::Error> {
    let has_denominator = !h.is_none(d);
    let numerator = h.input(n, !has_denominator)?;
    let denominator = if has_denominator {
        if integer(&numerator).is_none() {
            return Err(h.error(Error::Type));
        }
        Some(h.input(d, false)?)
    } else {
        None
    };
    construct(numerator, denominator).map_err(|error| h.error(error))
}
fn canonical(q: BigRational) -> Constructed {
    (q, Metadata::default())
}
fn integer(input: &Input) -> Option<BigInt> {
    match input {
        Input::Integer(n) => Some(n.clone()),
        Input::Boolean(b) => Some(u8::from(*b).into()),
        _ => None,
    }
}
/// Two-argument construction performs gcd and floor division before the
/// zero-divisor check. One-argument construction stores an int as it is.
pub fn construct(numerator: Input, denominator: Option<Input>) -> Result<Constructed, Error> {
    if let Some(denominator) = denominator {
        let (Some(mut n), Some(mut d)) = (integer(&numerator), integer(&denominator)) else {
            return Err(Error::Type);
        };
        let gcd = n.gcd(&d);
        if gcd.is_zero() {
            return Err(Error::ZeroDivision(
                "integer division or modulo by zero".into(),
            ));
        }
        n /= &gcd;
        d /= gcd;
        if d.is_zero() {
            return Err(Error::ZeroDivision(format!("Zero divisor {n}/{d}")));
        }
        return Ok(canonical(BigRational::new(n, d)));
    }
    Ok(match numerator {
        Input::Boolean(b) => (
            BigRational::from_integer(u8::from(b).into()),
            Metadata {
                boolean_numerator: Some(b),
            },
        ),
        Input::Integer(n) => canonical(BigRational::from_integer(n)),
        Input::Rational(q, source) => (q, source),
        Input::StoredRatio(n, d, source) => {
            if d.is_zero() {
                return Err(Error::Type);
            }
            (BigRational::new(n, d), source)
        }
        Input::Ratio(n, d) => {
            if d.is_zero() {
                return Err(Error::ZeroDivision(format!("Fraction({n}, 0)")));
            }
            canonical(BigRational::new(n, d))
        }
        Input::Float(f) => {
            if f.is_nan() {
                return Err(Error::Value("cannot convert NaN to integer ratio".into()));
            }
            if f.is_infinite() {
                return Err(Error::Overflow(
                    "cannot convert Infinity to integer ratio".into(),
                ));
            }
            canonical(BigRational::from_float(f).expect("finite binary rational"))
        }
        Input::String(s) => canonical(parse_literal(&s)?),
        Input::Other => return Err(Error::Type),
    })
}
// Unicode decimal digit blocks used by Python's Fraction literal grammar.
fn digit(c: char) -> Option<u32> {
    const ZEROES: &[u32] = &[
        0x30, 0x660, 0x6f0, 0x7c0, 0x966, 0x9e6, 0xa66, 0xae6, 0xb66, 0xbe6, 0xc66, 0xce6, 0xd66,
        0xde6, 0xe50, 0xed0, 0xf20, 0x1040, 0x1090, 0x17e0, 0x1810, 0x1946, 0x19d0, 0x1a80, 0x1a90,
        0x1b50, 0x1bb0, 0x1c40, 0x1c50, 0xa620, 0xa8d0, 0xa900, 0xa9d0, 0xa9f0, 0xaa50, 0xabf0,
        0xff10, 0x104a0, 0x10d30, 0x10d40, 0x11066, 0x110f0, 0x11136, 0x111d0, 0x112f0, 0x11450,
        0x114d0, 0x11650, 0x116c0, 0x116d0, 0x116da, 0x11730, 0x118e0, 0x11950, 0x11bf0, 0x11c50,
        0x11d50, 0x11da0, 0x11f50, 0x16130, 0x16a60, 0x16ac0, 0x16b50, 0x16d70, 0x1ccf0, 0x1d7ce,
        0x1d7d8, 0x1d7e2, 0x1d7ec, 0x1d7f6, 0x1e140, 0x1e2f0, 0x1e4f0, 0x1e5f1, 0x1e950, 0x1fbf0,
    ];
    ZEROES
        .iter()
        .find_map(|&zero| (c as u32).checked_sub(zero).filter(|d| *d < 10))
}
fn digits(s: &str) -> Option<String> {
    let mut out = String::new();
    let mut previous_digit = false;
    for c in s.chars() {
        if c == '_' {
            if !previous_digit {
                return None;
            }
            previous_digit = false;
        } else {
            out.push(char::from_digit(digit(c)?, 10)?);
            previous_digit = true;
        }
    }
    (previous_digit && !out.is_empty()).then_some(out)
}
fn signed(s: &str) -> (bool, &str) {
    if let Some(s) = s.strip_prefix('-') {
        (true, s)
    } else {
        (false, s.strip_prefix('+').unwrap_or(s))
    }
}
fn parse_literal(source: &str) -> Result<BigRational, Error> {
    let invalid = || Error::InvalidLiteral(source.into());
    let whitespace = |c: char| c.is_whitespace() || matches!(c, '\u{1c}'..='\u{1f}');
    let (negative, s) = signed(source.trim_matches(whitespace));
    if let Some((n, d)) = s.split_once('/') {
        let n = digits(n.trim_end_matches(whitespace)).ok_or_else(invalid)?;
        let d = digits(d.trim_start_matches(whitespace)).ok_or_else(invalid)?;
        let mut n: BigInt = n.parse().map_err(|_| invalid())?;
        let d: BigInt = d.parse().map_err(|_| invalid())?;
        if negative {
            n = -n;
        }
        if d.is_zero() {
            return Err(Error::ZeroDivision(format!("Fraction({n}, 0)")));
        }
        return Ok(BigRational::new(n, d));
    }
    let (mantissa, exponent) = match s.find(['e', 'E']) {
        Some(index) => {
            let (negative, exp) = signed(&s[index + 1..]);
            let exp: i64 = digits(exp)
                .ok_or_else(invalid)?
                .parse()
                .map_err(|_| invalid())?;
            (&s[..index], if negative { -exp } else { exp })
        }
        None => (s, 0),
    };
    let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let whole = if whole.is_empty() {
        String::new()
    } else {
        digits(whole).ok_or_else(invalid)?
    };
    let fraction = if fraction.is_empty() {
        String::new()
    } else {
        digits(fraction).ok_or_else(invalid)?
    };
    if whole.is_empty() && fraction.is_empty() {
        return Err(invalid());
    }
    let mut n: BigInt = format!("{whole}{fraction}")
        .parse()
        .map_err(|_| invalid())?;
    if negative {
        n = -n;
    }
    let power = exponent - fraction.len() as i64;
    let scale = BigInt::from(10).pow(u32::try_from(power.unsigned_abs()).map_err(|_| invalid())?);
    Ok(if power < 0 {
        BigRational::new(n, scale)
    } else {
        BigRational::from_integer(n * scale)
    })
}

#[cfg(test)]
#[path = "pythonrational/tests.rs"]
mod tests;
