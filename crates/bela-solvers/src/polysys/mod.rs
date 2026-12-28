//! `sympy/solvers/polysys.py`: the solutions of a zero-dimensional
//! polynomial system through Groebner bases (`solve_poly_system`,
//! `solve_biquadratic`, `solve_generic`, `solve_triangulated`).
#[allow(unused_imports)]
use crate::prelude::*;
use bela_polytools::prelude::GroebnerBasisContext as _;
use bela_polytools::prelude::PolyApiContext as _;
use bela_polytools::prelude::PolyApiGcdContext as _;
use bela_polytools::prelude::PolyApiRepresentationContext as _;
use bela_polytools::prelude::PolyConversionContext as _;
use bela_polytools::prelude::PolyFactorizationContext as _;
use bela_polytools::prelude::PolytoolsFactorContext as _;
use bela_polytools::prelude::RootsContext as _;
use bela_polytools::prelude::RootsResultsContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

pub(crate) mod algebraic;
pub mod factor_system;
pub mod generic;
pub mod triangulated;

pub use factor_system::{FactorSet, factor_sets, factor_sets_slow};

use bela_polys::densebasic as db;

use crate::error::{Error, Result};
use crate::expr::{Expr, Node};
use bela_polytools::groebner_basis::MonomOrder;
use bela_polytools::poly::Poly;
use bela_polytools::roots::RootsOpts;

/// The solutions of a system: tuples of values, one per generator.
pub type Solutions = Vec<Vec<Expr>>;

/// `default_sort_key` of a tuple of expressions.
fn tuple_key(t: &[Expr]) -> Vec<crate::order::Key> {
    t.iter().map(crate::order::sort_key).collect()
}

fn sort_solutions(v: &mut Solutions) {
    v.sort_by_cached_key(|t| tuple_key(t));
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait PolysysContext {
    /// `solve_poly_system(seq, *gens)`: `None` for an inconsistent system.
    fn solve_poly_system(&self, seq: &[Expr], gens: &[Expr]) -> Result<Option<Solutions>>;
    /// `solve_poly_system` from `parallel_poly_from_expr`'s polys on.
    fn solve_poly_system_polys(&self, polys: &[Poly], strict: bool) -> Result<Option<Solutions>>;
    /// `solve_biquadratic(f, g, opt)`: `Ok(None)` for `SolveFailed`.
    fn solve_biquadratic(&self, f: &Poly, g: &Poly) -> Result<Option<Option<Solutions>>>;
    /// Public lower-level solver: the root coordinates use opt.gens, which
    /// can differ from the polynomials' Groebner elimination order.
    fn solve_biquadratic_in(
        &self,
        f: &Poly,
        g: &Poly,
        gens: &[Expr],
    ) -> Result<Option<Option<Solutions>>>;
}

impl PolysysContext for crate::Context {
    fn solve_poly_system(&self, seq: &[Expr], gens: &[Expr]) -> Result<Option<Solutions>> {
        let polys = match self.parallel_poly_from_expr(seq, gens)? {
            Ok(p) => p,
            Err(_) => {
                return Err(Error::Polynomial(format!(
                    "ComputationFailed: solve_poly_system({}) failed without generators",
                    seq.len()
                )));
            }
        };
        self.solve_poly_system_polys(&polys, false)
    }
    fn solve_poly_system_polys(&self, polys: &[Poly], strict: bool) -> Result<Option<Solutions>> {
        let gens = polys[0].gens.clone();
        if polys.len() == 2 && gens.len() == 2 {
            let small = polys
                .iter()
                .all(|p| (0..2).all(|i| self.poly_degree(p, i).unwrap_or(0) <= 2));
            if small && let Some(r) = self.solve_biquadratic(&polys[0], &polys[1])? {
                return Ok(r);
            }
        }
        self.solve_generic(polys, &gens, strict)
    }
    fn solve_biquadratic(&self, f: &Poly, g: &Poly) -> Result<Option<Option<Solutions>>> {
        let (f, g) = self.poly_unify(f, g)?;
        self.solve_biquadratic_in(&f, &g, &f.gens)
    }
    fn solve_biquadratic_in(
        &self,
        f: &Poly,
        g: &Poly,
        gens: &[Expr],
    ) -> Result<Option<Option<Solutions>>> {
        let (f, g) = self.poly_unify(f, g)?;
        let basis = self.groebner_of_polys(&[f, g], MonomOrder::Lex)?;
        if basis.len() == 1 && self.poly_is_ground(&basis[0]) {
            return Ok(Some(None));
        }
        if basis.len() != 2 {
            return Ok(None);
        }
        if gens.len() != 2 {
            return Err(Error::InvalidArgument(if gens.len() < 2 {
                format!(
                    "not enough values to unpack (expected 2, got {})",
                    gens.len()
                )
            } else {
                "too many values to unpack (expected 2)".into()
            }));
        }
        let (x, y) = (&gens[0], &gens[1]);
        let (p, q) = (&basis[0], &basis[1]);
        if !self.poly_is_ground(&self.poly_gcd2(p, q)?) {
            return Ok(None);
        }
        let pe = self.poly_as_expr(p);
        let pp = self.poly_new(&pe, std::slice::from_ref(x), None)?;
        let q = self.poly_ltrim(q, 1)?;
        // Without radicals for every root the general solver goes on.
        let all_roots = |f: &Poly| match self.roots_keys(f, true) {
            Err(e) if algebraic::is_unsolvable_factor(&e) => Ok(None),
            r => r.map(Some),
        };
        let (Some(p_roots), Some(q_roots)) = (all_roots(&pp)?, all_roots(&q)?) else {
            return Ok(None);
        };
        let p_roots: Vec<Expr> = p_roots
            .iter()
            .map(|r| self.rcollect(r, y))
            .collect::<Result<_>>()?;
        let mut sols = vec![];
        for qr in &q_roots {
            for pr in &p_roots {
                sols.push(vec![self.subs(pr, y, qr)?, qr.clone()]);
            }
        }
        sort_solutions(&mut sols);
        Ok(Some(Some(sols)))
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait PolysysContextInternal {
    /// `f.ltrim(k)`: the poly in the generators from the `k`th on.
    fn poly_ltrim(&self, f: &Poly, k: usize) -> Result<Poly>;
    /// `f.has_only_gens(*gens)` with the generators' indices.
    fn poly_has_only_gens(&self, f: &Poly, indices: &[usize]) -> bool;
    /// `f.is_ground`.
    fn poly_is_ground(&self, f: &Poly) -> bool;
    /// `list(roots(f, strict=strict).keys())`; `strict` raises
    /// `UnsolvableFactorError` when some roots aren't expressible.
    fn roots_keys(&self, f: &Poly, strict: bool) -> Result<Vec<Expr>>;
    /// `rcollect(expr, var)`.
    fn rcollect(&self, e: &Expr, v: &Expr) -> Result<Expr>;
}

impl PolysysContextInternal for crate::Context {
    fn poly_ltrim(&self, f: &Poly, k: usize) -> Result<Poly> {
        let mut terms = vec![];
        for (m, c) in db::dmp_to_dict(&f.rep, f.gens.len() - 1) {
            if m[..k].iter().any(|&e| e != 0) {
                return Err(Error::Polynomial(format!(
                    "Cannot left trim {}",
                    self.poly_str(f)
                )));
            }
            terms.push((m[k..].to_vec(), c));
        }
        let gens = f.gens[k..].to_vec();
        let rep = db::dmp_from_dict(&terms, gens.len().saturating_sub(1), &f.dom);
        Ok(self.poly_with(rep, gens, f.dom.clone()))
    }
    fn poly_has_only_gens(&self, f: &Poly, indices: &[usize]) -> bool {
        db::dmp_to_dict(&f.rep, f.gens.len() - 1)
            .iter()
            .all(|(m, _)| {
                m.iter()
                    .enumerate()
                    .all(|(i, &e)| e == 0 || indices.contains(&i))
            })
    }
    fn poly_is_ground(&self, f: &Poly) -> bool {
        let u = f.gens.len() - 1;
        db::dmp_to_dict(&f.rep, u)
            .iter()
            .all(|(m, _)| m.iter().all(|&e| e == 0))
    }
    fn roots_keys(&self, f: &Poly, strict: bool) -> Result<Vec<Expr>> {
        let raw = self.roots_poly(f, RootsOpts::default(), true)?;
        let degree = raw.degree;
        let merged = self.roots_merge(raw);
        if strict && merged.iter().map(|(_, k)| *k).sum::<usize>() < degree as usize {
            return Err(Error::Polynomial(
                bela_polytools::roots::UNSOLVABLE_FACTOR.into(),
            ));
        }
        Ok(merged.into_iter().map(|(r, _)| r).collect())
    }
    fn rcollect(&self, e: &Expr, v: &Expr) -> Result<Expr> {
        if e.args().is_empty() || !crate::util::has(e, v) {
            return Ok(e.clone());
        }
        let args = e
            .args()
            .iter()
            .map(|a| self.rcollect(a, v))
            .collect::<Result<Vec<_>>>()?;
        let e = self.rebuild(e.node(), args)?;
        if let Node::Add(_) = e.node() {
            return match self.collect(&e, std::slice::from_ref(v), true, Some(false))? {
                Ok(r) => Ok(r),
                Err(_) => Ok(e),
            };
        }
        Ok(e)
    }
}
