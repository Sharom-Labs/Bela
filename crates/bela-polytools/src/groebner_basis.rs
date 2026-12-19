//! `groebner(F, *gens, order=...)` (SymPy's `GroebnerBasis`) over the
//! domain of the polynomials, through `bela_polys::groebner`.
#[allow(unused_imports)]
use crate::prelude::*;

use bela_polys::densebasic as db;
use bela_polys::domain::Coef;
pub use bela_polys::groebner::MonomOrder;
use bela_polys::groebner::{GPoly, groebner};

use super::poly::{Poly, poly_err};
use crate::Result;
use crate::error::Error;
use crate::expr::Expr;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait GroebnerBasisContext {
    /// The reduced Groebner basis of `exprs` in `gens` (or the generators
    /// polys finds): over the field of the domain, the denominators
    /// cleared again for a ring, sorted by decreasing leading monomial.
    fn groebner_basis(&self, exprs: &[Expr], gens: &[Expr], order: MonomOrder)
    -> Result<Vec<Poly>>;
    /// The reduced Groebner basis of polys sharing generators and domain.
    fn groebner_of_polys(&self, polys: &[Poly], order: MonomOrder) -> Result<Vec<Poly>>;
}

impl GroebnerBasisContext for crate::Context {
    fn groebner_basis(
        &self,
        exprs: &[Expr],
        gens: &[Expr],
        order: MonomOrder,
    ) -> Result<Vec<Poly>> {
        self.check_all(exprs)?;
        let polys = match self.parallel_poly_from_expr(exprs, gens)? {
            Ok(p) => p,
            Err(_) => {
                return Err(Error::Polynomial(
                    "ComputationFailed: groebner(F) failed without generators".into(),
                ));
            }
        };
        self.groebner_of_polys(&polys, order)
    }
    fn groebner_of_polys(&self, polys: &[Poly], order: MonomOrder) -> Result<Vec<Poly>> {
        let Some(first) = polys.first() else {
            return Ok(vec![]);
        };
        let (gens, dom) = (first.gens.clone(), first.dom.clone());
        let u = gens.len() - 1;
        let field = dom.get_field();
        let mut gp = vec![];
        for p in polys {
            let mut terms = vec![];
            for (m, c) in db::dmp_to_dict(&p.rep, u) {
                let m: Vec<u32> = m.iter().map(|&e| e as u32).collect();
                terms.push((m, field.convert_from(&c, &dom).map_err(poly_err)?));
            }
            let g = GPoly::new(terms, &field, order);
            if !g.is_zero() {
                gp.push(g);
            }
        }
        let basis = groebner(&gp, &field, order).map_err(poly_err)?;
        let retract = field != dom;
        let mut out = vec![];
        for g in basis {
            let mut terms: Vec<(Vec<usize>, Coef)> = g
                .terms
                .iter()
                .map(|(m, c)| (m.iter().map(|&e| e as usize).collect(), c.clone()))
                .collect();
            let target = if retract {
                let ring = field.get_ring();
                let mut common = ring.one();
                for (_, c) in &terms {
                    common = ring.lcm(&common, &field.denom(c).to_ring());
                }
                let cq = field.convert_from(&common, &ring).map_err(poly_err)?;
                let mut t2 = vec![];
                for (m, c) in terms {
                    let v = field.mul(&c, &cq);
                    t2.push((m, dom.convert_from(&v, &field).map_err(poly_err)?));
                }
                terms = t2;
                dom.clone()
            } else {
                field.clone()
            };
            out.push(Poly {
                rep: db::dmp_from_dict(&terms, u, &target),
                gens: gens.clone(),
                dom: target,
            });
        }
        Ok(out)
    }
}
