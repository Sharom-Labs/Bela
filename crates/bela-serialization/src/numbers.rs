//! Fractions and binary floating-point numbers.

use bela_core::Integer;
use bela_mp::Mpf;
use num_bigint::BigInt;
use num_integer::Integer as _;
use num_rational::BigRational;
use num_traits::{One as _, Signed as _, Zero as _};

use crate::error::{Error, Result};
use crate::primitives::{Input, Output};

/// The largest precision of a floating-point number, in bits: about a
/// million digits.
const PRECISION: u64 = 1 << 22;

/// The most bits of the exponent of a floating-point number.
const EXPONENT: u64 = 1 << 16;

fn check_exponent(e: &BigInt) -> Result<()> {
    if e.bits() > EXPONENT {
        return Err(Error::Limit(
            "a file cannot hold a Float with such a large exponent".into(),
        ));
    }
    Ok(())
}

pub(crate) fn write_fraction(out: &mut Output, q: &BigRational) {
    out.integer(q.numer());
    out.integer(q.denom());
}

/// Whether a fraction is reduced, for numbers whose bits multiply to at most
/// `most`. Larger ones are taken at their word: a common factor there makes
/// a number that is equal to no other, and nothing worse. But a zero has the
/// denominator 1 at any size.
pub(crate) fn is_reduced(p: &BigInt, q: &BigInt, most: u64) -> bool {
    if p.is_zero() || q.is_one() {
        return q.is_one();
    }
    let gcd = || Integer::from_big(p.clone()).gcd(&Integer::from_big(q.clone()));
    p.bits().saturating_mul(q.bits()) > most || gcd().to_i64() == Some(1)
}

/// A reduced fraction whose denominator is at least `least`.
pub(crate) fn read_fraction(input: &mut Input, least: u32) -> Result<BigRational> {
    let (p, q) = (input.integer()?, input.integer()?);
    if q < BigInt::from(least) {
        return Err(Error::damaged("a denominator is too small"));
    }
    if !is_reduced(&p, &q, input.factoring) {
        return Err(Error::damaged("a fraction is not reduced"));
    }
    let work = p.bits().saturating_mul(q.bits());
    // What was too much took no work.
    if work <= input.factoring {
        input.factoring -= work;
    }
    Ok(BigRational::new_raw(p, q))
}

pub(crate) fn write_precision(out: &mut Output, precision: i64) -> Result<()> {
    match u64::try_from(precision) {
        Ok(bits @ 1..=PRECISION) => out.uint(bits),
        _ => {
            return Err(Error::Limit(format!(
                "a file cannot hold a precision of {precision} bits"
            )));
        }
    }
    Ok(())
}

pub(crate) fn read_precision(input: &mut Input) -> Result<i64> {
    match input.uint()? {
        bits @ 1..=PRECISION => Ok(bits as i64),
        0 => Err(Error::damaged("a precision is 0")),
        bits => Err(Error::Limit(format!(
            "a file cannot hold a precision of {bits} bits"
        ))),
    }
}

/// The finite number `x`, as `m * 2^e` with an odd `m`.
pub(crate) fn write_binary(out: &mut Output, x: &Mpf, precision: i64) -> Result<()> {
    let mantissa: BigInt = x.man.clone().into();
    let exponent: BigInt = x.exp.clone().into();
    if mantissa.is_zero() && !exponent.is_zero() {
        return Err(Error::Unsupported(
            "cannot store a Float that is infinite or not a number".into(),
        ));
    }
    if i64::try_from(mantissa.bits()).is_ok_and(|bits| bits > precision) {
        return Err(Error::Limit(
            "a file cannot hold a Float with more digits than its precision".into(),
        ));
    }
    check_exponent(&exponent)?;
    out.integer(&if x.sign == 1 { -mantissa } else { mantissa });
    out.integer(&exponent);
    Ok(())
}

pub(crate) fn read_binary(input: &mut Input, precision: i64) -> Result<Mpf> {
    let (m, e) = (input.integer()?, input.integer()?);
    if m.is_zero() {
        return if e.is_zero() {
            Ok(Mpf::zero())
        } else {
            Err(Error::damaged("a zero has an exponent"))
        };
    }
    check_exponent(&e)?;
    let bits = m.bits() as i64;
    if m.is_even() || bits > precision {
        return Err(Error::damaged("a binary number is not in its only form"));
    }
    Ok(Mpf {
        sign: u8::from(m.is_negative()),
        man: m.abs().into(),
        exp: e.into(),
        bc: bits,
    })
}
