//! `solvify(f, symbol, domain)`: the solutions of `solveset` as a list,
//! one period's worth for a periodic function.
#[allow(unused_imports)]
use crate::prelude::*;
#[allow(unused_imports)]
use bela_sets::prelude::*;

use crate::error::{Error, Result};
use crate::expr::{Compound, Expr};
use crate::set_node::is_finiteset;
use crate::set_node::is_imageset;
use crate::set_node::set_kind;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait SolvesetSolvifyContext {
    /// `solvify(f, symbol, domain)`: `None` when SymPy gives `None`.
    fn solvify_full(&self, f: &Expr, symbol: &Expr, domain: &Expr) -> Result<Option<Vec<Expr>>>;
}

impl SolvesetSolvifyContext for crate::Context {
    fn solvify_full(&self, f: &Expr, symbol: &Expr, domain: &Expr) -> Result<Option<Vec<Expr>>> {
        let solution_set = self.solveset(f, symbol, domain)?;
        match set_kind(&solution_set) {
            Some(Compound::EmptySet) => return Ok(Some(vec![])),
            Some(Compound::ConditionSet) => {
                return Err(Error::NotImplemented(
                    "solveset is unable to solve this equation.".into(),
                ));
            }
            Some(Compound::FiniteSet) => return Ok(Some(self.elements(&solution_set).to_vec())),
            _ => {}
        }
        if let Some(period) = self.periodicity(f, symbol, false)? {
            let iter: Vec<Expr> = if is_imageset(&solution_set) {
                vec![solution_set.clone()]
            } else if set_kind(&solution_set) == Some(Compound::Union)
                && solution_set.args().iter().all(is_imageset)
            {
                solution_set.args().to_vec()
            } else {
                vec![]
            };
            let mut solutions = self.empty_set();
            let iv = self.interval(&self.zero(), &period, false, true)?;
            for s in iter {
                let i = self.intersect2(&s, &iv)?;
                solutions = self.union2(&solutions, &i)?;
            }
            if is_finiteset(&solutions) {
                return Ok(Some(self.elements(&solutions).to_vec()));
            }
            return Ok(None);
        }
        let solution = self.intersect2(&solution_set, domain)?;
        if set_kind(&solution) == Some(Compound::Union) {
            // A region adds no isolated solutions (`solvify` lists those
            // only), but an undecided part may hold some.
            let decided = |a: &Expr| is_finiteset(a) || set_kind(a) == Some(Compound::Interval);
            let parts = solution.args();
            if !parts.iter().any(is_finiteset) || !parts.iter().all(decided) {
                return Ok(None);
            }
            return Ok(Some(
                parts
                    .iter()
                    .filter(|a| is_finiteset(a))
                    .flat_map(|a| self.elements(a).to_vec())
                    .collect(),
            ));
        }
        if is_finiteset(&solution) {
            return Err(Error::Type(
                "unsupported operand type(s) for +=: 'NoneType' and 'FiniteSet'".into(),
            ));
        }
        Ok(None)
    }
}
