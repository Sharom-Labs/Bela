//! `Poly.count_roots`, `Poly.refine_root` and `intervals` of several
//! polynomials (`sympy/polys/polytools.py`) over the root isolation of
//! `bela_polys_roots`.
#[allow(unused_imports)]
use crate::prelude::*;

use num_rational::BigRational;
use bela_polys::densebasic::Dmp;
use bela_polys::domain::Coef;
use bela_polys_roots as ri;

use crate::error::{Error, Result};
use crate::expr::Expr;
use crate::poly::{Poly, poly_err};

/// A bound of `count_roots`: a real number, or a point `(re, im)`.
pub type Bound = (BigRational, Option<BigRational>);

fn dense(f: &Poly) -> Result<&[Coef]> {
    match &f.rep {
        Dmp::L(cs) => Ok(cs),
        Dmp::N(_) => Err(Error::Polynomial(
            "MultivariatePolynomialError: only univariate polynomials are allowed".into(),
        )),
    }
}

/// SymPy's `RefinementFailed` for a refinement that fails.
fn refinement_err(e: bela_polys::domain::PolyError) -> Error {
    match &e {
        bela_polys::domain::PolyError::Other(m) if m.contains("exactly one root") => {
            Error::Polynomial(m.clone())
        }
        _ => poly_err(e),
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait IsolateApiContext {
    /// `Poly.count_roots(inf, sup)`: the real roots in `[inf, sup]`, or
    /// the complex ones in the rectangle when a bound is not real.
    fn poly_count_roots(&self, f: &Poly, inf: Option<&Bound>, sup: Option<&Bound>) -> Result<i64>;
    /// `Poly.refine_root(s, t, eps, steps, fast)`.
    fn poly_refine_root(
        &self,
        f: &Poly,
        s: &BigRational,
        t: &BigRational,
        eps: Option<&BigRational>,
        steps: Option<usize>,
        fast: bool,
    ) -> Result<(Expr, Expr)>;
    /// `intervals([f, g, ...])`: the real roots of several polynomials,
    /// each with the indices of the polynomials having it and the
    /// multiplicities there.
    #[allow(clippy::type_complexity)]
    fn polys_intervals(
        &self,
        fs: &[Poly],
        eps: Option<&BigRational>,
        inf: Option<&BigRational>,
        sup: Option<&BigRational>,
        strict: bool,
        fast: bool,
    ) -> Result<Vec<((Expr, Expr), Vec<(usize, usize)>)>>;
}

impl IsolateApiContext for crate::Context {
    fn poly_count_roots(&self, f: &Poly, inf: Option<&Bound>, sup: Option<&Bound>) -> Result<i64> {
        let cs = dense(f)?;
        let real = |b: Option<&Bound>| b.is_none_or(|b| b.1.is_none());
        if real(inf) && real(sup) {
            let n = ri::dup_count_real_roots(cs, &f.dom, inf.map(|b| &b.0), sup.map(|b| &b.0))
                .map_err(poly_err)?;
            return Ok(n as i64);
        }
        let point = |b: &Bound| (b.0.clone(), b.1.clone().unwrap_or_default());
        let (i, s) = (inf.map(point), sup.map(point));
        ri::dup_count_complex_roots(cs, &f.dom, i.as_ref(), s.as_ref(), ri::Exclude::Nothing)
            .map_err(poly_err)
    }
    fn poly_refine_root(
        &self,
        f: &Poly,
        s: &BigRational,
        t: &BigRational,
        eps: Option<&BigRational>,
        steps: Option<usize>,
        fast: bool,
    ) -> Result<(Expr, Expr)> {
        let cs = dense(f)?;
        let (a, b) = ri::dup_refine_real_root(cs, s, t, &f.dom, eps, steps, None, fast)
            .map_err(refinement_err)?;
        Ok((self.big_rational(&a), self.big_rational(&b)))
    }
    #[allow(clippy::type_complexity)]
    fn polys_intervals(
        &self,
        fs: &[Poly],
        eps: Option<&BigRational>,
        inf: Option<&BigRational>,
        sup: Option<&BigRational>,
        strict: bool,
        fast: bool,
    ) -> Result<Vec<((Expr, Expr), Vec<(usize, usize)>)>> {
        let qq = bela_polys::domain::Dom::QQ;
        let polys = fs
            .iter()
            .map(|f| Ok(dense(&self.poly_set_domain(f, &qq)?)?.to_vec()))
            .collect::<Result<Vec<_>>>()?;
        let r = ri::dup_isolate_real_roots_list(&polys, &qq, eps, inf, sup, strict, fast)
            .map_err(poly_err)?;
        Ok(r.into_iter()
            .map(|((s, t), ix)| {
                (
                    (self.big_rational(&s), self.big_rational(&t)),
                    ix.into_iter().collect(),
                )
            })
            .collect())
    }
}
