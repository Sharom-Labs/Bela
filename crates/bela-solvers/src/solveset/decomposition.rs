//! `solve_decomposition(f, symbol, domain)`: solving `f = 0` through the
//! decomposition of `f` into simpler functions.
#[allow(unused_imports)]
use crate::prelude::*;
use bela_sets::prelude::ConditionContext as _;
use bela_sets::prelude::FancysetsImagesetContext as _;
#[allow(unused_imports)]
use bela_sets::prelude::*;

use crate::error::{Error, Result};
use crate::expr::{Compound, Expr};
use crate::set_node::is_finiteset;
use crate::set_node::is_imageset;
use crate::set_node::set_kind;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait SolvesetDecompositionContext {
    /// `solve_decomposition(f, symbol, domain)`.
    fn solve_decomposition(&self, f: &Expr, symbol: &Expr, domain: &Expr) -> Result<Expr>;
}

impl SolvesetDecompositionContext for crate::Context {
    fn solve_decomposition(&self, f: &Expr, symbol: &Expr, domain: &Expr) -> Result<Expr> {
        let g_s = self.decompogen(f, symbol)?;
        let mut y_s = self.finite_set(vec![self.zero()], true)?;
        for g in g_s {
            let frange = self.function_range(&g, symbol, domain)?;
            y_s = self.set_intersection(vec![frange, y_s], true)?;
            let mut result = self.empty_set();
            if is_finiteset(&y_s) {
                for y in self.elements(&y_s).to_vec() {
                    let eq = self.relational(Compound::Equality, &g, &y)?;
                    let sols = self.solveset(&eq, symbol, domain)?;
                    if set_kind(&sols) != Some(Compound::ConditionSet) {
                        result = self.union2(&result, &sols)?;
                    }
                }
            } else {
                let isets: Vec<Expr> = if is_imageset(&y_s) {
                    vec![y_s.clone()]
                } else if set_kind(&y_s) == Some(Compound::Union) {
                    y_s.args().to_vec()
                } else if set_kind(&y_s) == Some(Compound::EmptySet) {
                    return Ok(self.empty_set());
                } else {
                    return Err(Error::Unsupported(format!(
                        "solve_decomposition with the values {}",
                        crate::display::to_str(&y_s)
                    )));
                };
                for iset in isets {
                    if !is_imageset(&iset) {
                        return Err(Error::Attribute("object has no attribute 'lamda'".into()));
                    }
                    let lexpr = self.lambda_expr(&iset.args()[0])?;
                    let eq = self.relational(Compound::Equality, &lexpr, &g)?;
                    let new_solutions = self.solveset(&eq, symbol, domain)?;
                    let free: Vec<Expr> = self.free_symbols(&lexpr).into_iter().collect();
                    let dummy_var = free
                        .first()
                        .cloned()
                        .ok_or_else(|| Error::Index("tuple index out of range".into()))?;
                    let base_set = iset.args()[1].clone();
                    let new_exprs = if is_finiteset(&new_solutions) {
                        self.elements(&new_solutions).to_vec()
                    } else if set_kind(&new_solutions) == Some(Compound::Intersection)
                        && is_finiteset(&new_solutions.args()[1])
                    {
                        self.elements(&new_solutions.args()[1]).to_vec()
                    } else {
                        return Err(Error::Unsupported(
                            "solve_decomposition: these solutions".into(),
                        ));
                    };
                    for ne in new_exprs {
                        let l = self.lambda1(&dummy_var, &ne)?;
                        let i = self.imageset_new(&l, vec![base_set.clone()])?;
                        result = self.union2(&result, &i)?;
                    }
                }
            }
            if set_kind(&result) == Some(Compound::EmptySet) {
                let eq = self.relational(Compound::Equality, f, &self.zero())?;
                return self.condition_set(symbol, &eq, domain);
            }
            y_s = result;
        }
        Ok(y_s)
    }
}
