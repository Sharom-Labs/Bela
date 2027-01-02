//! The principal values of functions on their branch cuts, for arguments that
//! certainly lie on an axis. An enclosure that only overlaps a cut has none.
use crate::Result;
use bela_ball::{Ball, ComplexBall as C, Precision};
use bela_core::Func;

/// Whether `x` is a negative number.
pub(crate) fn is_negative(x: &C) -> Result<bool> {
    Ok(x.im.is_exact()
        && x.im.midpoint().is_zero()
        && crate::ball_sign(&x.re)? == crate::Sign::Negative)
}

fn log(x: &C, p: Precision) -> Result<C> {
    if !is_negative(x)? {
        return Ok(x.log(p)?);
    }
    Ok(C {
        re: x.re.neg().log(p)?,
        im: Ball::pi(p)?,
    })
}

fn sqrt(x: &C, p: Precision) -> Result<C> {
    if is_negative(x)? {
        return Ok(C::root_of_negative(&x.re, 2, p)?);
    }
    Ok(x.sqrt(p)?)
}

/// `(log(1 + x) - log(1 - x))/2`.
fn atanh(x: &C, p: Precision) -> Result<C> {
    let one = C::integer(1)?;
    let difference = log(&one.add(x, p)?, p)?.sub(&log(&one.sub(x, p)?, p)?, p)?;
    Ok(difference.scale(&Ball::rational(1.into(), 2.into(), p)?, p)?)
}

/// `atanh(I*x)/I`.
fn atan(x: &C, p: Precision) -> Result<C> {
    let i = C::i()?;
    Ok(atanh(&x.mul(&i, p)?, p)?.mul(&i.neg(), p)?)
}

/// The value of an inverse function at a point where its formula takes a
/// logarithm or a root of a negative number; `None` for the other functions.
pub(crate) fn inverse(f: Func, x: &C, p: Precision) -> Result<Option<C>> {
    let one = C::integer(1)?;
    Ok(Some(match f {
        Func::Log => log(x, p)?,
        Func::Arg => C::real(log(x, p)?.im)?,
        Func::Atanh => atanh(x, p)?,
        Func::Acoth => atanh(&one.div(x, p)?, p)?,
        Func::Atan => atan(x, p)?,
        Func::Acot => atan(&one.div(x, p)?, p)?,
        Func::Asinh => {
            let root = sqrt(&x.mul(x, p)?.add(&one, p)?, p)?;
            log(&x.add(&root, p)?, p)?
        }
        Func::Acosh => {
            let root = sqrt(&x.sub(&one, p)?, p)?.mul(&sqrt(&x.add(&one, p)?, p)?, p)?;
            log(&x.add(&root, p)?, p)?
        }
        _ => return Ok(None),
    }))
}
