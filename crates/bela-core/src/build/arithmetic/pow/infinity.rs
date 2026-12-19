//! `Infinity._eval_power`, including its numerical-exponent fallback.
//! Ported from SymPy 1.14, Copyright (c) SymPy Development Team, BSD-3-Clause.

use crate::assume::facts;
use crate::build::evalf::{EvalfError, EvalfOptions};
use crate::error::Error;
use crate::expr::{Context, Expr, Special};

impl Context {
    pub(super) fn infinity_base_power(&self, exponent: &Expr) -> Option<Expr> {
        let f = facts(exponent);
        if f.extended_positive() == Some(true) {
            return Some(self.special(Special::Infinity));
        }
        if f.extended_negative() == Some(true) {
            return Some(self.zero());
        }
        if matches!(
            exponent.node(),
            crate::expr::Node::Special(Special::NaN | Special::ComplexInfinity)
        ) {
            return Some(self.nan());
        }
        if f.extended_real() != Some(false) || !crate::assume::is_number(exponent) {
            return None;
        }
        let real = self.re_(exponent);
        let real_facts = facts(&real);
        if real_facts.positive() == Some(true) {
            return Some(self.zoo());
        }
        if real_facts.negative() == Some(true) {
            return Some(self.zero());
        }
        if real_facts.zero() == Some(true) {
            return Some(self.nan());
        }
        // The sign of re(exponent) can be undecidable symbolically even
        // though evalf computes it. Retry the same power at default precision,
        // as Infinity._eval_power does, rather than leaving oo**exponent raw.
        let approximate = match self.evalf(exponent, 15, &EvalfOptions::default()) {
            Ok(value) => value,
            Err(error) => {
                crate::build::defer_error(match error {
                    EvalfError::Value(m) => Error::InvalidArgument(m),
                    EvalfError::Type(m) => Error::Type(m),
                    EvalfError::Unsupported(m)
                    | EvalfError::NotImplemented(m)
                    | EvalfError::PrecisionExhausted(m) => Error::Unsupported(m),
                });
                return Some(self.nan());
            }
        };
        // An unchanged numerical approximation can otherwise recurse on the
        // native stack. Bound the retry just like the other recursive ports.
        Some(
            crate::recursion::nested(|| self.pow_(&self.special(Special::Infinity), &approximate))
                .unwrap_or_else(|error| {
                    crate::build::defer_error(error);
                    self.nan()
                }),
        )
    }
}
