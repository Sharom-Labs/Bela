//! `solve_triangulated(polys, *gens, domain=...)`: Gianni-Kalkbrenner
//! back substitution through a lex Groebner basis, with the roots of each
//! univariate polynomial taken in its ground domain.
#[allow(unused_imports)]
use crate::prelude::*;
use bela_polytools::prelude::DomainsContext as _;
use bela_polytools::prelude::GroebnerBasisContext as _;
use bela_polytools::prelude::NumberfieldsContext as _;
use bela_polytools::prelude::PolyApiDomainConversionContext as _;
use bela_polytools::prelude::PolyApiFactorizationContext as _;
use bela_polytools::prelude::PolyApiRepresentationContext as _;
use bela_polytools::prelude::PolyApiTransformsContext as _;
use bela_polytools::prelude::PolyConversionContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use super::{Solutions, sort_solutions};
use crate::error::{Error, Result};
use crate::expr::Expr;
use bela_polys::domain::Dom;
use bela_polytools::groebner_basis::MonomOrder;
use bela_polytools::poly::Poly;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait PolysysTriangulatedContext {
    /// `solve_triangulated(polys, *gens, domain=domain, extension=...)`:
    /// with `extension` the roots of each univariate polynomial are all its
    /// roots (`CRootOf`s), each partial solution carrying the algebraic
    /// field of its values.
    fn solve_triangulated(
        &self,
        polys: &[Expr],
        gens: &[Expr],
        domain: Option<&Dom>,
        extension: bool,
    ) -> Result<Solutions>;
}

impl PolysysTriangulatedContext for crate::Context {
    fn solve_triangulated(
        &self,
        polys: &[Expr],
        gens: &[Expr],
        domain: Option<&Dom>,
        extension: bool,
    ) -> Result<Solutions> {
        let ps = match self.parallel_poly_from_expr(polys, gens)? {
            Ok(p) => p,
            Err(_) => {
                return Err(Error::Polynomial(format!(
                    "ComputationFailed: groebner({}) failed without generators",
                    polys.len()
                )));
            }
        };
        // Without given generators, those found in the polynomials.
        let n = ps.first().map_or(gens.len(), |p| p.gens.len());
        let mut g = self.groebner_of_polys(&ps, MonomOrder::Lex)?;
        g.reverse();
        if !extension && let Some(dom) = domain {
            for p in g.iter_mut() {
                *p = self.poly_set_domain(p, dom)?;
            }
        }
        let solve_univariate = |f: &Poly| -> Result<Vec<Expr>> {
            if extension {
                // `[r for r, _ in f.all_roots(multiple=False, radicals=False)]`
                let mut out: Vec<Expr> = vec![];
                for r in self.rootof_all_roots(f, false)? {
                    if out.last() != Some(&r) {
                        out.push(r);
                    }
                }
                Ok(out)
            } else {
                self.poly_ground_roots(f)
            }
        };
        let Some((last, rest)) = g.split_first() else {
            return Err(Error::Index("list index out of range".into()));
        };
        let f = self.poly_ltrim(last, n - 1)?;
        let dom = f.dom.clone();
        // `(values, dom)` pairs, a set in SymPy (the values of distinct
        // pairs are distinct: each extends a distinct partial solution).
        let mut solutions: Vec<(Vec<Expr>, Dom)> = vec![];
        for zero in solve_univariate(&f)? {
            let d = if extension {
                self.dom_algebraic_field(&dom, &zero)?
            } else {
                dom.clone()
            };
            solutions.push((vec![zero], d));
        }
        // `zip(reversed(gens[:-1]), postfixes(gens[1:]))`
        for k in (0..n - 1).rev() {
            let mut next: Vec<(Vec<Expr>, Dom)> = vec![];
            for (values, dom) in &solutions {
                let mut h_list: Vec<Poly> = vec![];
                let only: Vec<usize> = (k..n).collect();
                for p in rest {
                    let deg = self.poly_degree(p, k);
                    if !self.poly_has_only_gens(p, &only) || deg == Some(0) {
                        continue;
                    }
                    let p = if extension {
                        let u = self
                            .domain_unify(&p.dom, dom, None)
                            .map_err(|e| Error::Polynomial(e.to_string()))?;
                        self.poly_set_domain(p, &u)?
                    } else {
                        p.clone()
                    };
                    let mut h = self.poly_ltrim(&p, k)?;
                    for (j, v) in values.iter().enumerate().rev() {
                        h = match self.poly_eval(&h, j + 1, v)? {
                            Ok(q) => q,
                            Err(_) => unreachable!("the first generator remains"),
                        };
                    }
                    if deg == self.poly_degree(&h, 0) {
                        h_list.push(h);
                    }
                }
                let p = h_list
                    .iter()
                    .min_by_key(|h| self.poly_degree(h, 0).unwrap_or(-1))
                    .ok_or_else(|| {
                        Error::InvalidArgument("min() arg is an empty sequence".into())
                    })?;
                for zero in solve_univariate(p)? {
                    let d = if extension && self.sympy_to_coef(&zero, dom).is_err() {
                        self.dom_algebraic_field(dom, &zero)?
                    } else {
                        dom.clone()
                    };
                    let mut s = vec![zero];
                    s.extend(values.iter().cloned());
                    if !next.iter().any(|(v, _)| *v == s) {
                        next.push((s, d));
                    }
                }
            }
            solutions = next;
        }
        let mut solutions: Solutions = solutions.into_iter().map(|(v, _)| v).collect();
        sort_solutions(&mut solutions);
        Ok(solutions)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait PolysysTriangulatedContextInternal {
    /// `dom.algebraic_field(a)`: the field of `dom`'s generator and `a`.
    fn dom_algebraic_field(&self, dom: &Dom, a: &Expr) -> Result<Dom>;
    /// `list(f.ground_roots().keys())`: the roots of the linear factors.
    fn poly_ground_roots(&self, f: &Poly) -> Result<Vec<Expr>>;
}

impl PolysysTriangulatedContextInternal for crate::Context {
    fn dom_algebraic_field(&self, dom: &Dom, a: &Expr) -> Result<Dom> {
        let mut exts = vec![];
        if let Dom::Alg(k) = dom {
            let an = self.field_algnum(k);
            exts.push(if an.is_primitive() {
                an.root.clone()
            } else {
                self.algnum_as_expr(&an, None)
            });
        }
        exts.push(a.clone());
        Ok(Dom::Alg(self.nf_algebraic_field(&exts, None)?))
    }
    fn poly_ground_roots(&self, f: &Poly) -> Result<Vec<Expr>> {
        let (_, factors) = self.poly_factor_list_pub(f)?;
        let mut out = vec![];
        for (fac, _) in factors {
            if self.poly_degree(&fac, 0) != Some(1) {
                continue;
            }
            let cs = self.poly_all_coeffs(&fac)?;
            let r = self.div(&self.neg_(&cs[1]), &cs[0])?;
            if !out.contains(&r) {
                out.push(r);
            }
        }
        Ok(out)
    }
}
