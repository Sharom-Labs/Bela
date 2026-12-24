use super::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait PolyRationalContext {
    /// `ratsimp(expr)`: `cancel`, then the numerator reduced modulo the
    /// denominator (`reduced(f, [g], field=True, expand=False)`), as
    /// `Add(*Q) + cancel(r/g)`.
    fn polytools_ratsimp(&self, e: &Expr) -> Result<Expr>;
    /// `together(expr)`: combine over a common denominator, without
    /// expanding.
    fn together(&self, e: &Expr) -> Result<Expr>;
    fn polytools_together_(&self, e: &Expr) -> Expr;
    /// `together(expr, deep, fraction)`.
    fn together_opts(&self, e: &Expr, deep: bool, fraction: bool) -> Result<Expr>;
    fn together_deep(&self, e: &Expr, deep: bool) -> Expr;
}

impl PolyRationalContext for crate::Context {
    fn polytools_ratsimp(&self, e: &Expr) -> Result<Expr> {
        self.check_owned(e)?;
        let c = self.cancel(e, &[])?;
        let (f, g) = self.as_numer_denom(&c);
        let exprs = [f.clone(), g.clone()];
        // `reduced(f, [g], field=True, expand=False)`: _parallel_dict_from_expr
        // rejects noncommutative expressions before looking for generators.
        self.poly_nc_exprs(&exprs)?;
        let (reps, gens) = self.parallel_dict_no_gens(&exprs);
        // `reduced` rejects a Piecewise generator before constructing the
        // ring. Inspect the inferred generators, not nested subexpressions.
        if gens
            .iter()
            .any(|g| matches!(g.node(), Node::Func(crate::Func::Piecewise, _)))
        {
            return Err(Error::Polynomial(
                "Piecewise generators do not make sense".into(),
            ));
        }
        if gens.is_empty() {
            // reduced raises ComputationFailed
            return Ok(self.div_(&f, &g));
        }
        let all: Vec<Expr> = reps
            .iter()
            .flat_map(|r| r.iter().map(|(_, c)| c.clone()))
            .collect();
        let (dom, coeffs) = self.construct_domain_opt(&all, true, None)?;
        let mut it = coeffs.into_iter();
        let polys: Vec<Poly> = reps
            .into_iter()
            .map(|rep| {
                let terms: Vec<_> = rep
                    .into_iter()
                    .map(|(m, _)| (monom_usize(&m), it.next().unwrap()))
                    .collect();
                Poly {
                    rep: dmp_from_dict(&terms, gens.len() - 1, &dom),
                    gens: gens.clone(),
                    dom: dom.clone(),
                }
            })
            .collect();
        let ring = PolyRing::new(
            polys[0].gens.iter().map(expr_gen).collect(),
            polys[0].dom.clone(),
        );
        let pf = SPoly::from_dense(&ring, &polys[0].rep);
        let pg = SPoly::from_dense(&ring, &polys[1].rep);
        let (q, r) = pf.div(&pg).map_err(poly_err)?;
        let q = self.poly_as_expr(&self.poly_per(&polys[0], q.to_dense()));
        let r = self.poly_as_expr(&self.poly_per(&polys[0], r.to_dense()));
        let rest = self.cancel(&self.div_(&r, &g), &[])?;
        Ok(self.add_(vec![q, rest]))
    }
    fn together(&self, e: &Expr) -> Result<Expr> {
        self.check_owned(e)?;
        Ok(self.together_(e))
    }
    fn polytools_together_(&self, e: &Expr) -> Expr {
        self.together_deep(e, false)
    }
    fn together_opts(&self, e: &Expr, deep: bool, fraction: bool) -> Result<Expr> {
        self.check_owned(e)?;
        Ok(self.together_full(e, deep, fraction))
    }
    fn together_deep(&self, e: &Expr, deep: bool) -> Expr {
        self.together_full(e, deep, true)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait PolyRationalContextInternal {
    /// `together(expr, deep=deep, fraction=fraction)`: with `deep`,
    /// function arguments and exponents too.
    fn together_full(&self, e: &Expr, deep: bool, fraction: bool) -> Expr;
}

impl PolyRationalContextInternal for crate::Context {
    fn together_full(&self, e: &Expr, deep: bool, fraction: bool) -> Expr {
        match e.node() {
            Node::Number(_) | Node::Symbol(_) | Node::Special(_) => return e.clone(),
            Node::Func(..) | Node::Apply(..) if !deep => return e.clone(),
            _ => {}
        }
        let combined = || match e.node() {
            Node::Add(_) => {
                let trips = crate::recursion::trips();
                let terms: Vec<Expr> = self
                    .make_add_args(e)
                    .iter()
                    .map(|t| self.together_full(t, deep, fraction))
                    .collect();
                if crate::recursion::trips() != trips {
                    // The result is lost: don't work on it at every level.
                    return e.clone();
                }
                bela_core::ext::simplify_residual::gcd_terms_list(self, &terms, fraction)
            }
            Node::Pow([b, x]) => {
                let x = if deep {
                    self.together_full(x, deep, fraction)
                } else {
                    x.clone()
                };
                self.pow_(&self.together_full(b, deep, fraction), &x)
            }
            _ => {
                // `expr.func(*[_together(arg) for arg in expr.args])`, in
                // SymPy's argument order (float products depend on it).
                let args: Vec<Expr> = crate::order::sympy_args(e)
                    .iter()
                    .map(|a| self.together_full(a, deep, fraction))
                    .collect();
                if args.is_empty() {
                    return e.clone();
                }
                self.rebuild_or_defer(e.node(), args)
            }
        };
        crate::recursion::nested_or(|| e.clone(), combined)
    }
}
