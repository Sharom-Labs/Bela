//! Independent scalar integrals on the existing engine pool.

use crate::expr::{Compound, Context, Expr, Node};
use crate::integral::doit::IntegralDoitContext;
use crate::par::IndependentValue;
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

    fn evaluate(&self, c: &Context, hints: &IntegralHints) -> Result<Option<Expr>> {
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
        // Constructors can return a wrapper (for instance around an
        // unevaluated equality) that the scalar binding processes specially.
        if !matches!(integral.node(), Node::Compound(Compound::Integral, _)) {
            return Ok(None);
        }
        if !hints.integrals {
            return Ok(Some(integral));
        }
        if hints.conds == Conds::Piecewise
            && [hints.manual, hints.meijerg, hints.risch, hints.heurisch]
                .iter()
                .all(Option::is_none)
            && let Some(value) = crate::principal_integral(c, &integral)?
        {
            return Ok(Some(value));
        }
        let value = c.integral_doit(&integral, hints)?;
        crate::risch::integrate::confirmed_in(c, value).map(Some)
    }
}

/// A cheap lower bound on the work in one request. Check this before
/// preparing any worker inputs for a batch of small expressions.
pub fn nontrivial(integrand: &Expr) -> bool {
    crate::par::size_at_least(std::slice::from_ref(integrand), 8)
}

pub fn worth_parallelizing(requests: &[IntegralRequest]) -> bool {
    requests.iter().any(|r| nontrivial(&r.integrand))
        || requests
            .iter()
            .any(|r| r.limits.iter().any(|l| l.len() > 1))
}

/// Try scalar jobs on the pool. The caller commits answers in input order
/// and replays any errors or warnings through its normal scalar path.
pub fn try_integrate_many(
    c: &Context,
    requests: &[IntegralRequest],
    hints: &IntegralHints,
) -> Result<Vec<Option<IndependentValue<Expr>>>> {
    crate::install();
    crate::par::try_map_independent(requests, |r| {
        if r.needs_caller() {
            return None;
        }
        r.evaluate(c, hints).ok().flatten()
    })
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
                limits: vec![vec![y.clone()]],
            },
        ];
        let hints = IntegralHints {
            deep: false,
            ..Default::default()
        };
        let n = crate::par::set_thread_override(Some(2));
        let actual = try_integrate_many(&c, &requests, &hints);
        crate::par::set_thread_override(n);
        let actual: Vec<_> = actual?
            .into_iter()
            .map(|value| value.expect("eligible independent request").accept())
            .collect();
        let scalar = requests
            .iter()
            .map(|r| r.evaluate(&c, &hints).map(Option::unwrap))
            .collect::<Result<Vec<_>>>()?;
        assert_eq!(actual, scalar);
        assert_eq!(actual[1], y.powi(3) / c.int(3));
        Ok(())
    }
}
