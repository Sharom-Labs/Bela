//! `CRootOf.real_roots(poly)` and `CRootOf.all_roots(poly)` (`_get_roots`),
//! behind `Poly.real_roots()` and `Poly.all_roots()`.
#[allow(unused_imports)]
use crate::prelude::*;

use bela_polys::domain::Dom;

use crate::error::{Error, Result};
use crate::expr::{Expr, Node};
use crate::poly::Poly;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait RootofRootsContext {
    /// `CRootOf.real_roots(poly, radicals)`: the real roots in increasing
    /// order, each repeated by its multiplicity.
    fn rootof_real_roots(&self, poly: &Poly, radicals: bool) -> Result<Vec<Expr>>;
    /// `CRootOf.all_roots(poly, radicals)`: the real roots, then the
    /// complex ones, in `CRootOf`'s order.
    fn rootof_all_roots(&self, poly: &Poly, radicals: bool) -> Result<Vec<Expr>>;
}

impl RootofRootsContext for crate::Context {
    fn rootof_real_roots(&self, poly: &Poly, radicals: bool) -> Result<Vec<Expr>> {
        self.rootof_get_roots(poly, radicals, false)
    }
    fn rootof_all_roots(&self, poly: &Poly, radicals: bool) -> Result<Vec<Expr>> {
        self.rootof_get_roots(poly, radicals, true)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait RootofRootsContextInternal {
    /// `CRootOf._get_roots(method, poly, radicals)`.
    fn rootof_get_roots(&self, poly: &Poly, radicals: bool, all: bool) -> Result<Vec<Expr>>;
    /// `CRootOf._get_roots_alg`: the roots of the lifted polynomial (over
    /// `QQ`), kept when a square-free factor over the algebraic field has
    /// them, each repeated by that factor's multiplicity.
    fn rootof_get_roots_alg(&self, poly: &Poly, radicals: bool, all: bool) -> Result<Vec<Expr>>;
    /// `CRootOf._get_roots_qq`, also for the other domains.
    fn rootof_get_roots_qq(&self, poly: &Poly, radicals: bool, all: bool) -> Result<Vec<Expr>>;
    /// The symbols of a poly's domain (`free_symbols_in_domain`).
    fn poly_domain_symbols(&self, poly: &Poly) -> Vec<Expr>;
}

impl RootofRootsContextInternal for crate::Context {
    fn rootof_get_roots(&self, poly: &Poly, radicals: bool, all: bool) -> Result<Vec<Expr>> {
        if poly.gens.len() != 1 {
            return Err(Error::Polynomial(
                "only univariate polynomials are allowed".into(),
            ));
        }
        // The generator becomes `x`, or a numbered `x` that doesn't clash
        // with the domain's symbols.
        let free: Vec<String> = self
            .poly_domain_symbols(poly)
            .iter()
            .filter_map(|s| match s.node() {
                Node::Symbol(s) => Some(s.name().to_string()),
                _ => None,
            })
            .collect();
        let name = std::iter::once("x".to_string())
            .chain((0..).map(|i| format!("x{i}")))
            .find(|n| !free.contains(n))
            .expect("a free name");
        let poly = self.poly_with_gens(poly, vec![self.symbol(&name)]);
        if matches!(poly.dom, Dom::ZZ_I | Dom::QQ_I | Dom::Alg(_)) {
            return self.rootof_get_roots_alg(&poly, radicals, all);
        }
        self.rootof_get_roots_qq(&poly, radicals, all)
    }
    fn rootof_get_roots_alg(&self, poly: &Poly, radicals: bool, all: bool) -> Result<Vec<Expr>> {
        let roots = self.rootof_get_roots_qq(&self.poly_lift(poly)?, radicals, all)?;
        let mut subroots: Vec<(Expr, usize)> = vec![];
        for (f, m) in self.poly_sqf_list(poly)?.1 {
            for r in self.poly_which_roots(&f, &roots, !all)? {
                match subroots.iter_mut().find(|(s, _)| *s == r) {
                    Some(slot) => slot.1 = m,
                    None => subroots.push((r, m)),
                }
            }
        }
        let mut seen: Vec<Expr> = vec![];
        let mut flat = vec![];
        for r in roots {
            if seen.contains(&r) {
                continue;
            }
            if let Some((_, m)) = subroots.iter().find(|(s, _)| *s == r) {
                flat.extend(std::iter::repeat_n(r.clone(), *m));
                seen.push(r);
            }
        }
        Ok(flat)
    }
    fn rootof_get_roots_qq(&self, poly: &Poly, radicals: bool, all: bool) -> Result<Vec<Expr>> {
        let poly = poly.clone();
        let poly = if poly.dom.is_exact() {
            poly
        } else {
            self.poly_to_exact(&poly)?
        };
        let (coeff, poly) = self.preprocess_roots(&poly)?;
        if poly.dom != Dom::ZZ {
            return Err(Error::NotImplemented(format!(
                "sorted roots not supported over {}",
                poly.dom.name()
            )));
        }
        let raw = if all {
            self.rootof_all_roots_raw(&poly, true)?
        } else {
            self.rootof_real_roots_raw(&poly)?
        };
        raw.iter()
            .map(|r| {
                let root = self.rootof_postprocess(r, &poly.gens[0], radicals)?;
                Ok(self.mul_(vec![coeff.clone(), root]))
            })
            .collect()
    }
    fn poly_domain_symbols(&self, poly: &Poly) -> Vec<Expr> {
        let mut v: Vec<Expr> = vec![];
        for (_, c) in self.poly_terms(poly) {
            v.extend(self.free_symbols(&c));
        }
        v
    }
}
