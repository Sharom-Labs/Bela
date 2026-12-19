//! Parameter values at which Gosper's antidifference isn't defined.
use super::illegal::undefined;
use super::*;
#[allow(unused_imports)]
use crate::prelude::*;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait SummationsExceptionsContext {
    /// The `(value, condition)` pairs that go before the Gosper sum `r` of
    /// `f`. The antidifference is `f` times a rational function; where the
    /// denominator of that vanishes for a symbol that is also in the
    /// limits, the sum is found again with the value put in.
    /// `(-1)**k*binomial(n, k)` over `0..n` has a multiplier with `n` below,
    /// and the sum is 0 except at `n = 0`.
    fn gosper_exceptions(
        &self,
        f: &Expr,
        i: &Expr,
        a: &Expr,
        b: &Expr,
        r: &Expr,
    ) -> Result<Vec<(Expr, Expr)>>;
}

impl SummationsExceptionsContext for crate::Context {
    fn gosper_exceptions(
        &self,
        f: &Expr,
        i: &Expr,
        a: &Expr,
        b: &Expr,
        r: &Expr,
    ) -> Result<Vec<(Expr, Expr)>> {
        let in_f = self.free_symbols(f);
        let mut shared: Vec<Expr> = [a, b]
            .into_iter()
            .flat_map(|x| self.free_symbols(x))
            .filter(|s| s != i && in_f.contains(s))
            .collect();
        if shared.is_empty() {
            return Ok(vec![]);
        }
        crate::order::ordered(&mut shared);
        shared.dedup();
        let Some(g) = self.gosper_term(f, i)? else {
            return Ok(vec![]);
        };
        let (_, den) = self.fraction(&self.factor(&g, &[])?, false);
        let mut out: Vec<(Expr, Expr)> = vec![];
        for v in shared {
            for factor in self.make_mul_args(&den) {
                if has(&factor, i) || !has(&factor, &v) {
                    continue;
                }
                let Ok(values) = self.solve_univariate(&factor, &v) else {
                    continue;
                };
                for value in values {
                    let eq = self.relational(Compound::Equality, &v, &value)?;
                    if matches!(eq.node(), Node::Special(Special::False)) {
                        continue;
                    }
                    let at = |e: &Expr| self.subs_(e, &v, &value);
                    let sum = self.sum1(&at(f)?, i, &at(a)?, &at(b)?)?;
                    let sum = if crate::build::concrete::is_limits(&sum) {
                        self.limits_doit(&sum, true)?
                    } else {
                        self.doit(&sum)?
                    };
                    let general = at(r)?;
                    if !undefined(&general) && self.sub_(&general, &sum).is_zero() {
                        continue;
                    }
                    if !out.iter().any(|(_, c)| *c == eq) {
                        out.push((sum, eq));
                    }
                }
            }
        }
        Ok(out)
    }
}
