//! `degree(f, gen=0)` and `total_degree(f, *gens)` of
//! `sympy.polys.polytools` (`f` an expression or a `Poly` node).
#[allow(unused_imports)]
use crate::prelude::*;

use crate::error::{Error, Result};
use crate::expr::{Expr, Special};
use crate::number::{Integer, Number};
use crate::options::PolyOpts;
use crate::poly::Poly;
use crate::poly::basic::is_poly_node;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait PolytoolsDegreeContext {
    /// A degree as SymPy returns it: an `Integer`, or `-oo` for zero.
    fn degree_expr(&self, d: Option<i64>) -> Expr;
    /// The level of `generator` in `f` (`Poly._gen_to_level`).
    fn poly_gen_level(&self, f: &Poly, generator: &Expr) -> Result<usize>;
    /// `degree(f, gen=0)`.
    fn polys_degree(&self, f: &Expr, generator: &Expr) -> Result<Expr>;
    /// `total_degree(f, *gens)`.
    fn polys_total_degree(&self, f: &Expr, gens: &[Expr]) -> Result<Expr>;
    /// `degree(e, x)`: the degree of `e` as a polynomial in `x` (a
    /// `PolynomialError` when it isn't one).
    fn poly_degree_in(&self, e: &Expr, x: &Expr) -> Result<Expr>;
}

impl PolytoolsDegreeContext for crate::Context {
    fn degree_expr(&self, d: Option<i64>) -> Expr {
        match d {
            Some(d) => self.integer(d),
            None => self.special(Special::NegativeInfinity),
        }
    }
    fn poly_gen_level(&self, f: &Poly, generator: &Expr) -> Result<usize> {
        let n = f.gens.len() as i64;
        if let Some(crate::number::Number::Integer(i)) = generator.as_number()
            && let Some(i) = i.to_i64()
        {
            if -n <= i && i < n {
                return Ok(i.rem_euclid(n) as usize);
            }
            return Err(Error::Polynomial(format!(
                "-{n} <= gen < {n} expected, got {i}"
            )));
        }
        f.gens.iter().position(|g| g == generator).ok_or_else(|| {
            Error::Polynomial(format!(
                "a valid generator expected, got {}",
                crate::display::to_str(generator)
            ))
        })
    }
    fn polys_degree(&self, f: &Expr, generator: &Expr) -> Result<Expr> {
        let c = self;
        let gen_is_num = generator.as_number().is_some();
        let from_expr = |e: &Expr, gens: &[Expr]| -> Result<Poly> {
            c.poly_from_expr_api(e, &PolyOpts::with_gens(gens))?
                .ok_or_else(|| {
                    Error::Polynomial(format!(
                        "PolificationFailed: can't construct a polynomial from {e}"
                    ))
                })
        };
        let f_poly = is_poly_node(f);
        let (p, value) = if f_poly {
            let p = c.poly_of_node(f)?;
            let e = c.poly_as_expr(&p);
            (Some(p), e)
        } else {
            (None, f.clone())
        };
        if value.as_number().is_some() {
            return Ok(if value.is_zero() {
                c.special(Special::NegativeInfinity)
            } else {
                c.zero()
            });
        }
        let mut p = match p {
            Some(p) => p,
            None if gen_is_num => from_expr(f, &[])?,
            None => from_expr(f, std::slice::from_ref(generator))?,
        };
        if !gen_is_num {
            if f_poly && !p.gens.contains(generator) {
                p = from_expr(&value, &[])?;
            }
            if !p.gens.contains(generator) {
                return Ok(c.zero());
            }
        } else if !f_poly {
            let free = c.free_symbols(f);
            if free.len() > 1 {
                let first = free
                    .iter()
                    .map(crate::display::to_str)
                    .min()
                    .unwrap_or_default();
                return Err(Error::Type(crate::error_text::filldedent(&format!(
                    "A symbolic generator of interest is required for a multivariate \
                     expression like func = {f}, e.g. degree(func, gen = {first}) instead of \
                     degree(func, gen = {generator})."
                ))));
            }
        }
        Ok(c.degree_expr(c.poly_degree(&p, c.poly_gen_level(&p, generator)?)))
    }
    fn polys_total_degree(&self, f: &Expr, gens: &[Expr]) -> Result<Expr> {
        let c = self;
        let (p, gens) = if is_poly_node(f) {
            let fp = c.poly_of_node(f)?;
            let gens = if gens.is_empty() {
                fp.gens.clone()
            } else {
                gens.to_vec()
            };
            (c.poly_as_expr(&fp), gens)
        } else {
            (f.clone(), gens.to_vec())
        };
        if p.as_number().is_some() {
            return Ok(c.zero());
        }
        let q = c.poly_new_opts(&p, &PolyOpts::with_gens(&gens))?;
        if c.poly_is_zero(&q) {
            return Ok(c.special(Special::NegativeInfinity));
        }
        let d = c
            .poly_terms(&q)
            .iter()
            .map(|(m, _)| m.iter().sum::<usize>())
            .max()
            .unwrap_or(0);
        Ok(c.integer(d as i64))
    }
    fn poly_degree_in(&self, e: &Expr, x: &Expr) -> Result<Expr> {
        if e.as_number().is_some() || crate::build::expr_support::is_number_class(e) {
            return Ok(if e.is_zero() {
                self.neg_oo()
            } else {
                self.zero()
            });
        }
        // degree() first constructs a Poly, even when a noncommutative
        // factor is independent of the requested generator. Do not silently
        // accept such factors as coefficients: Mul._eval_nseries relies on
        // the PolynomialError to enter its non-polynomial fallback.
        if crate::assume::ask(e, crate::assume::Fact::Commutative) == Some(false)
            || crate::assume::ask(x, crate::assume::Fact::Commutative) == Some(false)
        {
            return Err(Error::Polynomial(
                "non-commutative expressions are not supported".into(),
            ));
        }
        let ex = self.expand_r(e)?;
        if ex.is_zero() {
            return Ok(self.neg_oo());
        }
        // degree() constructs a Poly: coefficient-domain inference can
        // raise even when the exponents alone are trivial. Reuse the sparse
        // polynomial parser and domain validation, without constructing a
        // dense polynomial or narrowing arbitrary-size monomial degrees.
        let reps =
            self.parallel_dict_if_gens(std::slice::from_ref(&ex), std::slice::from_ref(x))?;
        let terms = &reps[0];
        let coeffs: Vec<_> = terms.iter().map(|(_, c)| c.clone()).collect();
        self.construct_domain(&coeffs)?;
        let degree = terms
            .iter()
            .map(|(monom, _)| monom[0].clone())
            .max()
            .unwrap_or(Integer::ZERO);
        Ok(self.number(Number::Integer(degree)))
    }
}
