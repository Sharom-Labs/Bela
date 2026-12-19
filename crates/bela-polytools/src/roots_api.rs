//! The root formulas of `sympy/polys/polyroots.py` by name
//! (`roots_linear`, `roots_quadratic`, ...), and `preprocess_roots`, for
//! the Python functions of the same names.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::Number;
use crate::error::{Error, Result};
use crate::expr::Expr;
use crate::poly::Poly;

/// An isolating interval `(s, t)` (or rectangle, its corners as `u + v*I`)
/// with the root's multiplicity.
pub type IntervalRoot = ((Expr, Expr), usize);

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait RootsApiContext {
    /// `roots_<name>(f)`; `flag` is `roots_cubic`'s `trig`.
    fn roots_named(&self, name: &str, f: &Poly, flag: bool) -> Result<Vec<Expr>>;
    /// `preprocess_roots(poly)`: a coefficient and a poly with fewer
    /// symbolic coefficients.
    fn preprocess_roots_pub(&self, f: &Poly) -> Result<(Expr, Poly)>;
    /// `Poly.intervals(all=all, eps=eps, inf=inf, sup=sup, fast=fast,
    /// sqf=sqf)`: the isolating intervals of the real roots and, with
    /// `all`, the rectangles of the complex ones. With `sqf` SymPy's
    /// square-free isolation runs on `f` as it is (multiplicities 1).
    #[allow(clippy::too_many_arguments)]
    fn poly_intervals(
        &self,
        f: &Poly,
        all: bool,
        eps: Option<&num_rational::BigRational>,
        inf: Option<&num_rational::BigRational>,
        sup: Option<&num_rational::BigRational>,
        fast: bool,
        sqf: bool,
    ) -> Result<(Vec<IntervalRoot>, Vec<IntervalRoot>)>;
    /// `_nsort(roots, separated)` (`polyutils.py`): the real roots first,
    /// then by the 2-digit values of the real and imaginary parts; with
    /// `separated`, the real and the other roots apart.
    fn nsort(&self, roots: &[Expr], separated: bool) -> Result<(Vec<Expr>, Vec<Expr>)>;
}

impl RootsApiContext for crate::Context {
    fn roots_named(&self, name: &str, f: &Poly, flag: bool) -> Result<Vec<Expr>> {
        match name {
            "linear" => self.roots_linear(f),
            "quadratic" => self.roots_quadratic(f),
            "cubic" => self.roots_cubic(f, flag),
            "quartic" => self.roots_quartic(f),
            "binomial" => self.roots_binomial(f),
            "cyclotomic" => self.roots_cyclotomic(f),
            "cyclotomic_factor" => self.roots_cyclotomic_factor(f),
            "quintic" => self.roots_quintic(f),
            _ => Err(Error::Unsupported(format!("roots_{name}"))),
        }
    }
    fn preprocess_roots_pub(&self, f: &Poly) -> Result<(Expr, Poly)> {
        self.preprocess_roots(f)
    }
    #[allow(clippy::too_many_arguments)]
    fn poly_intervals(
        &self,
        f: &Poly,
        all: bool,
        eps: Option<&num_rational::BigRational>,
        inf: Option<&num_rational::BigRational>,
        sup: Option<&num_rational::BigRational>,
        fast: bool,
        sqf: bool,
    ) -> Result<(Vec<IntervalRoot>, Vec<IntervalRoot>)> {
        use bela_polys::densebasic::Dmp;
        use bela_polys_roots as ri;
        let err = crate::poly::poly_err;
        let Dmp::L(cs) = &f.rep else {
            return Err(Error::Polynomial(
                "Cannot isolate roots of a multivariate polynomial".into(),
            ));
        };
        let q = |r: &num_rational::BigRational| self.big_rational(r);
        let real_of = |v: Vec<(
            (num_rational::BigRational, num_rational::BigRational),
            usize,
        )>| {
            v.iter()
                .map(|((s, t), k)| ((q(s), q(t)), *k))
                .collect::<Vec<_>>()
        };
        let ones = |v: Vec<(num_rational::BigRational, num_rational::BigRational)>| {
            v.into_iter().map(|iv| (iv, 1)).collect::<Vec<_>>()
        };
        if !all {
            let r = if sqf {
                ones(ri::dup_isolate_real_roots_sqf(cs, &f.dom, eps, inf, sup, fast).map_err(err)?)
            } else {
                ri::dup_isolate_real_roots(cs, &f.dom, eps, inf, sup, fast).map_err(err)?
            };
            return Ok((real_of(r), vec![]));
        }
        let (r, c) = if sqf {
            let (r, c) =
                ri::dup_isolate_all_roots_sqf(cs, &f.dom, eps, inf, sup, fast).map_err(err)?;
            (ones(r), c.into_iter().map(|rect| (rect, 1)).collect())
        } else {
            ri::dup_isolate_all_roots(cs, &f.dom, eps, inf, sup, fast).map_err(err)?
        };
        let i = self.imaginary_unit();
        let z = |(x, y): &(num_rational::BigRational, num_rational::BigRational)| {
            self.add_(vec![q(x), self.mul_(vec![i.clone(), q(y)])])
        };
        let c = c.iter().map(|((a, b), k)| ((z(a), z(b)), *k)).collect();
        Ok((real_of(r), c))
    }
    fn nsort(&self, roots: &[Expr], separated: bool) -> Result<(Vec<Expr>, Vec<Expr>)> {
        if !roots.iter().all(crate::assume::is_number) {
            return Err(Error::NotImplemented(String::new()));
        }
        let mut keyed = vec![];
        for r in roots {
            let (re, im) = self.as_real_imag_pub(r)?;
            // The 2-digit values, kept as numbers (an f64 would lose
            // `exp(-1000)`).
            let mut parts: [Option<Number>; 2] = [None, None];
            for (slot, p) in parts.iter_mut().zip([re, im]) {
                let v = self.evalf(&p, 2, &crate::build::evalf::EvalfOptions::default());
                let vr = match v {
                    Ok(v) => self.as_real_imag_pub(&v)?.0,
                    Err(_) => p.clone(),
                };
                match vr.as_number() {
                    Some(n) => *slot = Some(n.clone()),
                    None if roots.len() > 1 => {
                        return Err(Error::NotImplemented(
                            "could not compute root with precision".into(),
                        ));
                    }
                    None => {}
                }
            }
            let [re, im] = parts;
            let complex = im.as_ref().is_some_and(|n| !n.is_zero());
            keyed.push((complex, re, im, r.clone()));
        }
        let num_cmp = |a: &Option<Number>, b: &Option<Number>| match (a, b) {
            (Some(a), Some(b)) => a.cmp_value(b),
            (None, None) => std::cmp::Ordering::Equal,
            (None, Some(_)) => std::cmp::Ordering::Less,
            (Some(_), None) => std::cmp::Ordering::Greater,
        };
        keyed.sort_by(|a, b| {
            a.0.cmp(&b.0)
                .then_with(|| num_cmp(&a.1, &b.1))
                .then_with(|| num_cmp(&a.2, &b.2))
        });
        if !separated {
            return Ok((keyed.into_iter().map(|k| k.3).collect(), vec![]));
        }
        let (i, r): (Vec<_>, Vec<_>) = keyed.into_iter().partition(|k| k.0);
        Ok((
            r.into_iter().map(|k| k.3).collect(),
            i.into_iter().map(|k| k.3).collect(),
        ))
    }
}
