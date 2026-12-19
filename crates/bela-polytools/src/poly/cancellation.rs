use super::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// The coefficient of tuple-form `cancel`. The no-generator branch returns
/// symbolic one; cancellation in an inferred ring returns a builtin integer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CancelCoefficient {
    Int(Integer),
    Expr(Expr),
}

/// Tuple cancellation either yields a coefficient and reduced pair, or a
/// symbolic two-tuple after the PolynomialError traversal fallback.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CancelPairResult {
    Cancelled((CancelCoefficient, Expr, Expr), Vec<Expr>),
    Fallback(Expr),
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait PolyCancellationContext {
    fn cancel_pair_result(&self, p: &Expr, q: &Expr, opts: &PolyOpts) -> Result<CancelPairResult>;
    /// `cancel(f)`: `p/q` in lowest terms.
    fn polytools_cancel(&self, e: &Expr, gens: &[Expr]) -> Result<Expr>;
    /// `cancel(f, *gens, **args)`.
    fn cancel_opts(&self, e: &Expr, opts: &PolyOpts) -> Result<Expr>;
    /// `cancel((p, q), *gens, **args)`: `(1, p', q')` in lowest terms, and
    /// the generators.
    #[allow(clippy::type_complexity)]
    fn cancel_pair(
        &self,
        p: &Expr,
        q: &Expr,
        opts: &PolyOpts,
    ) -> Result<((CancelCoefficient, Expr, Expr), Vec<Expr>)>;
}

impl PolyCancellationContext for crate::Context {
    fn cancel_pair_result(&self, p: &Expr, q: &Expr, opts: &PolyOpts) -> Result<CancelPairResult> {
        match self.cancel_pair(p, q, opts) {
            Ok((parts, gens)) => Ok(CancelPairResult::Cancelled(parts, gens)),
            Err(Error::Polynomial(message)) if is_polynomial_error(&message) => {
                // A Tuple has no True commutativity flag: the reference visits
                // its children with default cancellation options, rather than
                // propagating the explicit-generator PolynomialError.
                let pair = self.tuple(&[p.clone(), q.clone()])?;
                Ok(CancelPairResult::Fallback(self.cancel_nc(&pair)?))
            }
            Err(error) => Err(error),
        }
    }

    fn polytools_cancel(&self, e: &Expr, gens: &[Expr]) -> Result<Expr> {
        self.cancel_opts(e, &PolyOpts::with_gens(gens))
    }
    fn cancel_opts(&self, e: &Expr, opts: &PolyOpts) -> Result<Expr> {
        // cancel and its noncommutative branch recurse into each other once
        // per nesting level, as SymPy's Python recursion does.
        let run = || crate::recursion::nested(|| self.cancel_opts_guarded(e, opts))?;
        if !opts.is_default() {
            return run();
        }
        // `simplify` cancels the same subexpressions again and again. An
        // answer that numbered Dummies (masking noncommutative factors)
        // isn't kept: a hit would skip numbering them. Ordering the
        // generators prints them, under the host's integer digit limit.
        let dummies = crate::expr::dummy_count();
        let limit = crate::display::digits::host_limit();
        crate::build::memo::memoized_if(&CANCELED, 8192, self, e, limit, run, |_| {
            crate::expr::dummy_count() == dummies
        })
    }
    #[allow(clippy::type_complexity)]
    fn cancel_pair(
        &self,
        p: &Expr,
        q: &Expr,
        opts: &PolyOpts,
    ) -> Result<((CancelCoefficient, Expr, Expr), Vec<Expr>)> {
        self.check_owned(p)?;
        self.check_owned(q)?;
        match self.parallel_poly_from_expr_opts(&[p.clone(), q.clone()], opts)? {
            Err(_) => Ok((
                (CancelCoefficient::Expr(self.one()), p.clone(), q.clone()),
                vec![],
            )),
            Ok(ps) => {
                let (num, den) = self.cancel_polys(&ps)?;
                Ok((
                    (CancelCoefficient::Int(1.into()), num, den),
                    ps[0].gens.clone(),
                ))
            }
        }
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait PolyCancellationContextInternal {
    /// The `PolynomialError` branch of `cancel` for a noncommutative `f`:
    /// a sum or product cancels its commutative part and each other
    /// argument; anything else, its largest cancellable subexpressions.
    fn cancel_nc(&self, f: &Expr) -> Result<Expr>;
    /// The preorder traversal of `cancel_nc`: cancel `e` if it is an
    /// expression (and skip its arguments), else look inside it.
    fn cancel_nc_visit(&self, e: &Expr, reps: &mut ExprMap<Expr>) -> Result<()>;
    fn cancel_opts_guarded(&self, e: &Expr, opts: &PolyOpts) -> Result<Expr>;
    /// `F.cancel(G)` of two polys, as expressions. SymPy cancels in the
    /// sparse ring (`sring`, `PolyElement.cancel`), which makes the
    /// denominator's leading coefficient canonical.
    fn cancel_polys(&self, ps: &[Poly]) -> Result<(Expr, Expr)>;
}

impl PolyCancellationContextInternal for crate::Context {
    fn cancel_nc(&self, f: &Expr) -> Result<Expr> {
        use crate::build::piecewise_fold::has_piecewise;
        match f.node() {
            Node::Add(_) | Node::Mul(_) => {
                let (c, nc): (Vec<Expr>, Vec<Expr>) = crate::order::sympy_args(f)
                    .into_iter()
                    .partition(|x| crate::assume::commutes(x) && !has_piecewise(x));
                let is_add = matches!(f.node(), Node::Add(_));
                let build = |args: Vec<Expr>| {
                    if is_add {
                        self.add_(args)
                    } else {
                        self.mul_(args)
                    }
                };
                let mut args = vec![self.cancel(&build(c), &[])?];
                for i in nc {
                    args.push(self.cancel(&i, &[])?);
                }
                Ok(build(args))
            }
            _ => {
                let mut reps = ExprMap::default();
                for a in f.args() {
                    self.cancel_nc_visit(a, &mut reps)?;
                }
                Ok(self.xreplace_one(f, &reps))
            }
        }
    }
    fn cancel_nc_visit(&self, e: &Expr, reps: &mut ExprMap<Expr>) -> Result<()> {
        if !not_an_expr(e) {
            match self.cancel(e, &[]) {
                Ok(r) => {
                    reps.insert(e.clone(), r);
                    return Ok(());
                }
                Err(Error::Unsupported(_)) => {}
                Err(err) => return Err(err),
            }
        }
        for a in e.args() {
            self.cancel_nc_visit(a, reps)?;
        }
        Ok(())
    }
    fn cancel_opts_guarded(&self, e: &Expr, opts: &PolyOpts) -> Result<Expr> {
        self.check_owned(e)?;
        if let Some(result) =
            crate::ext::operations::elementwise(self, e, &mut |entry| self.cancel_opts(entry, opts))
        {
            return result;
        }
        // `cancel(f, _signsimp=True)`.
        let e = &self.signsimp(e, true);
        if e.as_number().is_some() || not_an_expr(e) {
            return Ok(e.clone());
        }
        let f = self.factor_terms_r(e, true, false, false, true);
        if crate::build::piecewise_fold::has_piecewise(&f) {
            return self.cancel_nc(&f);
        }
        let (p, q) = self.as_numer_denom(&f);
        if opts.is_default()
            && let Some(result) = self.cancel_monomial_denominator(&p, &q)
        {
            if let Some(error) = crate::build::take_deferred_error() {
                crate::build::defer_error(error.clone());
                return Err(error);
            }
            return Ok(result);
        }
        // `cancel` of a polynomial only collects its terms.
        let mode = if q.is_number() {
            KeptPowers::Any
        } else {
            KeptPowers::Independent
        };
        if opts.is_default() && crate::assume::commutes(&f) && !f.has_opaque() {
            let result = with_kept_powers(mode, || self.cancel_sparse(&f, &p, &q));
            if let Some(error) = crate::build::take_deferred_error() {
                crate::build::defer_error(error.clone());
                return Err(error);
            }
            return result;
        }
        let ps = with_kept_powers(mode, || self.parallel_poly_from_expr_opts(&[p, q], opts));
        if let Some(error) = crate::build::take_deferred_error() {
            // Cancellation is also attempted inside algorithms that catch
            // its Result; they must not swallow a previously deferred error.
            crate::build::defer_error(error.clone());
            return Err(error);
        }
        let ps = match ps {
            Ok(Err(_)) => return Ok(self.expand_(&f)),
            Ok(Ok(ps)) => ps,
            Err(Error::Polynomial(m))
                if is_polynomial_error(&m) && !crate::assume::commutes(&f) =>
            {
                return self.cancel_nc(&f);
            }
            Err(e) => return Err(e),
        };
        let (num, den) = self.cancel_polys(&ps)?;
        self.py_div(&num, &den)
    }
    fn cancel_polys(&self, ps: &[Poly]) -> Result<(Expr, Expr)> {
        let ring = PolyRing::new(ps[0].gens.iter().map(expr_gen).collect(), ps[0].dom.clone());
        let f = SPoly::from_dense(&ring, &ps[0].rep);
        let g = SPoly::from_dense(&ring, &ps[1].rep);
        let (pp, qq) = f.cancel(&g).map_err(poly_err)?;
        let num = self.poly_as_expr(&self.poly_per(&ps[0], pp.to_dense()));
        let den = self.poly_as_expr(&self.poly_per(&ps[0], qq.to_dense()));
        Ok((num, den))
    }
}

#[cfg(test)]
#[path = "cancellation/tests.rs"]
mod tests;
