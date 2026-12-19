//! The `_eval_rewrite_as_<target>` rules of the number sequences (the
//! `Sum` rewrites are Python methods).
#[allow(unused_imports)]
use crate::prelude::*;

use crate::expr::{Expr, Func};
use bela_core::rewrite::Target;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait NumbersRewriteContextInternal {
    /// The rule of `f(*args)` for `t`, or None where the class has none.
    fn comb_number_rewrite(&self, f: Func, args: &[Expr], t: Target)
    -> crate::Result<Option<Expr>>;
}

impl NumbersRewriteContextInternal for crate::Context {
    fn comb_number_rewrite(
        &self,
        f: Func,
        args: &[Expr],
        t: Target,
    ) -> crate::Result<Option<Expr>> {
        let n = &args[0];
        let x = args.get(1);
        Ok(Some(match (f, t) {
            (Func::Fibonacci, Target::Tractable) if x.is_none() => self.fibonacci_as_tractable(n),
            (Func::Fibonacci, Target::Sqrt) if x.is_none() => self.fibonacci_as_sqrt(n),
            (Func::Fibonacci, Target::GoldenRatio) if x.is_none() => {
                self.fibonacci_as_golden_ratio(n)
            }
            (Func::Lucas, Target::Sqrt) => self.lucas_as_sqrt(n),
            (Func::Tribonacci, Target::Sqrt) if x.is_none() => self.tribonacci_as_sqrt(n),
            (Func::Tribonacci, Target::TribonacciConstant) if x.is_none() => {
                self.tribonacci_as_constant(n)
            }
            (Func::Bernoulli, Target::Zeta) => self.bernoulli_as_zeta(n, x)?,
            (Func::Genocchi, Target::Bernoulli) => self.genocchi_as_bernoulli(n, x),
            (Func::Euler, Target::Genocchi) => self.euler_as_genocchi(n, x)?,
            (Func::Andre, Target::Zeta) => self.andre_as_zeta(n),
            // genocchi._eval_rewrite_as_dirichlet_eta: -2*n*dirichlet_eta(1 - n, x)
            (Func::Genocchi, Target::Fn(Func::DirichletEta)) => {
                let x = x.cloned().unwrap_or_else(|| self.one());
                let d = self.func_(Func::DirichletEta, vec![self.sub_(&self.one(), n), x]);
                // (-2*n)*dirichlet_eta(...): -2*n distributes over a sum first
                self.mul_(vec![self.mul_(vec![self.int(-2), n.clone()]), d])
            }
            // andre._eval_rewrite_as_polylog:
            // (-I)**(s+1)*polylog(-s, I) + I**(s+1)*polylog(-s, -I)
            (Func::Andre, Target::Fn(Func::Polylog)) => {
                let i = self.imaginary_unit();
                let mi = self.neg_(&i);
                let s1 = self.add_(vec![n.clone(), self.one()]);
                let pl = |z: &Expr| self.func_(Func::Polylog, vec![self.neg_(n), z.clone()]);
                self.add_(vec![
                    self.mul_(vec![self.pow_(&mi, &s1), pl(&i)]),
                    self.mul_(vec![self.pow_(&i, &s1), pl(&mi)]),
                ])
            }
            _ => return Ok(None),
        }))
    }
}
