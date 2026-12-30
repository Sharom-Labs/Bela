//! `_inverse_laplace_build_rules` and `_inverse_laplace_apply_simple_rules`.
//!
//! Ported from SymPy 1.14 (`sympy/integrals/laplace.py`), Copyright (c)
//! SymPy Development Team, BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;

use super::super::prog::mtch;
use super::Ilt;
use crate::Result;
use crate::assume::{Fact, ask};
use crate::build::matching::Repl;
use crate::expr::{Expr, Func, Special};
use bela_solvers::ode_helpers as u;

/// Fixed dummy indices for the table's `s` and `t` (SymPy builds the
/// table once, `@cacheit`).
const S_INDEX: u64 = 0x494c_545f_7300_0001;
const T_INDEX: u64 = 0x494c_545f_7400_0001;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait TransformsLaplaceInverseRulesContextInternal {
    /// `_inverse_laplace_apply_simple_rules(f, s, t)`.
    fn inverse_laplace_apply_simple_rules(
        &self,
        f: &Expr,
        s: &Expr,
        t: &Expr,
    ) -> Result<Option<Ilt>>;
    /// Whether a row holds for the parameters it was matched with: none has a
    /// vanishing `a` (another row has that function), and `1/gamma(n)` is 0
    /// for the polynomials `s**-n`, whose inverse is an impulse.
    fn ilt_row_holds(&self, m: &Repl, a: &Expr, b: &Expr, c: &Expr) -> bool;
}

impl TransformsLaplaceInverseRulesContextInternal for crate::Context {
    fn ilt_row_holds(&self, m: &Repl, a: &Expr, b: &Expr, c: &Expr) -> bool {
        let known = |w: &Expr, f: Fact| u::get(m, w).is_some_and(|e| ask(&e, f) == Some(true));
        let impulse = |n: &Expr| known(n, Fact::Integer) && known(n, Fact::Nonpositive);
        // `c` is matched in the row of `(s + a)**-c` only, which has `a = 0` too.
        match u::get(m, c) {
            Some(_) => !impulse(c),
            None => !known(a, Fact::Zero) && !impulse(b),
        }
    }
    fn inverse_laplace_apply_simple_rules(
        &self,
        f: &Expr,
        s: &Expr,
        t: &Expr,
    ) -> Result<Option<Ilt>> {
        let tru = self.special(Special::True);
        if f.is_one() {
            return Ok(Some((
                self.func(Func::DiracDelta, std::slice::from_ref(t))?,
                tru,
            )));
        }
        let c = self;
        let s_ = c.dummy(Some("s"), &[], Some(S_INDEX))?;
        let t_ = c.dummy(Some("t"), &[], Some(T_INDEX))?;
        let w = |n: &str| u::wild(c, n, std::slice::from_ref(&s_));
        let (a, b, cw) = (w("a")?, w("b")?, w("c")?);
        let f1 = |f: Func, x: Expr| c.func(f, &[x]);
        let gamma = |x: Expr| f1(Func::Gamma, x);
        let a2 = a.powi(2);
        let rules: Vec<(Expr, Expr)> = vec![
            (&a / &s_, a.clone()),
            (
                &b * (&s_ + &a).pow(&-&cw),
                t_.pow(&(&cw - 1)) * (-(&a * &t_)).exp() / gamma(cw.clone())?,
            ),
            (
                1 / (s_.powi(2) + &a2).powi(2),
                (f1(Func::Sin, &a * &t_)? - &a * &t_ * f1(Func::Cos, &a * &t_)?) / (2 * a.powi(3)),
            ),
            (1 / s_.pow(&b), t_.pow(&(&b - 1)) / gamma(b.clone())?),
            (
                1 / (&s_ * (&s_ + &a).pow(&b)),
                c.func(Func::Lowergamma, &[b.clone(), &a * &t_])? / (a.pow(&b) * gamma(b.clone())?),
            ),
        ];
        let fsubs = self.subs(f, s, &s_)?;
        for (s_dom, t_dom) in rules {
            if let Some(ma) = mtch(self, &fsubs, &s_dom)? {
                if !self.ilt_row_holds(&ma, &a, &b, &cw) {
                    continue;
                }
                let r = self.subs(&u::xreplace(&t_dom, &ma.0)?, &t_, t)?;
                return Ok(Some((self.mul_(vec![self.heaviside1(t)?, r]), tru)));
            }
        }
        Ok(None)
    }
}
