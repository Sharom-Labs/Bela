//! SymPy's `GroebnerBasis` (`sympy.polys.polytools`) over polys: the
//! reduced Groebner basis for a monomial order (`bela_polys::groebnertools`),
//! `reduced`'s division by several polys, `is_zero_dimensional` and the
//! `fglm` change of order. The Python `GroebnerBasis` and the C API's
//! `groebner` both run these.
#[allow(unused_imports)]
use crate::prelude::*;

use std::sync::Arc;

use bela_polys::domain::{Dom, PolyError};
use bela_polys::groebnertools::{self as gt, Method};
use bela_polys::orderings::MonomialOrder;
use bela_polys::rings::{PolyRing, SPoly};

use crate::bridge::expr_gen;
use crate::error::Error;
use crate::expr::{Context, Expr};
use crate::poly::Poly;

/// An error of the Groebner functions: a bela error, or one of the
/// polynomial algorithms (which bindings raise as SymPy's exception).
#[derive(Debug)]
pub enum GroebnerError {
    Core(Error),
    Poly(PolyError),
}

impl From<Error> for GroebnerError {
    fn from(e: Error) -> Self {
        GroebnerError::Core(e)
    }
}

impl From<PolyError> for GroebnerError {
    fn from(e: PolyError) -> Self {
        GroebnerError::Poly(e)
    }
}

impl From<GroebnerError> for Error {
    fn from(e: GroebnerError) -> Self {
        match e {
            GroebnerError::Core(e) => e,
            GroebnerError::Poly(PolyError::NotImplemented(m)) => Error::NotImplemented(m),
            GroebnerError::Poly(e) => crate::poly::poly_err(e),
        }
    }
}

pub type GResult<T> = std::result::Result<T, GroebnerError>;

/// The `method` option, or `polyconfig`'s `groebner` default.
pub fn groebner_method(name: Option<&str>) -> GResult<Method> {
    let name = match name {
        Some(m) => m.to_string(),
        None => bela_polys::polyconfig::string("groebner"),
    };
    Ok(Method::from_name(&name)?)
}

/// A reduced Groebner basis: its polys, generators, domain and order.
#[derive(Clone, Debug)]
pub struct GroebnerBasis {
    pub basis: Vec<Poly>,
    pub gens: Vec<Expr>,
    pub dom: Dom,
    pub order: MonomialOrder,
}

/// The ring of the generators, the domain and the order.
fn ring(gens: &[Expr], dom: &Dom, order: MonomialOrder) -> Arc<PolyRing> {
    PolyRing::with_order(gens.iter().map(expr_gen).collect(), dom.clone(), order)
}

fn to_ring(c: &Context, p: &Poly, r: &Arc<PolyRing>) -> GResult<SPoly> {
    let p = c.poly_set_domain(p, &r.dom)?;
    Ok(SPoly::from_dense(r, &p.rep))
}

fn from_ring(p: &SPoly, gens: &[Expr]) -> Poly {
    Poly {
        rep: p.to_dense(),
        gens: gens.to_vec(),
        dom: p.ring.dom.clone(),
    }
}

impl GroebnerBasis {
    /// Whether the ideal is zero-dimensional: each generator has a pure
    /// power among the leading monomials.
    pub fn is_zero_dimensional(&self) -> bool {
        let r = ring(&self.gens, &self.dom, self.order);
        let mut seen = vec![false; self.gens.len()];
        for p in &self.basis {
            let lm = SPoly::from_dense(&r, &p.rep).lm();
            let vars: Vec<usize> = (0..lm.len()).filter(|&i| lm[i] > 0).collect();
            if let [i] = vars[..] {
                seen[i] = true;
            }
        }
        seen.iter().all(|&s| s)
    }

    /// `G.fglm(order)`: the basis for another order, of a zero-dimensional
    /// ideal (`None` for the same order: the basis itself).
    pub fn fglm(&self, c: &Context, to: MonomialOrder) -> GResult<Option<GroebnerBasis>> {
        if to == self.order {
            return Ok(None);
        }
        if !self.is_zero_dimensional() {
            return Err(PolyError::NotImplemented(
                "Cannot convert Groebner bases of ideals with positive dimension".into(),
            )
            .into());
        }
        let field = self.dom.get_field();
        let r = ring(&self.gens, &field, self.order);
        let polys = self
            .basis
            .iter()
            .map(|p| to_ring(c, p, &r))
            .collect::<GResult<Vec<_>>>()?;
        let g = gt::matrix_fglm(&polys, &r, to)?;
        let mut basis: Vec<Poly> = g.iter().map(|p| from_ring(p, &self.gens)).collect();
        if !self.dom.is_field() {
            basis = basis
                .iter()
                .map(|p| Ok(c.poly_clear_denoms(p, true)?.1))
                .collect::<GResult<_>>()?;
        }
        let dom = basis
            .first()
            .map(|p| p.dom.clone())
            .unwrap_or_else(|| self.dom.clone());
        Ok(Some(GroebnerBasis {
            basis,
            gens: self.gens.clone(),
            dom,
            order: to,
        }))
    }

    /// `G.reduce(f, auto)`: `(Q, r)` with `f = sum(Q*G) + r`, `f` over the
    /// basis's generators and domain.
    pub fn reduce(&self, c: &Context, f: &Poly, auto: bool) -> GResult<(Vec<Poly>, Poly)> {
        c.groebner_divide(f, &self.basis, self.order, auto)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait GroebnerContext {
    /// `GroebnerBasis(F, ...)` of polys with the same generators and
    /// domain (`parallel_poly_from_expr`'s); no polys give the empty basis
    /// of `gens` over `ZZ`.
    fn groebner_basis_of(
        &self,
        polys: &[Poly],
        gens: Vec<Expr>,
        order: MonomialOrder,
        method: Method,
    ) -> GResult<GroebnerBasis>;
    /// `Q, r = f.div(G)` (`reduced`): over the field of a ring domain with
    /// `auto`, retracted to the ring when the results are over it.
    fn groebner_divide(
        &self,
        f: &Poly,
        g: &[Poly],
        order: MonomialOrder,
        auto: bool,
    ) -> GResult<(Vec<Poly>, Poly)>;
}

trait NonfiniteGroebner {
    /// For an `EX` system with an infinite or undefined coefficient: whether
    /// a nonzero constant generator makes the ideal the whole ring (SymPy's
    /// unit basis, its coefficient ring being a field here). `None` for
    /// finite coefficients.
    fn nonfinite_groebner(&self, polys: &[Poly], dom: &Dom) -> GResult<Option<bool>>;
}

impl NonfiniteGroebner for crate::Context {
    fn nonfinite_groebner(&self, polys: &[Poly], dom: &Dom) -> GResult<Option<bool>> {
        use crate::expr::{Node, Special};
        if !dom.is_ex() {
            return Ok(None);
        }
        let mut nonfinite = false;
        let mut unit = false;
        for p in polys {
            let terms = self.poly_terms(p);
            nonfinite |= terms.iter().any(|(_, c)| {
                crate::traverse::post_order(std::slice::from_ref(c))
                    .iter()
                    .any(|e| {
                        matches!(
                            e.node(),
                            Node::Special(
                                Special::Infinity
                                    | Special::NegativeInfinity
                                    | Special::ComplexInfinity
                                    | Special::NaN
                            )
                        )
                    })
            });
            unit |=
                matches!(terms.as_slice(), [(m, c)] if m.iter().all(|e| *e == 0) && !c.is_zero());
        }
        Ok(nonfinite.then_some(unit))
    }
}

impl GroebnerContext for crate::Context {
    fn groebner_basis_of(
        &self,
        polys: &[Poly],
        gens: Vec<Expr>,
        order: MonomialOrder,
        method: Method,
    ) -> GResult<GroebnerBasis> {
        let (gens, dom) = match polys.first() {
            Some(p) => (p.gens.clone(), p.dom.clone()),
            None => (gens, Dom::ZZ),
        };
        let r = ring(&gens, &dom, order);
        let mut seq = Vec::with_capacity(polys.len());
        for p in polys {
            let s = to_ring(self, p, &r)?;
            if !s.is_zero() {
                seq.push(s);
            }
        }
        let basis = match self.nonfinite_groebner(polys, &dom)? {
            Some(unit) => vec![unit.then(|| SPoly::one(&r)).ok_or_else(|| {
                // EX arithmetic cannot cancel an infinity (oo - oo is nan), so
                // reducing by such a coefficient never reaches a zero remainder.
                Error::Polynomial(
                    "CoercionFailed: a Groebner basis needs finite coefficients".into(),
                )
            })?],
            None => gt::groebner(&seq, &r, method)?,
        };
        Ok(GroebnerBasis {
            basis: basis.iter().map(|p| from_ring(p, &gens)).collect(),
            gens,
            dom,
            order,
        })
    }
    fn groebner_divide(
        &self,
        f: &Poly,
        g: &[Poly],
        order: MonomialOrder,
        auto: bool,
    ) -> GResult<(Vec<Poly>, Poly)> {
        // A dividend with coefficients from the field of the basis's ring.
        let gens = &f.gens;
        let dom = match g.first() {
            Some(p) if auto && p.dom.has_assoc_field() && p.dom.get_field() == f.dom => &p.dom,
            _ => &f.dom,
        };
        let retract = auto && !dom.is_field() && dom.has_assoc_field();
        let k = if retract {
            dom.get_field()
        } else {
            dom.clone()
        };
        let r = ring(gens, &k, order);
        let fs = to_ring(self, f, &r)?;
        let gs = g
            .iter()
            .map(|p| to_ring(self, p, &r))
            .collect::<GResult<Vec<_>>>()?;
        let (q, rem) = fs.div_many(&gs)?;
        let mut q: Vec<Poly> = q.iter().map(|p| from_ring(p, gens)).collect();
        let mut rem = from_ring(&rem, gens);
        if q.is_empty() {
            q = gs
                .iter()
                .map(|_| from_ring(&SPoly::zero(&r), gens))
                .collect();
        }
        if retract {
            let back = |p: &Poly| self.poly_set_domain(p, dom);
            if let (Ok(q2), Ok(r2)) = (
                q.iter().map(back).collect::<Result<Vec<_>, _>>(),
                back(&rem),
            ) {
                q = q2;
                rem = r2;
            }
        }
        Ok((q, rem))
    }
}
