//! `subfactorial` (`sympy/functions/combinatorial/factorials.py`): the
//! number of derangements of `n` items.
//!
//! Ported from SymPy 1.14, Copyright (c) SymPy Development Team,
//! BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;

use num_bigint::BigInt;

use super::util::*;
use crate::assume::{Fact, ask};
use crate::error::Result;
use crate::expr::{Expr, Func, Special};
use crate::number::Number;
use bela_core::rewrite::Target;

/// `subfactorial._eval(n)`: `!n` by the recurrence
/// `!i = (i - 1)*(!(i - 1) + !(i - 2))`.
pub(crate) fn int_subfactorial(n: u64) -> BigInt {
    match n {
        0 => BigInt::from(1),
        1 => BigInt::from(0),
        _ => {
            let (mut z1, mut z2) = (BigInt::from(1), BigInt::from(0));
            for i in 2..=n {
                let next = (&z2 + &z1) * (i - 1);
                z1 = std::mem::replace(&mut z2, next);
            }
            z2
        }
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait FactorialsContextInternal {
    /// `subfactorial.eval(arg)`.
    fn eval_subfactorial(&self, arg: &Expr) -> Option<Expr>;
    /// The `_eval_is_<fact>` handlers of `subfactorial`.
    fn subfactorial_fact(&self, n: &Expr, f: Fact) -> Option<bool>;
    /// The rewrites of `subfactorial(arg)` in terms of `gamma`,
    /// `uppergamma` and `factorial`.
    fn subfactorial_rewrite(&self, arg: &Expr, t: Target) -> Result<Option<Expr>>;
}

impl FactorialsContextInternal for crate::Context {
    fn eval_subfactorial(&self, arg: &Expr) -> Option<Expr> {
        if let Some(Number::Integer(n)) = arg.as_number() {
            if !n.is_negative() {
                return Some(self.big(int_subfactorial(n.to_i64()?.try_into().ok()?)));
            }
        }
        if is_nan(arg) {
            return Some(self.nan());
        }
        if is_oo(arg) {
            return Some(self.special(Special::Infinity));
        }
        None
    }
    fn subfactorial_fact(&self, n: &Expr, f: Fact) -> Option<bool> {
        let t = |g: Fact| ask(n, g) == Some(true);
        match f {
            Fact::Integer | Fact::Nonnegative => {
                (t(Fact::Integer) && t(Fact::Nonnegative)).then_some(true)
            }
            Fact::Even => (t(Fact::Odd) && t(Fact::Nonnegative)).then_some(true),
            Fact::Odd => (t(Fact::Even) && t(Fact::Nonnegative)).then_some(true),
            _ => None,
        }
    }
    fn subfactorial_rewrite(&self, arg: &Expr, t: Target) -> Result<Option<Expr>> {
        let one = self.one();
        let e_inv = self.exp1(&self.neg_(&one));
        let a1 = self.a2(arg, &one);
        Ok(Some(match t {
            // (S.NegativeOne**(arg + 1)*exp(-I*pi*arg)*lowergamma(arg + 1, -1)
            //  + gamma(arg + 1))*exp(-1)
            Target::Gamma { .. } => {
                let s = self.pow_(&self.int(-1), &a1);
                let ex = self.exp1(&self.neg_(&self.m2(&self.i_pi(), arg)));
                let lg = self.sf2(Func::Lowergamma, &a1, &self.int(-1));
                let t = self.mul_(vec![s, ex, lg]);
                self.m2(&self.a2(&t, &self.sf1(Func::Gamma, &a1)), &e_inv)
            }
            // uppergamma(arg + 1, -1)/S.Exp1
            Target::Fn(Func::Uppergamma) => self.div_(
                &self.sf2(Func::Uppergamma, &a1, &self.int(-1)),
                &self.special(Special::E),
            ),
            // factorial(arg)*summation(S.NegativeOne**i/factorial(i), (i, 0, arg))
            Target::Factorial => {
                let i = self.dummy(Some("i"), &[], None)?;
                let f = self.div_(
                    &self.pow_(&self.int(-1), &i),
                    &self.sf1(Func::Factorial, &i),
                );
                let s = self.summation1(&f, &i, &self.zero(), arg)?;
                self.m2(&self.sf1(Func::Factorial, arg), &s)
            }
            _ => return Ok(None),
        }))
    }
}
