//! `solve_generic(polys, opt, strict)`: back substitution through the
//! roots of the univariate element of a lex Groebner basis.
#[allow(unused_imports)]
use crate::prelude::*;
use bela_polytools::prelude::GroebnerBasisContext as _;
use bela_polytools::prelude::GroebnerContext as _;
use bela_polytools::prelude::PolyApiContext as _;
use bela_polytools::prelude::PolyApiRepresentationContext as _;
use bela_polytools::prelude::PolyConversionContext as _;
use bela_polytools::prelude::PolyFactorizationContext as _;
use bela_polytools::prelude::PolytoolsFactorContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use bela_polys::densebasic as db;

use super::{Solutions, sort_solutions};
use crate::error::{Error, Result};
use crate::expr::Expr;
use bela_polytools::groebner_basis::MonomOrder;
use bela_polytools::poly::Poly;

fn not_zero_dim() -> Error {
    Error::NotImplemented(
        "\nonly zero-dimensional systems supported (finite number of solutions)".into(),
    )
}

#[cfg(test)]
mod tests;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait PolysysGenericContext {
    /// `solve_generic(polys, opt, strict)` for the equations as
    /// expressions in `gens` (`groebner(system, gens, polys=True)`).
    fn solve_generic_exprs(
        &self,
        system: &[Expr],
        gens: &[Expr],
        strict: bool,
    ) -> Result<Option<Solutions>>;
    /// `solve_generic(polys, opt, strict)`.
    fn solve_generic(
        &self,
        polys: &[Poly],
        gens: &[Expr],
        strict: bool,
    ) -> Result<Option<Solutions>>;
}

impl PolysysGenericContext for crate::Context {
    fn solve_generic_exprs(
        &self,
        system: &[Expr],
        gens: &[Expr],
        strict: bool,
    ) -> Result<Option<Solutions>> {
        let polys = match self.parallel_poly_from_expr(system, gens)? {
            Ok(p) => p,
            Err(_) => {
                return Err(Error::Polynomial(format!(
                    "ComputationFailed: groebner({}) failed without generators",
                    system.len()
                )));
            }
        };
        self.solve_generic(&polys, gens, strict)
    }
    fn solve_generic(
        &self,
        polys: &[Poly],
        gens: &[Expr],
        strict: bool,
    ) -> Result<Option<Solutions>> {
        // Public lower-level inputs can retain distinct coefficient domains.
        // Groebner normalizes these before elimination; do not interpret ZZ
        // coefficients using another input's QQ (or finite-field) domain.
        let normalized;
        let polys = if let Some(first) = polys.first()
            && polys
                .iter()
                .any(|p| p.dom != first.dom || p.gens != first.gens)
        {
            let mut common = first.clone();
            for p in &polys[1..] {
                common = self.poly_unify(&common, p)?.0;
            }
            normalized = polys
                .iter()
                .map(|p| self.poly_unify(&common, p).map(|(_, p)| p))
                .collect::<Result<Vec<_>>>()?;
            &normalized
        } else {
            polys
        };
        // Radicals may not express every solution. Unless they are asked for,
        // the others are `CRootOf`s; none is left out without a word.
        let r = match self.solve_reduced_system(polys, gens, true, true) {
            Err(e) if !strict && super::algebraic::is_unsolvable_factor(&e) => {
                super::algebraic::solutions(self, polys).map(Some)
            }
            r => r,
        };
        let r = match r {
            Err(Error::Polynomial(m)) if m.starts_with("CoercionFailed") => {
                return Err(Error::NotImplemented(String::new()));
            }
            r => r?,
        };
        Ok(r.map(|mut v| {
            sort_solutions(&mut v);
            v
        }))
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait PolysysGenericContextInternal {
    /// Obtain the same reduced lex basis through a degree order when the
    /// quotient has finite dimension. Keep the original path for other
    /// coefficient domains and positive-dimensional ideals (including [1]).
    fn solver_lex_basis(&self, system: &[Poly]) -> Result<Vec<Poly>>;
    /// `_solve_reduced_system(system, gens, entry)`.
    fn solve_reduced_system(
        &self,
        system: &[Poly],
        gens: &[Expr],
        entry: bool,
        strict: bool,
    ) -> Result<Option<Solutions>>;
    /// `_is_univariate(f)`: only the last generator appears.
    fn is_univariate_last(&self, f: &Poly) -> bool;
    /// `_subs_root(f, gen0, zero)`: `f.as_expr({gen: zero})`, expanded
    /// (not deeply) when `gen` has degree two or more.
    fn subs_root(&self, f: &Poly, gen0: &Expr, zero: &Expr) -> Result<Expr>;
}

/// Back substitute in a reduced shape-position lex basis.  The first
/// equations have the form `a_i*x_i + p_i(z)` and the final one is
/// univariate in `z`.  Substitute the roots only into the already isolated
/// coordinate expressions, never into a polynomial we will parse again.
fn shape_coordinates(
    c: &crate::Context,
    basis: &[Poly],
    gens: &[Expr],
) -> Result<Option<Vec<Expr>>> {
    if gens.len() < 2 || basis.len() != gens.len() {
        return Ok(None);
    }
    let z = gens.len() - 1;
    let mut coordinates = vec![];
    for (i, row) in basis[..z].iter().enumerate() {
        let mut lead = None;
        let mut rest = vec![];
        for (monomial, coefficient) in c.poly_terms(row) {
            if monomial[..z]
                .iter()
                .enumerate()
                .any(|(k, &e)| k != i && e != 0)
            {
                return Ok(None);
            }
            match monomial[i] {
                0 => rest.push((monomial[z], coefficient)),
                1 if monomial[z] == 0 && lead.is_none() => lead = Some(coefficient),
                _ => return Ok(None),
            }
        }
        let Some(lead) = lead else { return Ok(None) };
        // Divide before substitution so invertible coefficient-field
        // factors do not get copied into every term of each root.
        let terms = rest
            .into_iter()
            .map(|(degree, coef)| {
                let scale = c.div(&c.neg_(&coef), &lead)?;
                Ok(c.mul_(vec![scale, c.pow_(&gens[z], &c.integer(degree as i64))]))
            })
            .collect::<Result<Vec<_>>>()?;
        coordinates.push(c.add_(terms));
    }
    Ok(Some(coordinates))
}

/// Pairwise coprime lex leading monomials certify the product criterion.
/// Restrict this prediction to one pure power per generator: these systems
/// are zero-dimensional, but the dimension passed to FGLM is the product of
/// their powers and can be huge even for sparse triangular equations.
fn has_disjoint_lex_powers(system: &[Poly]) -> bool {
    let Some(first) = system.first() else {
        return false;
    };
    if first.gens.is_empty()
        || system.len() != first.gens.len()
        || system
            .iter()
            .any(|p| p.gens != first.gens || p.dom != first.dom)
    {
        return false;
    }
    let mut seen = vec![false; first.gens.len()];
    for p in system {
        let Some((leading, _)) = db::dmp_to_dict(&p.rep, seen.len() - 1)
            .into_iter()
            .max_by(|a, b| a.0.cmp(&b.0))
        else {
            return false;
        };
        let mut variables = leading.iter().enumerate().filter(|&(_, &e)| e != 0);
        let Some((index, _)) = variables.next() else {
            return false;
        };
        if variables.next().is_some() || std::mem::replace(&mut seen[index], true) {
            return false;
        }
    }
    true
}

impl PolysysGenericContextInternal for crate::Context {
    fn solver_lex_basis(&self, system: &[Poly]) -> Result<Vec<Poly>> {
        use bela_polys::{domain::Dom, groebnertools::Method, orderings::MonomialOrder};
        if let Some(first) = system.first()
            && first.gens.len() >= 3
            && matches!(first.dom, Dom::ZZ | Dom::QQ)
            && !has_disjoint_lex_powers(system)
        {
            let graded = self.groebner_basis_of(
                system,
                first.gens.clone(),
                MonomialOrder::Grevlex,
                Method::Buchberger,
            )?;
            if graded.is_zero_dimensional() {
                let lex = graded
                    .fglm(self, MonomialOrder::Lex)?
                    .expect("different monomial orders");
                return Ok(lex.basis);
            }
        }
        self.groebner_of_polys(system, MonomOrder::Lex)
    }
    fn solve_reduced_system(
        &self,
        system: &[Poly],
        gens: &[Expr],
        entry: bool,
        strict: bool,
    ) -> Result<Option<Solutions>> {
        if system.len() == 1 && gens.len() == 1 {
            let e = self.poly_as_expr(&system[0]);
            let p = self.poly_new(&e, gens, None)?;
            return Ok(Some(
                self.roots_keys(&p, strict)?
                    .into_iter()
                    .map(|z| vec![z])
                    .collect(),
            ));
        }
        let basis = if system.is_empty() {
            vec![]
        } else {
            self.solver_lex_basis(system)?
        };
        if basis.len() == 1 && self.poly_is_ground(&basis[0]) {
            return Ok(if entry { None } else { Some(vec![]) });
        }
        let univariate: Vec<&Poly> = basis
            .iter()
            .filter(|f| self.is_univariate_last(f))
            .collect();
        if basis.len() < gens.len() || univariate.len() != 1 {
            return Err(not_zero_dim());
        }
        let f = univariate[0];
        let fgens = f.gens.clone();
        let gen0 = fgens.last().unwrap().clone();
        let zeros = self.roots_keys(&self.poly_ltrim(f, fgens.len() - 1)?, strict)?;
        if zeros.is_empty() {
            return Ok(Some(vec![]));
        }
        if basis.len() == 1 {
            return Ok(Some(zeros.into_iter().map(|z| vec![z]).collect()));
        }
        use bela_polys::domain::Dom;
        // Groebner over a polynomial coefficient ring computes in its
        // fraction field, then clears denominators in the returned basis.
        // Thus its coordinate pivots need not be monic in either domain.
        if matches!(&f.dom, Dom::Poly(r) | Dom::Frac(r) if matches!(r.dom, Dom::ZZ | Dom::QQ))
            && self.poly_degree(f, fgens.len() - 1).unwrap_or(0) >= 3
            && let Some(form) = shape_coordinates(self, &basis, &fgens)?
        {
            let solutions = zeros
                .into_iter()
                .map(|zero| {
                    let mut coordinates: Vec<_> = form
                        .iter()
                        .map(|p| self.xreplace1(p, &gen0, &zero))
                        .collect();
                    coordinates.push(zero);
                    coordinates
                })
                .collect();
            return Ok(Some(solutions));
        }
        let new_gens = fgens[..fgens.len() - 1].to_vec();
        let mut solutions = vec![];
        for zero in &zeros {
            let mut new_system: Vec<Expr> = vec![];
            for b in &basis[..basis.len() - 1] {
                let eq = self.subs_root(b, &gen0, zero)?;
                if !eq.is_zero() {
                    new_system.push(eq);
                }
            }
            let polys = if new_system.is_empty() {
                vec![]
            } else {
                match self.parallel_poly_from_expr(&new_system, &new_gens)? {
                    Ok(p) => p,
                    Err(_) => return Err(not_zero_dim()),
                }
            };
            let sub = self.solve_reduced_system(&polys, &new_gens, false, strict)?;
            for mut s in sub.unwrap_or_default() {
                s.push(zero.clone());
                solutions.push(s);
            }
        }
        if !solutions.is_empty() && solutions[0].len() != fgens.len() {
            return Err(not_zero_dim());
        }
        Ok(Some(solutions))
    }
    fn is_univariate_last(&self, f: &Poly) -> bool {
        let u = f.gens.len() - 1;
        db::dmp_to_dict(&f.rep, u)
            .iter()
            .all(|(m, _)| m[..m.len() - 1].iter().all(|&e| e == 0))
    }
    fn subs_root(&self, f: &Poly, gen0: &Expr, zero: &Expr) -> Result<Expr> {
        let mut terms = vec![];
        let i = f.gens.iter().position(|g| g == gen0).expect("generator");
        for (m, c) in self.poly_terms(f) {
            let mut fac = vec![c];
            for (k, (g, e)) in f.gens.iter().zip(&m).enumerate() {
                if *e == 0 {
                    continue;
                }
                let base = if k == i { zero.clone() } else { g.clone() };
                fac.push(self.pow(&base, &self.integer(*e as i64))?);
            }
            terms.push(self.mul(fac)?);
        }
        let p = self.add(terms)?;
        if self.poly_degree(f, i).unwrap_or(0) >= 2 {
            let h = crate::build::expand::Hints {
                deep: false,
                ..Default::default()
            };
            return Ok(self.expand_with(&p, &h));
        }
        Ok(p)
    }
}
