//! `_mexpand(e)` (`sympy/simplify/radsimp.py`):
//! `expand_mul(expand_multinomial(e))`, used across the kernel (radicals,
//! `nthroot`, `minpoly`, series) as well as by simplification.

use super::expand::Hints;
use crate::expr::{Context, Expr};

impl Context {
    /// `_mexpand(e, recursive)`: `expand_mul(expand_multinomial(e))`,
    /// repeated to a fixed point with `recursive`.
    pub fn mexpand_api(&self, e: &Expr, recursive: bool) -> crate::Result<Expr> {
        self.check_all([e])?;
        let mut e = self.mexpand_(e);
        if recursive {
            loop {
                let next = self.mexpand_(&e);
                if next == e {
                    break;
                }
                e = next;
            }
        }
        Ok(e)
    }

    /// `_mexpand(e)`.
    pub fn mexpand_(&self, e: &Expr) -> Expr {
        let only = |mul: bool| Hints {
            deep: true,
            power_base: false,
            power_exp: false,
            mul,
            log: false,
            multinomial: !mul,
            basic: false,
            complex: false,
            trig: false,
            force: false,
            factor: false,
        };
        let m = self.expand_with(e, &only(false));
        self.expand_with(&m, &only(true))
    }
}
