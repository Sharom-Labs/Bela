//! Integral._eval_simplify, SymPy 1.14 integrals.py (BSD-3-Clause,
//! Copyright SymPy Development Team). Keep dispatch separate from scalar simplify.
use crate::build::simplify_settings::SimplifyOpts;
use crate::error::Result;
use crate::expr::{Context, Expr};
use crate::order::sympy_args;

impl Context {
    pub fn integral_eval_simplify(&self, e: &Expr, opts: SimplifyOpts) -> Result<Expr> {
        let factored = self.factor_terms(e, false, false, true);
        if !super::is_integral(&factored) {
            return self.simplify(&factored, opts);
        }
        // Simplify each argument once, not the reconstructed Integral: that
        // would re-enter this hook. The caller's options apply to limits too.
        let args = sympy_args(&factored)
            .iter()
            .map(|arg| self.simplify(arg, opts))
            .collect::<Result<Vec<_>>>()?;
        self.rebuild(factored.node(), args)
    }
}
