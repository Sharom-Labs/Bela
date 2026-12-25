//! The `Poly` methods that reshape a polynomial's generators and terms
//! (`sympy.polys.polytools.Poly`): `inject`, `eject`, `exclude`,
//! `ltrim`, `has_only_gens`, `homogenize`, `slice`, `shift_list`,
//! `transform`, `as_list` and `retract`.
#[allow(unused_imports)]
use crate::prelude::*;

use bela_polys::densebasic::{self as db, Dmp};
use bela_polys::densetools as dt;
use bela_polys::domain::Dom;
use bela_polys::rings::PolyRing;

use crate::bridge::{construct_domain, expr_gen, from_sympy, gen_expr};
use crate::error::{Error, Result};
use crate::expr::{Context, Expr};
use crate::poly::{Poly, poly_err};

fn lev(p: &Poly) -> usize {
    p.gens.len().saturating_sub(1)
}

fn domain_error(msg: String) -> Error {
    Error::Polynomial(format!("DomainError: {msg}"))
}

/// A list's items, nested as the dense representation is.
pub enum Nested {
    Leaf(Expr),
    List(Vec<Nested>),
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait PolytoolsShapeContext {
    /// `f.inject(front)`: the generators of a polynomial-ring domain as
    /// generators of the polynomial.
    fn poly_inject_gens(&self, p: &Poly, front: bool) -> Result<Poly>;
    /// `f.eject(*gens)`: the given (front or back) generators moved into
    /// the domain.
    fn poly_eject_gens(&self, p: &Poly, gens: &[Expr]) -> Result<Poly>;
    /// `f.exclude()`: without the generators that don't occur.
    fn poly_exclude(&self, p: &Poly) -> Poly;
    /// `f.ltrim(gen)`: the generators before level `j` removed (they
    /// mustn't occur).
    fn poly_ltrim_gens(&self, p: &Poly, j: usize) -> Result<Poly>;
    /// `f.has_only_gens(*gens)` of the generators' levels.
    fn poly_has_only_levels(&self, p: &Poly, levels: &[usize]) -> bool;
    /// `f.homogenize(s)`: each term multiplied by a power of `s` up to the
    /// total degree.
    fn poly_homogenize(&self, p: &Poly, s: &Expr) -> Poly;
    /// `f.slice(x, m, n)`: the terms of degree `m <= k < n` in `x_j`.
    fn poly_slice(&self, p: &Poly, m: usize, n: usize, j: usize) -> Poly;
    /// `f.shift_list(a)`: `f(x_0 + a_0, x_1 + a_1, ...)`.
    fn poly_shift_list(&self, p: &Poly, a: &[Expr]) -> Result<Poly>;
    /// `F.transform(P, Q)`: `Q**n * f(P/Q)` of univariate polys over the
    /// same generator and domain.
    fn poly_transform(&self, f: &Poly, p: &Poly, q: &Poly) -> Result<Poly>;
    /// `f.as_list()`: the dense coefficients as expressions, nested.
    fn poly_as_list(&self, p: &Poly) -> Nested;
    /// `f.retract(field)`: over the smallest domain of the coefficients.
    fn poly_retract_to(&self, p: &Poly, field: bool) -> Result<Poly>;
    /// `_sort_gens(gens, wrt=wrt, sort=sort)` (`Poly.reorder()` without
    /// generators).
    fn sort_gens_opts(&self, gens: Vec<Expr>, wrt: &[String], sort: &[String]) -> Vec<Expr>;
}

impl PolytoolsShapeContext for crate::Context {
    fn poly_inject_gens(&self, p: &Poly, front: bool) -> Result<Poly> {
        match &p.dom {
            d if d.is_numerical() => Ok(p.clone()),
            Dom::Poly(r) => {
                // A dense result of a huge domain degree cannot be allocated.
                if !db::dmp_inject_fits(&p.rep, lev(p), &p.dom) {
                    return Err(Error::Memory);
                }
                let (g, _) = db::dmp_inject(&p.rep, lev(p), &p.dom, front);
                let syms: Vec<Expr> = r.symbols.iter().map(gen_expr).collect();
                let gens = if front {
                    [syms, p.gens.clone()].concat()
                } else {
                    [p.gens.clone(), syms].concat()
                };
                Ok(self.poly_with(g, gens, r.dom.clone()))
            }
            d => Err(domain_error(format!(
                "Cannot inject generators over {}",
                d.name()
            ))),
        }
    }
    fn poly_eject_gens(&self, p: &Poly, gens: &[Expr]) -> Result<Poly> {
        if !p.dom.is_numerical() {
            return Err(domain_error(format!(
                "Cannot eject generators over {}",
                p.dom.name()
            )));
        }
        let k = gens.len();
        let n = p.gens.len();
        if k >= n {
            // A polynomial keeps at least one generator.
            return Err(Error::NotImplemented(
                "cannot eject every generator of a polynomial".into(),
            ));
        }
        let (rest, front) = if k <= n && p.gens[..k] == gens[..] {
            (p.gens[k..].to_vec(), true)
        } else if k <= n && p.gens[n - k..] == gens[..] {
            (p.gens[..n - k].to_vec(), false)
        } else {
            return Err(Error::NotImplemented(
                "can only eject front or back generators".into(),
            ));
        };
        let dom = Dom::Poly(PolyRing::new(
            gens.iter().map(expr_gen).collect(),
            p.dom.clone(),
        ));
        let g = db::dmp_eject(&p.rep, lev(p), &dom, front);
        Ok(self.poly_with(g, rest, dom))
    }
    fn poly_exclude(&self, p: &Poly) -> Poly {
        let (jj, g, _) = db::dmp_exclude(&p.rep, lev(p), &p.dom);
        let gens = p
            .gens
            .iter()
            .enumerate()
            .filter(|(j, _)| !jj.contains(j))
            .map(|(_, g)| g.clone())
            .collect();
        self.poly_with(g, gens, p.dom.clone())
    }
    fn poly_ltrim_gens(&self, p: &Poly, j: usize) -> Result<Poly> {
        let mut terms = vec![];
        for (m, c) in db::dmp_to_dict(&p.rep, lev(p)) {
            if m[..j].iter().any(|&e| e != 0) {
                return Err(Error::Polynomial(format!(
                    "Cannot left trim {}",
                    self.poly_str(p)
                )));
            }
            terms.push((m[j..].to_vec(), c));
        }
        let gens = p.gens[j..].to_vec();
        let rep = db::dmp_from_dict(&terms, gens.len().saturating_sub(1), &p.dom);
        Ok(self.poly_with(rep, gens, p.dom.clone()))
    }
    fn poly_has_only_levels(&self, p: &Poly, levels: &[usize]) -> bool {
        db::dmp_to_dict(&p.rep, lev(p)).iter().all(|(m, _)| {
            m.iter()
                .enumerate()
                .all(|(i, &e)| e == 0 || levels.contains(&i))
        })
    }
    fn poly_homogenize(&self, p: &Poly, s: &Expr) -> Poly {
        let (i, gens) = match p.gens.iter().position(|g| g == s) {
            Some(i) => (i, p.gens.clone()),
            None => (p.gens.len(), [p.gens.clone(), vec![s.clone()]].concat()),
        };
        let terms = db::dmp_to_dict(&p.rep, lev(p));
        let deg = terms
            .iter()
            .map(|(m, _)| m.iter().sum::<usize>())
            .max()
            .unwrap_or(0);
        let terms: Vec<_> = terms
            .into_iter()
            .map(|(mut m, c)| {
                if i == m.len() {
                    m.push(0);
                }
                let d: usize = m.iter().sum();
                m[i] += deg - d;
                (m, c)
            })
            .collect();
        let rep = db::dmp_from_dict(&terms, gens.len() - 1, &p.dom);
        self.poly_with(rep, gens, p.dom.clone())
    }
    fn poly_slice(&self, p: &Poly, m: usize, n: usize, j: usize) -> Poly {
        let g = db::dmp_slice_in(&p.rep, m, n, j, lev(p), &p.dom);
        self.poly_with(g, p.gens.clone(), p.dom.clone())
    }
    fn poly_shift_list(&self, p: &Poly, a: &[Expr]) -> Result<Poly> {
        if a.len() != p.gens.len() {
            return Err(Error::InvalidArgument(
                "expecting one shift for each generator".into(),
            ));
        }
        let a = a
            .iter()
            .map(|e| from_sympy(e, &p.dom).map_err(poly_err))
            .collect::<Result<Vec<_>>>()?;
        let g = dt::dmp_shift(&p.rep, &a, lev(p), &p.dom);
        Ok(self.poly_with(g, p.gens.clone(), p.dom.clone()))
    }
    fn poly_transform(&self, f: &Poly, p: &Poly, q: &Poly) -> Result<Poly> {
        if f.gens.len() != 1 {
            return Err(Error::Polynomial(
                "MultivariatePolynomialError: transform".into(),
            ));
        }
        let g = dt::dup_transform(f.rep.leaf(), p.rep.leaf(), q.rep.leaf(), &f.dom);
        Ok(self.poly_with(Dmp::L(g), f.gens.clone(), f.dom.clone()))
    }
    fn poly_as_list(&self, p: &Poly) -> Nested {
        fn go(c: &Context, f: &Dmp, dom: &Dom) -> Nested {
            match f {
                Dmp::L(v) => Nested::List(
                    v.iter()
                        .map(|k| Nested::Leaf(crate::poly::dom_coef_to_expr(c, k, dom)))
                        .collect(),
                ),
                Dmp::N(v) => Nested::List(v.iter().map(|g| go(c, g, dom)).collect()),
            }
        }
        go(self, &p.rep, &p.dom)
    }
    fn poly_retract_to(&self, p: &Poly, field: bool) -> Result<Poly> {
        let terms = db::dmp_to_dict_zero(&p.rep, lev(p), &p.dom);
        let coeffs: Vec<Expr> = terms
            .iter()
            .map(|(_, k)| crate::poly::dom_coef_to_expr(self, k, &p.dom))
            .collect();
        let composite = p.dom.is_composite().then_some(true);
        let (dom, cs) = construct_domain(self, &coeffs, field, composite)?;
        let terms: Vec<_> = terms
            .into_iter()
            .zip(cs)
            .map(|((m, _), k)| (m, k))
            .collect();
        let rep = db::dmp_from_dict(&terms, lev(p), &dom);
        Ok(self.poly_with(rep, p.gens.clone(), dom))
    }
    fn sort_gens_opts(&self, gens: Vec<Expr>, wrt: &[String], sort: &[String]) -> Vec<Expr> {
        crate::poly::sort_gens_by(gens, wrt, sort)
    }
}
