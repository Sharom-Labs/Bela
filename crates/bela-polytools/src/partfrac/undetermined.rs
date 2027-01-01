//! `apart_undetermined_coeffs(P, Q)`: a numerator with unknown
//! coefficients over each power of each factor of `Q`, the coefficients
//! found by `solve`.
#[allow(unused_imports)]
use crate::prelude::*;

use bela_polys::densearith as da;
use bela_polys::densebasic as db;
use bela_polys::domain::{Coef, Dom};
use bela_polys::rings::PolyRing;

use crate::Result;
use crate::expr::Expr;
use crate::ext::solve::{SolveFlags, SolveOutput};
use crate::poly::{Poly, expr_gen};

/// `K.inject(*symbols)`: a polynomial ring over a simple domain, a
/// composite domain with the symbols added.
fn inject(k: &Dom, symbols: &[Expr]) -> Dom {
    let added = symbols.iter().map(expr_gen);
    match k {
        Dom::Poly(r) => Dom::Poly(PolyRing::with_order(
            r.symbols.iter().cloned().chain(added).collect(),
            r.dom.clone(),
            r.order,
        )),
        Dom::Frac(r) => Dom::Frac(PolyRing::with_order(
            r.symbols.iter().cloned().chain(added).collect(),
            r.dom.clone(),
            r.order,
        )),
        _ => Dom::Poly(PolyRing::new(added.collect(), k.clone())),
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait PartfracUndeterminedContext {
    /// `apart_undetermined_coeffs(P, Q)` of univariate polys.
    fn apart_undetermined_coeffs(&self, p: &Poly, q: &Poly) -> Result<Expr>;
}

impl PartfracUndeterminedContext for crate::Context {
    fn apart_undetermined_coeffs(&self, p: &Poly, q: &Poly) -> Result<Expr> {
        let x = q.gens[0].clone();
        // `numbered_symbols(cls=Dummy)`
        let mut counter = 0u64;
        let mut next_dummy = || -> Result<Expr> {
            let d = self.dummy(Some(&format!("x{counter}")), &[], None)?;
            counter += 1;
            Ok(d)
        };
        let (_, factors) = self.poly_factor_list_pub(q)?;
        // (coeffs, q, f, i)
        let mut partial: Vec<(Vec<Expr>, Poly, Poly, usize)> = vec![];
        let mut symbols: Vec<Expr> = vec![];
        for (f, k) in &factors {
            let n = self.poly_degree(f, 0).unwrap_or(0).max(0) as usize;
            let mut qq = q.clone();
            for i in 1..=*k {
                let coeffs: Vec<Expr> = (0..n).map(|_| next_dummy()).collect::<Result<_>>()?;
                qq = self.poly_quo(&qq, f)?;
                symbols.extend(coeffs.iter().cloned());
                partial.push((coeffs, qq.clone(), f.clone(), i));
            }
        }
        let dom = inject(&q.dom, &symbols);
        let mut big_f = db::Dmp::L(vec![]);
        let mut hs: Vec<(Poly, Poly, usize)> = vec![];
        for (coeffs, qq, f, k) in partial {
            // `Poly(coeffs, Q.gen, domain=dom)`: the coefficients, highest
            // degree first.
            let cs: Vec<Coef> = coeffs
                .iter()
                .map(|c| self.sympy_to_coef(c, &dom))
                .collect::<Result<_>>()?;
            let h = Poly {
                rep: db::Dmp::L(db::dup_strip(cs)),
                gens: vec![x.clone()],
                dom: dom.clone(),
            };
            let qd = self.poly_set_domain(&qq, &dom)?;
            let hq = da::dmp_mul(&h.rep, &qd.rep, 0, &dom);
            big_f = da::dmp_add(&big_f, &hq, 0, &dom);
            hs.push((h, f, k));
        }
        let big_f = Poly {
            rep: big_f,
            gens: vec![x.clone()],
            dom,
        };
        let mut system = vec![];
        for (m, coeff) in self.poly_terms(&big_f) {
            system.push(self.sub_(&coeff, &self.poly_nth(p, &m)));
        }
        // `solve(system, symbols)`: a linear system's solution is a dict.
        let flags = SolveFlags::default();
        let solution: Vec<(Expr, Expr)> =
            match crate::ext::solve::solve(self, system, false, symbols, true, flags)? {
                SolveOutput::Dict(s) => s,
                // The unknown coefficients must not stay in the result.
                _ => {
                    return Err(crate::Error::NotImplemented(
                        "the coefficients of the partial fractions are not known".into(),
                    ));
                }
            };
        let mut result = self.zero();
        for (h, f, k) in hs {
            let he = self.subs_dict(&self.poly_as_expr(&h), &solution)?;
            let fk = self.pow_(&self.poly_as_expr(&f), &self.int(k as i64));
            result = self.add_(vec![result, self.div_(&he, &fk)]);
        }
        Ok(result)
    }
}
