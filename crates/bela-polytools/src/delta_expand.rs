//! Polynomial root expansion for DiracDelta.
use crate::assume::facts;
use crate::build::delta_expand::delta_args;
#[allow(unused_imports)]
use crate::prelude::*;
use crate::traverse::has;
use crate::{Expr, Func, Result};

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait DeltaExpandContext {
    /// `DiracDelta._eval_expand_diracdelta(wrt=x)`: a delta of a polynomial
    /// with simple real roots as a sum of deltas at the roots.
    fn polytools_delta_expand_rule(&self, d: &Expr, x: &Expr) -> Result<Expr>;
}

impl DeltaExpandContext for crate::Context {
    fn polytools_delta_expand_rule(&self, d: &Expr, x: &Expr) -> Result<Expr> {
        let args = delta_args(d);
        if !has(&args[0], x) || args.len() > 1 {
            return Ok(d.clone());
        }
        let Some(p) = self.as_poly_opt(&args[0], std::slice::from_ref(x))? else {
            return Ok(d.clone());
        };
        let roots = self.roots_dict(&p, false)?;
        // A root that isn't known has its share of the mass too.
        let found: usize = roots.iter().map(|(_, m)| *m).sum();
        if self.poly_degree(&p, 0) != i64::try_from(found).ok() {
            return Ok(d.clone());
        }
        let darg = self.func_(Func::Abs, vec![self.diff1(&args[0], x)?]);
        let mut result = vec![];
        for (r, m) in roots {
            if facts(&r).real() == Some(false) || m != 1 {
                return Ok(d.clone());
            }
            let delta = self.func_(Func::DiracDelta, vec![self.sub_(x, &r)]);
            result.push(self.div_(&delta, &self.subs_(&darg, x, &r)?));
        }
        Ok(self.add_(result))
    }
}
