//! `ComplexRootOf` (`CRootOf`, `sympy/polys/rootoftools.py`): an indexed
//! root of a univariate polynomial with rational coefficients.
//!
//! The roots are indexed in SymPy's order: the real roots first, in
//! increasing order, then the complex ones, factor by factor, each
//! factor's sorted by their isolating rectangles with a root's conjugate
//! before it. The node is `CRootOf(expr, index)` with `expr` an
//! irreducible polynomial over `ZZ` in a symbol; its isolating interval is
//! kept in [`cache`] (SymPy's `_reals_cache` and `_complexes_cache`).
#[allow(unused_imports)]
use crate::prelude::*;

pub mod approx;
pub mod cache;
pub mod eq;
pub mod evalf;
mod guided;
pub mod index;
pub mod native_order;
#[cfg(test)]
mod kernel_tests;
mod newton;
pub mod roots;

pub use cache::Key;
pub use evalf::Interval;

use bela_polys::densebasic::Dmp;
use bela_polys::domain::{Coef, Dom};

use crate::error::{Error, Result};
use crate::expr::{Compound, Expr, Node};
use crate::number::Integer;
use crate::poly::Poly;

/// The polynomial a root is taken of: an expression or a `Poly`.
pub enum PolyArg<'a> {
    Expr(&'a Expr),
    Poly(&'a Poly),
}

/// The coefficients of a univariate poly over `ZZ`.
pub(crate) fn key_of(p: &Poly) -> Key {
    match &p.rep {
        Dmp::L(cs) => cs
            .iter()
            .map(|c| match c {
                Coef::Int(i) => i.clone(),
                _ => unreachable!("a poly over ZZ"),
            })
            .collect(),
        Dmp::N(_) => unreachable!("a univariate poly"),
    }
}

/// The poly over `ZZ` in `gen` with coefficients `key`.
pub(crate) fn poly_of(key: &Key, generator: &Expr) -> Poly {
    Poly {
        rep: Dmp::L(key.iter().cloned().map(Coef::Int).collect()),
        gens: vec![generator.clone()],
        dom: Dom::ZZ,
    }
}

pub use crate::ext::polys::is_rootof;

/// The generator of a `CRootOf`'s polynomial: its one symbol.
pub(crate) fn rootof_gen(e: &Expr) -> Option<Expr> {
    crate::traverse::post_order(std::slice::from_ref(e))
        .into_iter()
        .find(|n| matches!(n.node(), Node::Symbol(_)))
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait RootofContext {
    /// `CRootOf(f, x, index, radicals=radicals)`.
    fn crootof_new(
        &self,
        f: PolyArg<'_>,
        x: Option<&Expr>,
        index: i64,
        radicals: bool,
    ) -> Result<Expr> {
        self.crootof_new_index(f, x, &Integer::from(index), radicals)
    }
    /// Validate a caller-supplied index against the polynomial's degree before
    /// converting it to a machine integer.
    fn crootof_new_index(
        &self,
        f: PolyArg<'_>,
        x: Option<&Expr>,
        index: &Integer,
        radicals: bool,
    ) -> Result<Expr>;
    /// `CRootOf._new(poly, index)`: the node, unevaluated.
    fn crootof_raw(&self, poly: &Poly, index: usize) -> Expr;
    /// The `PurePoly` and index of a `CRootOf`.
    fn rootof_parts(&self, e: &Expr) -> Result<(Poly, usize)>;
    /// `_imag_count_of_factor(f)`: the number of imaginary roots of the
    /// irreducible `f`.
    fn rootof_imag_count(&self, f: &Poly) -> Result<usize>;
    /// `CRootOf.clear_cache()`.
    fn rootof_clear_cache(&self);
    /// Whether the `PurePoly` of `f` has entries in `_reals_cache`
    /// (`complex` false) or `_complexes_cache`.
    fn rootof_cached(&self, f: &Poly, complex: bool) -> bool;
}

impl RootofContext for crate::Context {
    fn crootof_new_index(
        &self,
        f: PolyArg<'_>,
        x: Option<&Expr>,
        index: &Integer,
        radicals: bool,
    ) -> Result<Expr> {
        let shown = match f {
            PolyArg::Expr(e) => crate::display::to_str(e),
            PolyArg::Poly(p) => self.poly_str(p),
        };
        let poly = self.rootof_pure_poly(f, x)?;
        if poly.gens.len() != 1 {
            return Err(Error::Polynomial(
                "only univariate polynomials are allowed".into(),
            ));
        }
        if !matches!(poly.gens[0].node(), Node::Symbol(_)) {
            // PurePoly(sin(x) + 1) == PurePoly(x + 1) but the roots of x
            // for each are not the same: issue 8617
            return Err(Error::Polynomial("generator must be a Symbol".into()));
        }
        let degree = self.poly_degree(&poly, 0).unwrap_or(-1);
        if degree <= 0 {
            return Err(Error::Polynomial(format!(
                "Cannot construct CRootOf object for {shown}"
            )));
        }
        let Some(index) = index.to_i64().filter(|&i| i >= -degree && i < degree) else {
            return Err(Error::Index(format!(
                "root index out of [{}, {}] range, got {index}",
                -degree,
                degree - 1
            )));
        };
        let index = if index < 0 { index + degree } else { index } as usize;
        let poly = if poly.dom.is_exact() {
            poly
        } else {
            self.poly_to_exact(&poly)?
        };
        if let Some(roots) = self.rootof_roots_trivial(&poly, radicals)? {
            return Ok(roots[index].clone());
        }
        let (coeff, poly) = self.preprocess_roots(&poly)?;
        if poly.dom != Dom::ZZ {
            return Err(Error::NotImplemented(format!(
                "CRootOf is not supported over {}",
                poly.dom.name()
            )));
        }
        let root = self.rootof_indexed_root(&poly, index, true)?;
        let r = self.rootof_postprocess(&root, &poly.gens[0], radicals)?;
        Ok(self.mul_(vec![coeff, r]))
    }
    fn crootof_raw(&self, poly: &Poly, index: usize) -> Expr {
        crate::install();
        let expr = self.poly_as_expr(poly);
        let i = self.integer(Integer::from(index as i64));
        self.intern(Node::Compound(Compound::CRootOf, vec![expr, i].into()))
    }
    fn rootof_parts(&self, e: &Expr) -> Result<(Poly, usize)> {
        let Node::Compound(Compound::CRootOf, a) = e.node() else {
            return Err(Error::InvalidArgument("not a CRootOf".into()));
        };
        let generator = rootof_gen(&a[0])
            .ok_or_else(|| Error::InvalidArgument("CRootOf of a constant".into()))?;
        let p = self.poly_new_dom(&a[0], &[generator], &Dom::ZZ)?;
        let i = a[1]
            .as_number()
            .and_then(|n| n.as_integer())
            .and_then(Integer::to_i64)
            .ok_or_else(|| Error::InvalidArgument("CRootOf index".into()))?;
        Ok((p, i as usize))
    }
    fn rootof_imag_count(&self, f: &Poly) -> Result<usize> {
        let key = key_of(&self.poly_set_domain(f, &Dom::ZZ)?);
        Ok(index::imag_count(&key))
    }
    fn rootof_clear_cache(&self) {
        cache::clear();
    }
    fn rootof_cached(&self, f: &Poly, complex: bool) -> bool {
        if f.gens.len() != 1 {
            return false;
        }
        match self.poly_set_domain(f, &Dom::ZZ) {
            Ok(p) => cache::contains(&key_of(&p), complex),
            Err(_) => false,
        }
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait RootofContextInternal {
    /// `PurePoly(f, x, greedy=False)`: with no generator given, the
    /// numbers among the inferred generators are coefficients (but not
    /// `nan` or an infinity, which `_not_a_coeff` keeps as generators).
    fn rootof_pure_poly(&self, f: PolyArg<'_>, x: Option<&Expr>) -> Result<Poly>;
    /// `CRootOf._roots_trivial(poly, radicals)`: the linear, quadratic and
    /// binomial cases.
    fn rootof_roots_trivial(&self, f: &Poly, radicals: bool) -> Result<Option<Vec<Expr>>>;
    /// `CRootOf._postprocess_root(root, radicals)`: the root of a factor,
    /// trivial or a `CRootOf`.
    fn rootof_postprocess(
        &self,
        root: &(Key, usize),
        generator: &Expr,
        radicals: bool,
    ) -> Result<Expr>;
    /// `CRootOf(*args)`: the class's constructor (`radicals=False`).
    fn crootof_rebuild(&self, args: &[Expr]) -> Result<Expr>;
    /// `CRootOf._eval_subs`: the root doesn't change, though renaming its
    /// generator gives an equal `PurePoly`.
    fn crootof_eval_subs(&self, e: &Expr, old: &Expr, new: &Expr) -> Expr;
}

impl RootofContextInternal for crate::Context {
    fn rootof_pure_poly(&self, f: PolyArg<'_>, x: Option<&Expr>) -> Result<Poly> {
        match (f, x) {
            (PolyArg::Poly(p), None) => Ok(p.clone()),
            (PolyArg::Poly(p), Some(x)) => {
                self.poly_new(&self.poly_as_expr(p), std::slice::from_ref(x), None)
            }
            (PolyArg::Expr(e), Some(x)) => self.poly_new(e, std::slice::from_ref(x), None),
            (PolyArg::Expr(e), None) => {
                let p = self.poly_new(e, &[], None)?;
                let gens: Vec<Expr> = p
                    .gens
                    .iter()
                    .filter(|g| crate::options::not_a_coeff(g) || !crate::assume::is_number(g))
                    .cloned()
                    .collect();
                if gens.is_empty() {
                    return Err(Error::Polynomial(
                        "GeneratorsNeeded: Cannot initialize from 'dict' without generators".into(),
                    ));
                }
                if gens.len() == p.gens.len() {
                    Ok(p)
                } else {
                    self.poly_new(e, &gens, None)
                }
            }
        }
    }
    fn rootof_roots_trivial(&self, f: &Poly, radicals: bool) -> Result<Option<Vec<Expr>>> {
        let d = self.poly_degree(f, 0).unwrap_or(-1);
        if d == 1 {
            return self.roots_linear(f).map(Some);
        }
        if !radicals {
            return Ok(None);
        }
        if d == 2 {
            return self.roots_quadratic(f).map(Some);
        }
        if self.poly_terms(f).len() == 2 && !self.poly_tc(f).is_zero() {
            return self.roots_binomial(f).map(Some);
        }
        Ok(None)
    }
    fn rootof_postprocess(
        &self,
        root: &(Key, usize),
        generator: &Expr,
        radicals: bool,
    ) -> Result<Expr> {
        let (key, index) = root;
        let poly = poly_of(key, generator);
        if let Some(roots) = self.rootof_roots_trivial(&poly, radicals)? {
            return Ok(roots[*index].clone());
        }
        Ok(self.crootof_raw(&poly, *index))
    }
    fn crootof_rebuild(&self, args: &[Expr]) -> Result<Expr> {
        let index = args[1]
            .as_number()
            .and_then(|n| n.as_integer())
            .and_then(Integer::to_i64)
            .ok_or_else(|| {
                Error::InvalidArgument(format!("expected an integer root index, got {}", args[1]))
            })?;
        self.crootof_new(PolyArg::Expr(&args[0]), None, index, false)
    }
    fn crootof_eval_subs(&self, e: &Expr, old: &Expr, new: &Expr) -> Expr {
        let a = e.args();
        if rootof_gen(&a[0]).as_ref() == Some(old) && matches!(new.node(), Node::Symbol(_)) {
            let expr = self.subs_(&a[0], old, new).unwrap_or_else(|_| a[0].clone());
            return self.intern(Node::Compound(
                Compound::CRootOf,
                vec![expr, a[1].clone()].into(),
            ));
        }
        e.clone()
    }
}
