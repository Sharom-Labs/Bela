//! `Poly`'s methods about its roots that work through other polynomials
//! or numerical checks: `nth_power_roots_poly`, `which_real_roots`,
//! `which_all_roots`, `same_root` and
//! `make_monic_over_integers_by_scaling_roots`.
#[allow(unused_imports)]
use crate::prelude::*;

use bela_polys::domain::Dom;

use crate::Result;
use crate::error::Error;
use crate::expr::Expr;
use crate::number::Number;
use crate::options::PolyOpts;
use crate::poly::Poly;

fn univariate(f: &Poly) -> Result<()> {
    if f.gens.len() != 1 {
        return Err(Error::Polynomial(
            "MultivariatePolynomialError: Must be a univariate polynomial".into(),
        ));
    }
    Ok(())
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait PolytoolsRootsContext {
    /// `Poly.make_monic_over_integers_by_scaling_roots()`: `(g, c)` with
    /// `g` monic over `ZZ` and its roots those of `f` times `c`.
    fn poly_make_monic_over_integers(&self, f: &Poly) -> Result<(Poly, Expr)>;
    /// `Poly.nth_power_roots_poly(n)`: the polynomial whose roots are the
    /// `n`-th powers of the roots of `f`.
    fn poly_nth_power_roots_poly(&self, f: &Poly, n: &Expr) -> Result<Poly>;
    /// `Poly.which_real_roots(candidates)` (`real`) and
    /// `Poly.which_all_roots(candidates)`: the distinct candidates, those
    /// that are not roots dropped (evaluated at doubling precisions) until
    /// no more remain than `f` has roots.
    fn poly_which_roots(&self, f: &Poly, candidates: &[Expr], real: bool) -> Result<Vec<Expr>>;
    /// `Poly.same_root(a, b)`: whether `a` and `b` approximate the same
    /// root, within a third of the root separation bound.
    fn poly_same_root(&self, f: &Poly, a: &Expr, b: &Expr) -> Result<bool>;
}

impl PolytoolsRootsContext for crate::Context {
    fn poly_make_monic_over_integers(&self, f: &Poly) -> Result<(Poly, Expr)> {
        if f.gens.len() != 1 || !matches!(f.dom, Dom::ZZ | Dom::QQ) {
            return Err(Error::InvalidArgument(
                "Polynomial must be univariate over ZZ or QQ.".into(),
            ));
        }
        let lc_one = self.poly_lc(f).is_one();
        if lc_one && f.dom == Dom::ZZ {
            return Ok((f.clone(), self.one()));
        }
        let fm = self.poly_monic(f)?;
        let (c, _) = self.poly_clear_denoms(&fm, false)?;
        let x = self.poly_new(&fm.gens[0], &fm.gens, None)?;
        let cp = self.poly_new(&c, &fm.gens, None)?;
        let (fm, x) = self.poly_unify(&fm, &x)?;
        let (fm, cp) = self.poly_unify(&fm, &cp)?;
        let t = bela_polys::densetools::dup_transform(
            fm.rep.leaf(),
            x.rep.leaf(),
            cp.rep.leaf(),
            &fm.dom,
        );
        let g = self.poly_per(&fm, bela_polys::densebasic::Dmp::L(t));
        Ok((self.poly_to_ring(&g)?, c))
    }
    fn poly_nth_power_roots_poly(&self, f: &Poly, n: &Expr) -> Result<Poly> {
        if f.gens.len() != 1 {
            return Err(Error::Polynomial(
                "MultivariatePolynomialError: must be a univariate polynomial".into(),
            ));
        }
        let n = match n.as_number() {
            Some(Number::Integer(i)) if !i.is_negative() && !i.is_zero() => i.clone(),
            _ => {
                return Err(Error::InvalidArgument(format!(
                    "'n' must an integer and n >= 1, got {}",
                    crate::display::to_str(n)
                )));
            }
        };
        let x = f.gens[0].clone();
        let t = self.dummy(Some("t"), &[], None)?;
        let xn = self.pow_(&x, &self.number(Number::Integer(n)));
        let g = self.poly_new_opts(
            &self.sub_(&xn, &t),
            &PolyOpts::with_gens(&[x.clone(), t.clone()]),
        )?;
        // A root polynomial is only defined up to scaling. Keep the
        // descending-degree representative historically returned by SymPy.
        let (first, second) = if self.poly_degree(f, 0) < self.poly_degree(&g, 0) {
            (&g, f)
        } else {
            (f, &g)
        };
        let r = match self.poly_resultant(first, second)? {
            Ok(r) => r,
            Err(c) => self.poly_new_opts(&c, &PolyOpts::with_gens(std::slice::from_ref(&t)))?,
        };
        Ok(Poly { gens: vec![x], ..r })
    }
    fn poly_which_roots(&self, f: &Poly, candidates: &[Expr], real: bool) -> Result<Vec<Expr>> {
        univariate(f)?;
        let num = if real {
            if !matches!(f.dom, Dom::ZZ | Dom::QQ | Dom::Alg(_)) {
                return Err(Error::NotImplemented(format!(
                    "root counting not supported over {}",
                    f.dom.name()
                )));
            }
            self.poly_count_roots(f, None, None)?
        } else {
            self.poly_degree(f, 0).unwrap_or(0)
        };
        let mut roots: Vec<Expr> = vec![];
        for c in candidates {
            if !roots.contains(c) {
                roots.push(c.clone());
            }
        }
        let fe = self.poly_as_expr(f);
        if fe.is_zero() {
            return Ok(roots);
        }
        let mut prec = 10;
        while roots.len() as i64 > num {
            bela_core::interrupt::check()?;
            // Digits won't tell apart candidates that are the same number.
            if prec > 320 {
                let mut distinct: Vec<Expr> = vec![];
                for r in roots {
                    let mut known = false;
                    for d in &distinct {
                        known = known || self.equals(&r, d)? == Some(true);
                    }
                    if !known {
                        distinct.push(r);
                    }
                }
                if distinct.len() as i64 > num && prec > 10_000 {
                    return Err(Error::NotImplemented(
                        "which candidates are roots could not be determined".into(),
                    ));
                }
                roots = distinct;
            }
            let mut keep = vec![];
            for r in roots {
                let v = self.subs_(&fe, &f.gens[0], &r)?;
                let opts = crate::EvalfOptions {
                    maxn: 2 * prec,
                    ..Default::default()
                };
                let v = self
                    .evalf(&v, prec, &opts)
                    .map_err(|e| Error::InvalidArgument(format!("{e:?}")))?;
                if !self.nonzero_float(&v) {
                    keep.push(r);
                }
            }
            roots = keep;
            prec *= 2;
        }
        Ok(roots)
    }
    fn poly_same_root(&self, f: &Poly, a: &Expr, b: &Expr) -> Result<bool> {
        univariate(f)?;
        if !matches!(f.dom, Dom::ZZ | Dom::QQ | Dom::RR(_) | Dom::CC(_)) {
            return Err(Error::Polynomial(format!(
                "DomainError: Mignotte bound not supported over {}",
                f.dom.name()
            )));
        }
        if self.poly_degree(f, 0).unwrap_or(0) < 2 {
            return Err(Error::Polynomial(
                "Polynomials of degree < 2 have no distinct roots.".into(),
            ));
        }
        let q = self.poly_set_domain(f, &Dom::QQ)?;
        let cs = crate::numberfields::from_coefs(q.rep.leaf().clone());
        self.nf_same_root(&cs, a, b)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait PolytoolsRootsContextInternal {
    /// Whether an evaluated value is a float (or a complex with float
    /// parts) with precision: `abs(v)._prec >= 2` (an undecided zero has
    /// precision 1).
    fn nonzero_float(&self, v: &Expr) -> bool;
}

impl PolytoolsRootsContextInternal for crate::Context {
    fn nonzero_float(&self, v: &Expr) -> bool {
        let float = |e: &Expr| match e.as_number() {
            Some(Number::Float(f)) => Some(f.prec() >= 2),
            _ => None,
        };
        if let Some(nz) = float(v) {
            return nz;
        }
        match self.pure_complex(v) {
            Some((x, y)) => {
                let (x, y) = (x.expr(self), y.expr(self));
                float(&x) == Some(true) || float(&y) == Some(true)
            }
            None => false,
        }
    }
}
