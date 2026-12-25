//! Expr.equals's numeric self-consistency proof, before minimal_polynomial.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::assume::{Fact, ask};
use crate::build::simplification_options::NsimplifyOpts;
use crate::expr::{Expr, Node};
use crate::ext::solve::{SolveFlags, SolveOutput};
use crate::number::Number;
use crate::settings::SimplifyOpts;
use crate::traverse::post_order;
use crate::{Error, Result};

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait EqualsSurdsContextInternal {
    fn equals_surd_proof(&self, diff: &Expr) -> Result<Option<bool>>;
    fn equals_surd_candidate(&self, diff: &Expr, s: &Expr, surds: &[Expr]) -> Result<Option<bool>>;
}

impl EqualsSurdsContextInternal for crate::Context {
    fn equals_surd_proof(&self, diff: &Expr) -> Result<Option<bool>> {
        let mut surds: Vec<_> = post_order(std::slice::from_ref(diff))
            .into_iter()
            .filter(|e| {
                matches!(e.node(), Node::Pow([b, _])
                if matches!(b.as_number(), Some(Number::Integer(_))))
            })
            .collect();
        // atoms(Pow), sorted by descending integer base.
        surds.sort_by(|a, b| {
            b.args()[0]
                .as_number()
                .unwrap()
                .as_integer()
                .unwrap()
                .cmp(a.args()[0].as_number().unwrap().as_integer().unwrap())
        });
        surds.dedup();
        for s in &surds {
            match super::constant::sample(|| self.equals_surd_candidate(diff, s, &surds)) {
                Ok(Some(value)) => return Ok(Some(value)),
                Ok(None) => {}
                // `except NotImplementedError: pass`
                Err(Error::NotImplemented(_)) => {}
                Err(Error::Unsupported(ref m))
                    if !m.starts_with(crate::recursion::RECURSION_MSG) => {}
                Err(e) => return Err(e),
            }
        }
        Ok(None)
    }
    fn equals_surd_candidate(&self, diff: &Expr, s: &Expr, surds: &[Expr]) -> Result<Option<bool>> {
        let SolveOutput::Exprs(solutions) = crate::ext::solve::solve(
            self,
            vec![diff.clone()],
            true,
            vec![s.clone()],
            true,
            SolveFlags {
                simplify: Some(false),
                ..SolveFlags::default()
            },
        )?
        else {
            return Ok(None);
        };
        if solutions.is_empty() {
            return Ok(None);
        }
        if solutions.contains(s) {
            return Ok(Some(true));
        }
        if solutions
            .iter()
            .all(|e| matches!(e.as_number(), Some(Number::Integer(_))))
            || solutions
                .iter()
                .all(|e| ask(e, Fact::Algebraic) == Some(false))
            || solutions.iter().any(|e| surds.contains(e))
        {
            // That is about algebraic numbers: 6**log(2) may well be equal to
            // a solution that isn't one, or to an integer.
            if !matches!(
                s.args()[1].as_number(),
                Some(Number::Integer(_) | Number::Rational(_))
            ) {
                return Ok(None);
            }
            // Unless it is zero whatever the surd is, as `sqrt(2)*c` with a
            // `c` that is zero.
            for other in [self.rat(5.into(), 7.into()), self.int(3)] {
                if self.has_value_other_than_zero(
                    &self.xreplace_one(diff, &[(s.clone(), other)].into_iter().collect()),
                )? {
                    return Ok(Some(false));
                }
            }
            return Ok(None);
        }
        for value in &solutions {
            let delta = self.sub_(s, value);
            if self.nsimplify(&delta, &NsimplifyOpts::default())?.is_zero()
                && self.simplify(&delta, SimplifyOpts::default())?.is_zero()
            {
                return Ok(Some(true));
            }
        }
        if ask(s, Fact::Real) == Some(true) {
            let opts = NsimplifyOpts {
                constants: vec![s.clone()],
                ..NsimplifyOpts::default()
            };
            for value in &solutions {
                if self.nsimplify(value, &opts)? == *s
                    && self.simplify(value, SimplifyOpts::default())? == *s
                {
                    return Ok(Some(true));
                }
            }
        }
        Ok(None)
    }
}
