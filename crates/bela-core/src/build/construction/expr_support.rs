//! General expression conversion and checked expansion helpers.
//! Polynomial degree dispatches to polynomial tools rather than series.

use crate::build::num::Coeff;
use crate::error::{Error, Result};
use crate::expr::{Context, Expr};
use crate::number::Number;

pub fn is_number_class(e: &Expr) -> bool {
    Coeff::of(e).is_some_and(|c| c.is_number_class() && !matches!(c, Coeff::Zoo))
}

impl Context {
    /// `int(e)` for an integer-valued number, as `range` needs (a
    /// `TypeError` otherwise).
    pub fn to_int(&self, e: &Expr) -> Result<i64> {
        match e.as_number() {
            Some(Number::Integer(i)) => i
                .to_i64()
                .ok_or_else(|| Error::Type("integer too large".into())),
            _ => Err({
                if std::env::var("BELA_DBG").is_ok() {
                    eprintln!("{}", std::backtrace::Backtrace::force_capture());
                }
                Error::Type(format!("'{e}' object cannot be interpreted as an integer"))
            }),
        }
    }

    /// `e.expand()`, raising a deferred error.
    pub fn expand_r(&self, e: &Expr) -> Result<Expr> {
        let r = self.expand_(e);
        match crate::build::take_deferred_error() {
            Some(e) => Err(e),
            None => Ok(r),
        }
    }

    /// Polynomial degree through the registered polynomial tools.
    pub fn degree_in(&self, e: &Expr, x: &Expr) -> Result<Expr> {
        // Preserve the numeric fast path even without a subsystem installed.
        if e.as_number().is_some() || is_number_class(e) {
            return Ok(if e.is_zero() {
                self.neg_oo()
            } else {
                self.zero()
            });
        }
        crate::ext::polys::polys().degree_in(self, e, x)
    }
}
