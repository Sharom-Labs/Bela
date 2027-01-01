//! The side of the negative axis, a branch cut of `log` and of powers, from
//! which an expression comes to it.
#[allow(unused_imports)]
use crate::prelude::*;

use std::cell::RefCell;

use super::leading::Logx;
use super::*;

thread_local! {
    /// The variable that tends to `oo` while the coefficients of a faster one
    /// are looked at, in the method of Gruntz.
    static GROWING: RefCell<Option<Expr>> = const { RefCell::new(None) };
}

pub(super) struct Growing(Option<Expr>);

impl Drop for Growing {
    fn drop(&mut self) {
        GROWING.set(self.0.take());
    }
}

/// Until the result is dropped, `x` is the variable that grows.
pub(super) fn growing(x: &Expr) -> Growing {
    Growing(GROWING.replace(Some(x.clone())))
}

/// The variable that grows, if `e` has it: a leading term of `e` in another
/// variable can depend on it, by [`is_negative`].
pub(super) fn growing_in(e: &Expr) -> Option<Expr> {
    GROWING.with_borrow(Clone::clone).filter(|x| has(e, x))
}

/// Whether a leading coefficient is negative: a number, or `1/x - 1` for an `x`
/// that grows.
pub(super) fn is_negative(c: &Context, coefficient: &Expr) -> bool {
    if negative(coefficient).is_some() {
        return negative(coefficient) == Some(true);
    }
    let Some(x) = growing_in(coefficient) else {
        return false;
    };
    let sign = c.gz_sign(coefficient, &x);
    if sign.is_err() {
        let _ = crate::build::take_pending_error();
    }
    sign.is_ok_and(|sign| sign == c.int(-1))
}

/// Whether `z` with the leading term `leading` is just below the negative axis,
/// though the leading term is on it: `-1/x**2 - I/x`.
pub(super) fn is_below(
    c: &Context,
    z: &Expr,
    leading: &Expr,
    x: &Expr,
    logx: Logx,
    cdir: &Expr,
) -> Result<bool> {
    let unit = c.imaginary_unit();
    if !has(z, &unit) || !is_negative(c, &c.asymptotic_as_coeff_exponent(leading, x)?.0) {
        return Ok(false);
    }
    let z = match logx {
        Some(l) => c.subs1(z, l, &c.log_(x)?)?,
        None => z.clone(),
    };
    Ok(side(c, &z, x, cdir) == Some(-1))
}

/// The sign of the imaginary part of `z(x)` for small positive multiples `x` of
/// `cdir`, if it can be told: 0 where `z` is real.
pub(super) fn side(c: &Context, z: &Expr, x: &Expr, cdir: &Expr) -> Option<i64> {
    let found = (|| -> Result<Option<i64>> {
        let u = c.new_dummy(None, &[(crate::assume::Fact::Positive, true)]);
        let direction = if cdir.is_zero() {
            c.one()
        } else {
            cdir.clone()
        };
        let near = c.subs1(z, x, &c.div_r(&direction, &u)?)?;
        let im = c.expand_r(&c.im_(&c.expand_r(&near)?))?;
        if im.is_zero() {
            return Ok(Some(0));
        }
        if [Func::Im, Func::Re, Func::Arg, Func::Conjugate]
            .iter()
            .any(|f| has_func(&im, *f))
        {
            return Ok(None);
        }
        let sign = c.gz_sign(&im, &u)?;
        Ok([1, 0, -1].into_iter().find(|s| sign == c.int(*s)))
    })();
    if found.is_err() {
        let _ = crate::build::take_pending_error();
    }
    found.ok().flatten()
}
