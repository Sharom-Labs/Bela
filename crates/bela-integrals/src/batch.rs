//! Independent scalar integrals on the existing engine pool.

use crate::expr::{Compound, Context, Expr, Node};
use crate::integral::doit::IntegralDoitContext;
use crate::{Conds, IntegralHints, Result};

/// One scalar integral with its own normalized limits. An empty `limits`
/// infers the variable, just as a scalar call with no explicit limits does.
pub struct IntegralRequest {
    pub integrand: Expr,
    pub limits: Vec<Vec<Expr>>,
}

impl IntegralRequest {
    /// Whether the request touches classes or functions with caller affinity.
    pub fn needs_caller(&self) -> bool {
        std::iter::once(&self.integrand)
            .chain(self.limits.iter().flatten())
            .any(|e| e.needs_host() || crate::has_node(e, |n| matches!(n.node(), Node::Apply(..))))
    }

    pub fn evaluate(&self, c: &Context, hints: &IntegralHints) -> Result<Expr> {
        let limits = if self.limits.is_empty() {
            c.api_limits(&self.integrand, &[])?
        } else {
            self.limits
                .iter()
                .map(|l| c.tuple(l))
                .collect::<Result<_>>()?
        };
        let integral = c.limits_new_evaluate(
            Compound::Integral,
            &self.integrand,
            &limits,
            1,
            crate::parameters::evaluate(),
        )?;
        if !matches!(integral.node(), Node::Compound(Compound::Integral, _)) || !hints.integrals {
            return Ok(integral);
        }
        if hints.conds == Conds::Piecewise
            && [hints.manual, hints.meijerg, hints.risch, hints.heurisch]
                .iter()
                .all(Option::is_none)
            && let Some(value) = crate::principal_integral(c, &integral)?
        {
            return Ok(value);
        }
        c.integral_doit(&integral, hints)
    }
}

/// A cheap lower bound on the work in one request. Check this before
/// preparing any worker inputs for a batch of small expressions.
pub fn nontrivial(integrand: &Expr) -> bool {
    crate::par::size_at_least(std::slice::from_ref(integrand), 8)
}

/// Do not send tiny integrals or caller-only operations to the pool.
pub fn worth_parallelizing(requests: &[IntegralRequest]) -> bool {
    requests.iter().any(|r| nontrivial(&r.integrand))
        && !requests.iter().any(IntegralRequest::needs_caller)
}

/// Try the independent scalar jobs on the pool. A caller with work that
/// requires the host must keep its serial loop; it also replays in order on
/// a speculative task error, warning, or freshly numbered output Dummy.
pub fn try_integrate_many(
    c: &Context,
    requests: &[IntegralRequest],
    hints: &IntegralHints,
) -> Result<Option<Vec<Expr>>> {
    crate::install();
    crate::par::try_map(
        requests,
        || !worth_parallelizing(requests),
        |r| r.evaluate(c, hints).ok(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn batches_independent_limits() -> Result<()> {
        let c = Context::new();
        let x = c.symbol("x");
        let y = c.symbol("y");
        let requests = [
            IntegralRequest {
                integrand: (&x + c.one()).powi(4) + x.powi(7),
                limits: vec![vec![x.clone()]],
            },
            IntegralRequest {
                integrand: y.powi(2),
                limits: vec![vec![y, c.zero(), c.one()]],
            },
        ];
        let hints = IntegralHints {
            deep: false,
            ..Default::default()
        };
        let n = crate::par::set_thread_override(Some(2));
        let actual = try_integrate_many(&c, &requests, &hints);
        crate::par::set_thread_override(n);
        let actual = actual?.expect("eligible independent requests");
        let scalar = requests
            .iter()
            .map(|r| r.evaluate(&c, &hints))
            .collect::<Result<Vec<_>>>()?;
        assert_eq!(actual, scalar);
        assert_eq!(actual[1], c.rat(1.into(), 3.into()));
        Ok(())
    }
}
