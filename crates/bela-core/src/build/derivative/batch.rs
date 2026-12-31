//! `[e.diff(v) for e in exprs]` in one differentiation, for the Jacobian
//! of a matrix (`MatrixBase.jacobian`) and its callers.
//!
//! Each result is `e.diff(v)` as SymPy computes it. The expressions share
//! one differentiation scope, so a subexpression they have in common is
//! differentiated once. An undefined-function variable (`q(t)`) is
//! replaced by one dummy in all of them, where `Derivative.__new__`
//! replaces it by a fresh dummy in each: the dummy is substituted back, so
//! no result holds it.
use super::*;

impl Context {
    /// `[e.diff(v) for e in exprs]`, sharing the work between them.
    pub fn diff_each(&self, exprs: &[Expr], v: &Expr) -> Result<Vec<Expr>> {
        for e in exprs {
            self.check(e)?;
        }
        self.check(v)?;
        let _scope = DerivativeSymbolsScope::enter();
        self.diff_each_in_scope(exprs, v)
    }

    /// `[[e.diff(v) for e in exprs] for v in vars]` (a Jacobian's columns),
    /// sharing the work between all of them: what doesn't depend on the
    /// variable (free symbols, hashes, canonical derivatives) is found once
    /// for every column.
    pub fn diff_each_by_each(&self, exprs: &[Expr], vars: &[Expr]) -> Result<Vec<Vec<Expr>>> {
        for e in exprs.iter().chain(vars) {
            self.check(e)?;
        }
        let _scope = DerivativeSymbolsScope::enter();
        vars.iter()
            .map(|v| self.diff_each_in_scope(exprs, v))
            .collect()
    }

    fn diff_each_in_scope(&self, exprs: &[Expr], v: &Expr) -> Result<Vec<Expr>> {
        if let Some(Number::Integer(n)) = v.as_number() {
            // `Derivative(e, n)` reads `n` as a count.
            return Err(Error::InvalidArgument(format!(
                "First variable cannot be a number: {n}"
            )));
        }
        if !is_applied_undef(v) || self.free_symbols(v).is_empty() {
            return exprs.iter().map(|e| self.diff1(e, v)).collect();
        }
        let xi = self.dummy(Some("xi"), &[], None)?;
        scope::stands_for(&xi, v);
        let map: ExprMap<Expr> = [(v.clone(), xi.clone())].into_iter().collect();
        exprs
            .iter()
            .map(
                |e| match crate::recursion::nested(|| self.diff_undef(e, v, &xi, &map))?? {
                    Some(d) => Ok(d),
                    None => self.diff1(e, v),
                },
            )
            .collect()
    }

    /// `e.diff(v)` for an undefined function `v` (with free symbols),
    /// `xi` standing for it: the steps `Derivative.__new__` takes for one
    /// such variable of count 1 (see `derivative_guarded`). `None` where
    /// they differ from that common case (a derivative or an expression
    /// without `_eval_derivative`, or an unevaluated result).
    fn diff_undef(
        &self,
        e: &Expr,
        v: &Expr,
        xi: &Expr,
        map: &ExprMap<Expr>,
    ) -> Result<Option<Expr>> {
        if is_derivative(e)
            || matches!(
                e.node(),
                Node::Compound(Compound::Tuple, _) | Node::Opaque(..)
            )
        {
            return Ok(None);
        }
        // The quick exit for a variable that doesn't appear in e.
        let ex = self.xreplace_one(e, map);
        if !has(&ex, xi) {
            return crate::ext::operations::zero_like(self, e).map(Some);
        }
        if !self.free_symbols(&ex).contains(xi) {
            return self.diff1(&ex, xi).map(Some);
        }
        let Some(obj) = self.eval_derivative_n_times(&ex, xi, &self.one())? else {
            return Ok(None);
        };
        if facts(&obj).zero() == Some(true) {
            return Ok(Some(obj));
        }
        let obj = self.put_back(&obj, xi, v)?;
        self.canonical_derivatives(&obj).map(Some)
    }
}
