//! The polynomial constructors under [`PolyOpts`]: `_dict_from_expr`,
//! `construct_domain`, `_poly_from_expr` and `_parallel_poly_from_expr`.
#[allow(unused_imports)]
use crate::prelude::*;

use bela_polys::densebasic::dmp_from_dict;
use bela_polys::domain::{Coef, Dom};

use super::PolyOpts;
use crate::Result;
use crate::expr::{Context, Expr, Node};
use crate::number::Integer;
use crate::poly::{PolificationFailed, Poly, monom_usize};

/// `_not_a_coeff(expr)`: `nan` and the infinities.
pub(crate) fn not_a_coeff(e: &Expr) -> bool {
    use crate::expr::Special as S;
    matches!(
        e.node(),
        Node::Special(S::NaN | S::Infinity | S::NegativeInfinity | S::ComplexInfinity)
    )
}

/// Terms as `(monomial, coefficient)` pairs.
type Terms = Vec<(Vec<Integer>, Expr)>;

/// A polynomial, or the expression that has no generators.
type PolyOrFailed = Result<std::result::Result<Poly, Expr>>;

thread_local! {
    /// `_poly_from_expr(e, gens=...)` with otherwise default options: the
    /// solvers (`unrad`, `_tsolve`) build the same polynomials again and
    /// again.
    static POLY_FROM_EXPR: crate::build::memo::Memo<Vec<Expr>, PolyOrFailed> = Default::default();
    /// `Poly(e, *gens)` with otherwise default options.
    static POLY_NEW: crate::build::memo::Memo<Vec<Expr>, Result<Poly>> = Default::default();
}

/// Empty the polynomial-construction memo.
pub(crate) fn clear_memo() {
    crate::build::memo::clear(&POLY_FROM_EXPR);
    crate::build::memo::clear(&POLY_NEW);
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait OptionsConstructContext {
    /// `construct_domain(coeffs, opt=opt)`, or the coefficients converted
    /// to the options' domain.
    fn construct_domain_opts(&self, coeffs: &[Expr], opts: &PolyOpts) -> Result<(Dom, Vec<Coef>)>;
    /// `_parallel_poly_from_expr(exprs, opt)`.
    fn parallel_poly_from_expr_opts(
        &self,
        exprs: &[Expr],
        opts: &PolyOpts,
    ) -> Result<std::result::Result<Vec<Poly>, PolificationFailed>>;
    /// `_parallel_poly_from_expr(exprs, opt)` where `polys[i]` marks the
    /// expressions that were polys (`as_expr()` of them): those are not
    /// expanded before `_parallel_dict_from_expr`. Without generators,
    /// the expressions as expanded so far (`PolificationFailed.exprs`).
    fn parallel_poly_from_expr_mixed(
        &self,
        exprs: &[Expr],
        polys: &[bool],
        opts: &PolyOpts,
    ) -> Result<std::result::Result<Vec<Poly>, Vec<Expr>>>;
    /// `parallel_poly_from_expr(exprs, opt)`: `None` when the expressions
    /// have no generators (`PolificationFailed`).
    fn parallel_poly_from_expr_api(
        &self,
        exprs: &[Expr],
        opts: &PolyOpts,
    ) -> Result<Option<Vec<Poly>>>;
    /// `_poly_from_expr(expr, opt)`: `None` when the expression has no
    /// generators (`PolificationFailed`).
    fn poly_from_expr_api(&self, e: &Expr, opts: &PolyOpts) -> Result<Option<Poly>>;
    /// `Poly(expr, *gens, **args)` for an expression: `Poly._from_expr`,
    /// whose `_dict_from_expr` expands once (`_poly_from_expr` expands
    /// before it as well).
    fn poly_new_opts(&self, e: &Expr, opts: &PolyOpts) -> Result<Poly>;
}

impl OptionsConstructContext for crate::Context {
    fn construct_domain_opts(&self, coeffs: &[Expr], opts: &PolyOpts) -> Result<(Dom, Vec<Coef>)> {
        match &opts.domain {
            Some(k) => {
                let cs = coeffs
                    .iter()
                    .map(|c| self.domain_convert_expr(c, k))
                    .collect::<Result<Vec<_>>>()?;
                Ok((k.clone(), cs))
            }
            None => self.construct_domain_ext(coeffs, opts.field, opts.composite, opts.extension),
        }
    }
    fn parallel_poly_from_expr_opts(
        &self,
        exprs: &[Expr],
        opts: &PolyOpts,
    ) -> Result<std::result::Result<Vec<Poly>, PolificationFailed>> {
        let first = vec![false; exprs.len()];
        Ok(self
            .parallel_poly_from_expr_mixed(exprs, &first, opts)?
            .map_err(|es| PolificationFailed {
                expr: es.into_iter().next().unwrap_or_else(|| self.zero()),
            }))
    }
    fn parallel_poly_from_expr_mixed(
        &self,
        exprs: &[Expr],
        polys: &[bool],
        opts: &PolyOpts,
    ) -> Result<std::result::Result<Vec<Poly>, Vec<Expr>>> {
        self.poly_nc_check(&[], &opts.gens)?;
        // `_parallel_poly_from_expr` expands each expression (not the
        // polys), and `_parallel_dict_from_expr` expands it again: a second
        // expansion can still change it (`(a*b**-oo)**s` -> `a**s/b**(oo*s)`).
        let once: Vec<Expr> = exprs
            .iter()
            .zip(polys)
            .map(|(e, &p)| {
                if opts.expand && !p {
                    self.expand_raising(e)
                } else {
                    Ok(e.clone())
                }
            })
            .collect::<Result<_>>()?;
        let twice: Vec<Expr> = if opts.expand {
            once.iter()
                .map(|e| self.expand_raising(e))
                .collect::<Result<_>>()?
        } else {
            once.clone()
        };
        self.poly_nc_exprs(&twice)?;
        if twice.is_empty() && opts.gens.is_empty() {
            return Ok(Err(once));
        }
        let (reps, gens) = self.dicts_opts(&twice, opts)?;
        if gens.is_empty() {
            return Ok(Err(once));
        }
        if gens
            .iter()
            .any(|g| matches!(g.node(), Node::Func(crate::expr::Func::Piecewise, _)))
        {
            return Err(crate::Error::Polynomial(
                "Piecewise generators do not make sense".into(),
            ));
        }
        Ok(Ok(self.polys_of(reps, gens, opts)?))
    }
    fn parallel_poly_from_expr_api(
        &self,
        exprs: &[Expr],
        opts: &PolyOpts,
    ) -> Result<Option<Vec<Poly>>> {
        Ok(self.parallel_poly_from_expr_opts(exprs, opts)?.ok())
    }
    fn poly_from_expr_api(&self, e: &Expr, opts: &PolyOpts) -> Result<Option<Poly>> {
        Ok(self.poly_from_expr_opts(e, opts)?.ok())
    }
    fn poly_new_opts(&self, e: &Expr, opts: &PolyOpts) -> Result<Poly> {
        if !opts.is_default_but_gens() {
            return self.poly_new_uncached(e, opts);
        }
        crate::build::memo::memoized(&POLY_NEW, 4096, self, e, opts.gens.clone(), || {
            self.poly_new_uncached(e, opts)
        })
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait OptionsConstructContextInternal {
    /// `_parallel_dict_from_expr` after the expansion: the terms of each
    /// expression, and the generators (found when none are given).
    fn dicts_opts(&self, exprs: &[Expr], opts: &PolyOpts) -> Result<(Vec<Terms>, Vec<Expr>)>;
    fn polys_of(&self, reps: Vec<Terms>, gens: Vec<Expr>, opts: &PolyOpts) -> Result<Vec<Poly>>;
    /// `_poly_from_expr(expr, opt)`.
    fn poly_from_expr_opts(
        &self,
        e: &Expr,
        opts: &PolyOpts,
    ) -> Result<std::result::Result<Poly, PolificationFailed>>;
    fn poly_from_expr_uncached(
        &self,
        e: &Expr,
        opts: &PolyOpts,
    ) -> Result<std::result::Result<Poly, PolificationFailed>>;
    fn poly_new_uncached(&self, e: &Expr, opts: &PolyOpts) -> Result<Poly>;
}

impl OptionsConstructContextInternal for crate::Context {
    fn dicts_opts(&self, exprs: &[Expr], opts: &PolyOpts) -> Result<(Vec<Terms>, Vec<Expr>)> {
        if !opts.gens.is_empty() {
            return Ok((
                self.parallel_dict_if_gens_dense(exprs, &opts.gens)?,
                opts.gens.clone(),
            ));
        }
        let mode = opts.coeff_mode();
        Ok(self.parallel_dict_no_gens_ordered(
            exprs,
            &|f| mode.is_coeff(f),
            &opts.wrt,
            &opts.sort,
        ))
    }
    fn polys_of(&self, reps: Vec<Terms>, gens: Vec<Expr>, opts: &PolyOpts) -> Result<Vec<Poly>> {
        let all: Vec<Expr> = reps
            .iter()
            .flat_map(|r| r.iter().map(|(_, c)| c.clone()))
            .collect();
        let (dom, coeffs) = self.construct_domain_opts(&all, opts)?;
        let mut it = coeffs.into_iter();
        Ok(reps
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
            .collect())
    }
    fn poly_from_expr_opts(
        &self,
        e: &Expr,
        opts: &PolyOpts,
    ) -> Result<std::result::Result<Poly, PolificationFailed>> {
        if !opts.is_default_but_gens() {
            return self.poly_from_expr_uncached(e, opts);
        }
        let r =
            crate::build::memo::memoized(&POLY_FROM_EXPR, 4096, self, e, opts.gens.clone(), || {
                Ok(self.poly_from_expr_uncached(e, opts)?.map_err(|f| f.expr))
            });
        Ok(r?.map_err(|expr| PolificationFailed { expr }))
    }
    fn poly_from_expr_uncached(
        &self,
        e: &Expr,
        opts: &PolyOpts,
    ) -> Result<std::result::Result<Poly, PolificationFailed>> {
        self.poly_nc_check(&[], &opts.gens)?;
        let expr = if opts.expand {
            self.expand_raising(e)?
        } else {
            e.clone()
        };
        self.poly_nc_exprs(std::slice::from_ref(&expr))?;
        let ex = if opts.expand {
            self.poly_expand(&expr)
        } else {
            expr.clone()
        };
        let (reps, gens) = self.dicts_opts(std::slice::from_ref(&ex), opts)?;
        if gens.is_empty() {
            return Ok(Err(PolificationFailed { expr }));
        }
        Ok(Ok(self.polys_of(reps, gens, opts)?.pop().unwrap()))
    }
    fn poly_new_uncached(&self, e: &Expr, opts: &PolyOpts) -> Result<Poly> {
        self.poly_nc_check(&[], &opts.gens)?;
        self.poly_nc_exprs(std::slice::from_ref(e))?;
        let ex = if opts.expand {
            self.poly_expand_expanded(self.expand_raising(e)?)
        } else {
            e.clone()
        };
        let (reps, gens) = self.dicts_opts(std::slice::from_ref(&ex), opts)?;
        if gens.is_empty() {
            return Err(crate::error::Error::Polynomial(
                "GeneratorsNeeded: Cannot initialize from 'dict' without generators".into(),
            ));
        }
        Ok(self.polys_of(reps, gens, opts)?.pop().unwrap())
    }
}

/// Reconstruct an existing polynomial under the constructor's generators,
/// domain and field options without inferring a different ground domain.
pub fn from_poly(c: &Context, p: &Poly, opts: &PolyOpts) -> Result<Poly> {
    let mut result = p.clone();
    if !opts.gens.is_empty() && opts.gens != p.gens {
        if opts.gens.len() == p.gens.len() && opts.gens.iter().all(|g| p.gens.contains(g)) {
            let perm: Vec<_> = opts
                .gens
                .iter()
                .map(|g| p.gens.iter().position(|v| v == g).unwrap())
                .collect();
            result = c.poly_reorder(p, &perm);
        } else {
            let mut adjusted = opts.clone();
            adjusted.domain = Some(p.dom.clone());
            adjusted.field = false;
            result = c.poly_new_opts(&c.poly_as_expr(p), &adjusted)?;
        }
    }
    if let Some(domain) = &opts.domain {
        result = c.poly_set_domain(&result, domain)?;
    }
    if opts.field {
        result = c.poly_to_field(&result)?;
    }
    Ok(result)
}
