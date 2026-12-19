use crate::error::Result;
use crate::expr::{Expr, Func};
#[allow(unused_imports)]
use crate::prelude::*;
use bela_core::rewrite::Target;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait ClassRewriteContextInternal {
    fn function_payload_rewrite(
        &self,
        e: &Expr,
        f: Func,
        args: &[Expr],
        t: Target,
    ) -> Result<Option<Expr>>;
    fn heaviside_as_sign(&self, args: &[Expr]) -> Result<Option<Expr>>;
}

impl ClassRewriteContextInternal for crate::Context {
    fn function_payload_rewrite(
        &self,
        e: &Expr,
        f: Func,
        args: &[Expr],
        t: Target,
    ) -> Result<Option<Expr>> {
        if f.is_comb_number() {
            return self.comb_number_rewrite(f, args, t);
        }
        if f == Func::Harmonic && t == Target::Tractable {
            return Ok(self.harmonic_as_polygamma(&args[0], args.get(1)));
        }
        if matches!(f, Func::DiracDelta | Func::Heaviside)
            && t == Target::Fn(Func::SingularityFunction)
        {
            return self.special_fn_delta_rewrite(e, args);
        }
        match (f, t) {
            (Func::Polygamma, Target::Zeta) => {
                // polygamma._eval_rewrite_as_zeta
                use crate::assume::facts;
                let (n, z) = (&args[0], &args[1]);
                let fx = facts(n);
                if fx.integer() == Some(true) && fx.positive() == Some(true) {
                    let n1 = self.rw_add(n, &self.one());
                    let s = self.pow_(&self.int(-1), &n1);
                    let s = self.rw_mul(&s, &self.rw_func(Func::Factorial, n));
                    return Ok(Some(
                        self.rw_mul(&s, &self.func_(Func::Zeta, vec![n1, z.clone()])),
                    ));
                }
                return Ok(None);
            }
            (Func::Gamma, Target::Tractable) => {
                // gamma._eval_rewrite_as_tractable: exp(loggamma(z))
                let l = self.rw_func(Func::LogGamma, &args[0]);
                return Ok(Some(self.rw_func(Func::Exp, &l)));
            }
            (Func::LogGamma, Target::Intractable) => {
                let g = self.rw_func(Func::Gamma, &args[0]);
                return Ok(Some(self.rw_func(Func::Log, &g)));
            }
            (Func::RisingFactorial | Func::FallingFactorial, Target::Tractable) => {
                // self.rewrite(gamma).rewrite('tractable', deep=True)
                let g = self.rewrite_(e, Target::Gamma { piecewise: true })?;
                return self.rewrite_(&g, Target::Tractable).map(Some);
            }
            (Func::Binomial, Target::Tractable) => {
                // self._eval_rewrite_as_gamma(n, k).rewrite('tractable')
                let g = self
                    .comb_rule(Func::Binomial, args, Target::Gamma { piecewise: true })?
                    .expect("binomial as gamma");
                return self.rewrite_(&g, Target::Tractable).map(Some);
            }
            (
                f,
                Target::Gamma { .. }
                | Target::Factorial
                | Target::Binomial
                | Target::RisingFactorial
                | Target::FallingFactorial,
            ) => return self.comb_rule(f, args, t),
            (Func::Factorial | Func::Catalan, Target::Product) => self.comb_as_product(f, &args[0]),
            (Func::Heaviside | Func::DiracDelta, Target::Piecewise) => {
                self.distribution_piecewise_rule(f, args)
            }
            (Func::Heaviside, Target::Sign) => self.heaviside_as_sign(args),
            _ => Ok(None),
        }
    }
    fn heaviside_as_sign(&self, args: &[Expr]) -> Result<Option<Expr>> {
        use crate::expr::Compound;
        let a = &args[0];
        let real = || crate::assume::ask(a, crate::assume::Fact::ExtendedReal) == Some(true);
        let zero = self.zero();
        let tt = self.boolean(true);
        Ok(Some({
            // Heaviside._eval_rewrite_as_sign
            if !real() {
                return Ok(None);
            }
            let h0 = &args[1];
            let s = self.div_(
                &self.rw_add(&self.rw_func(Func::Sign, a), &self.one()),
                &self.int(2),
            );
            let h00 = self.func_(Func::Heaviside, vec![zero.clone(), h0.clone()]);
            let pw1 = self.rw_piecewise(
                vec![
                    (s.clone(), self.relational(Compound::Unequality, a, &zero)?),
                    (h00.clone(), tt.clone()),
                ],
                true,
            )?;
            self.rw_piecewise(
                vec![
                    (
                        s,
                        self.relational(Compound::Equality, &h00, &self.rw_half())?,
                    ),
                    (pw1, tt),
                ],
                true,
            )?
        }))
    }
}
