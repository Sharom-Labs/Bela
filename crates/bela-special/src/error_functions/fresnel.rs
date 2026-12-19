//! The Fresnel integrals `fresnels` and `fresnelc` (`FresnelIntegral`).
#[allow(unused_imports)]
use crate::prelude::*;

use super::super::util::*;
use crate::assume::facts;
use crate::expr::{Expr, Func};

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait ErrorFunctionsFresnelContextInternal {
    /// `FresnelIntegral.eval(z)`.
    fn eval_fresnel(&self, f: Func, z: &Expr) -> Option<Expr>;
}

impl ErrorFunctionsFresnelContextInternal for crate::Context {
    fn eval_fresnel(&self, f: Func, z: &Expr) -> Option<Expr> {
        // Values at positive infinities signs
        // if any were extracted automatically
        if is_oo(z) {
            return Some(self.half());
        }
        if facts(z).zero() == Some(true) {
            return Some(self.zero());
        }
        // Try to pull out factors of -1 and I
        let mut prefact = self.one();
        let mut newarg = z.clone();
        let mut changed = false;
        if let Some(nz) = self.extract_multiplicatively(&newarg, &self.int(-1)) {
            prefact = self.neg_(&prefact);
            newarg = nz;
            changed = true;
        }
        if let Some(nz) = self.extract_multiplicatively(&newarg, &self.i_unit()) {
            let sign = if f == Func::Fresnels { -1 } else { 1 };
            prefact = self.mul_(vec![self.int(sign), self.i_unit(), prefact]);
            newarg = nz;
            changed = true;
        }
        changed.then(|| self.m2(&prefact, &self.sf1(f, &newarg)))
    }
}
