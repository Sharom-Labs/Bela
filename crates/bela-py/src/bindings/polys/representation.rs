//! polys / representation adapter support.
use bela_polytools::prelude::PartfracContext as _;
use bela_polytools::prelude::PolyApiArithmeticContext as _;
use bela_polytools::prelude::PolyApiContext as _;
use bela_polytools::prelude::PolyApiDivisionContext as _;
use bela_polytools::prelude::PolyApiDomainConversionContext as _;
use bela_polytools::prelude::PolyApiFactorizationContext as _;
use bela_polytools::prelude::PolyApiGcdContext as _;
use bela_polytools::prelude::PolyApiRepresentationContext as _;
use bela_polytools::prelude::PolyApiResultantsContext as _;
use bela_polytools::prelude::PolyApiTransformsContext as _;
use bela_polytools::prelude::PolyFactorizationContext as _;
use bela_polytools::prelude::PolyMoreContext as _;
use bela_polytools::prelude::PolytoolsFactorContext as _;
use bela_polytools::prelude::RootsNumericalContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use crate::*;

// -- Poly ---------------------------------------------------------------------

/// The native side of `sympy_bela.Poly`: a polynomial with its generators and
/// domain.
#[pyclass(frozen, name = "PolyRep", module = "sympy_bela._sympy_bela")]
pub(crate) struct PyPoly {
    pub(crate) inner: bela_polytools::poly::Poly,
}

pub(crate) fn pp(p: bela_polytools::poly::Poly) -> PyPoly {
    PyPoly { inner: p }
}

/// A poly or (for `remove=0` results of univariate polys) an expression.
pub(crate) fn poly_or_expr<'py>(
    py: Python<'py>,
    r: Result<std::result::Result<bela_polytools::poly::Poly, Expr>, Error>,
) -> PyResult<Bound<'py, PyAny>> {
    match r.map_err(err)? {
        Ok(p) => Ok(Bound::new(py, pp(p))?.into_any()),
        Err(e) => Out(e).into_pyobject(py),
    }
}

pub(crate) fn domain_spec(
    kind: &str,
    gens: Vec<Expr>,
) -> PyResult<bela_polytools::poly_api::DomainSpec> {
    use bela_polytools::poly_api::DomainSpec as D;
    use bela_polytools::poly_api::Ground as G;
    let ground = |g: &str| -> PyResult<G> {
        Ok(match g {
            "ZZ" => G::ZZ,
            "QQ" => G::QQ,
            "ZZ_I" => G::ZZ_I,
            "QQ_I" => G::QQ_I,
            "RR" => G::RR(53),
            "CC" => G::CC(53),
            // `GF(p)` or `GF(p,False)`: `FiniteField(p, symmetric)`.
            _ if g.starts_with("GF(") && g.ends_with(')') => {
                let inner = &g[3..g.len() - 1];
                let (p, sym) = match inner.split_once(',') {
                    Some((p, s)) => (p, s.trim() != "False"),
                    None => (inner, true),
                };
                let p = p
                    .trim()
                    .parse::<u64>()
                    .map_err(|_| PyValueError::new_err(format!("unsupported domain {kind}")))?;
                G::FF(p, sym)
            }
            _ => {
                let prec = |s: &str| s.parse::<i64>().ok().filter(|p| *p > 0);
                match (
                    g.strip_prefix("RR_").and_then(prec),
                    g.strip_prefix("CC_").and_then(prec),
                ) {
                    (Some(p), _) => G::RR(p),
                    (_, Some(p)) => G::CC(p),
                    _ => return Err(PyValueError::new_err(format!("unsupported domain {kind}"))),
                }
            }
        })
    };
    Ok(if kind == "EX" {
        D::EX
    } else if let Some(g) = kind.strip_suffix("[]") {
        D::Poly(ground(g)?, gens)
    } else if let Some(g) = kind.strip_suffix("()") {
        D::Frac(ground(g)?, gens)
    } else {
        D::Ground(ground(kind)?)
    })
}

/// `Poly(expr, *gens, domain=...)`; the domain as a kind and generators.
#[pyfunction]
#[pyo3(signature = (x, gens, kind=None, dgens=Vec::new(), field=false))]
pub(crate) fn _poly_new(
    py: Python<'_>,
    x: &Bound<'_, PyAny>,
    gens: Vec<Bound<'_, PyAny>>,
    kind: Option<&str>,
    dgens: Vec<Bound<'_, PyAny>>,
    field: bool,
) -> PyResult<PyPoly> {
    let (e, gens) = (require(x)?, require_all(&gens)?);
    let spec = match kind {
        Some(k) => Some(domain_spec(k, require_all(&dgens)?)?),
        None => None,
    };
    py.detach(|| e.context().poly_new_opt(&e, &gens, spec.as_ref(), field))
        .map(pp)
        .map_err(err)
}

#[pymethods]
impl PyPoly {
    /// Equal representations (as SymPy's `DMP.__eq__`), so a pickled
    /// `Poly` round-trips to an equal `rep`.
    fn __eq__(&self, o: &Bound<'_, PyAny>) -> bool {
        o.cast::<PyPoly>()
            .is_ok_and(|o| o.get().inner == self.inner)
    }

    fn __hash__(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        self.inner.gens.hash(&mut h);
        h.finish()
    }

    fn pdiv(&self, o: &PyPoly) -> PyResult<(PyPoly, PyPoly)> {
        let (q, r) = ctx().poly_pdiv(&self.inner, &o.inner).map_err(err)?;
        Ok((pp(q), pp(r)))
    }

    fn prem(&self, o: &PyPoly) -> PyResult<PyPoly> {
        ctx().poly_prem(&self.inner, &o.inner).map(pp).map_err(err)
    }

    fn pquo(&self, o: &PyPoly) -> PyResult<PyPoly> {
        ctx().poly_pquo(&self.inner, &o.inner).map(pp).map_err(err)
    }

    fn pexquo(&self, o: &PyPoly) -> PyResult<PyPoly> {
        ctx()
            .poly_pexquo(&self.inner, &o.inner)
            .map(pp)
            .map_err(err)
    }

    fn str(&self) -> String {
        ctx().poly_str(&self.inner)
    }

    fn as_expr(&self) -> Out {
        Out(ctx().poly_as_expr(&self.inner))
    }

    fn gens(&self) -> Vec<Out> {
        self.inner.gens.iter().cloned().map(Out).collect()
    }

    fn domain(&self) -> String {
        self.inner.dom.name()
    }

    /// `FiniteField.sym` of a poly over `GF(p)`, else `None`.
    fn ff_symmetric(&self) -> Option<bool> {
        match &self.inner.dom {
            bela_polys::domain::Dom::FF(f) => Some(f.sym),
            _ => None,
        }
    }

    fn terms(&self) -> Vec<(Vec<usize>, Out)> {
        ctx()
            .poly_terms(&self.inner)
            .into_iter()
            .map(|(m, c)| (m, Out(c)))
            .collect()
    }

    fn as_dict(&self) -> Vec<(Vec<usize>, Out)> {
        ctx()
            .poly_as_dict(&self.inner)
            .into_iter()
            .map(|(m, c)| (m, Out(c)))
            .collect()
    }

    fn all_coeffs(&self) -> PyResult<Vec<Out>> {
        Ok(ctx()
            .poly_all_coeffs(&self.inner)
            .map_err(err)?
            .into_iter()
            .map(Out)
            .collect())
    }

    fn degree(&self, i: usize) -> Option<i64> {
        ctx().poly_degree(&self.inner, i)
    }

    #[allow(non_snake_case)]
    fn LC(&self) -> Out {
        Out(ctx().poly_lc(&self.inner))
    }

    #[allow(non_snake_case)]
    fn TC(&self) -> Out {
        Out(ctx().poly_tc(&self.inner))
    }

    fn add(&self, o: &PyPoly) -> PyResult<PyPoly> {
        ctx().poly_add(&self.inner, &o.inner).map(pp).map_err(err)
    }

    fn sub(&self, o: &PyPoly) -> PyResult<PyPoly> {
        ctx().poly_sub(&self.inner, &o.inner).map(pp).map_err(err)
    }

    fn mul(&self, o: &PyPoly) -> PyResult<PyPoly> {
        ctx().poly_mul2(&self.inner, &o.inner).map(pp).map_err(err)
    }

    fn neg(&self) -> PyPoly {
        pp(ctx().poly_neg(&self.inner))
    }

    fn pow(&self, n: usize) -> PyPoly {
        pp(ctx().poly_pow(&self.inner, n))
    }

    fn div(&self, o: &PyPoly) -> PyResult<(PyPoly, PyPoly)> {
        let (q, r) = ctx().poly_div(&self.inner, &o.inner).map_err(err)?;
        Ok((pp(q), pp(r)))
    }

    fn rem(&self, o: &PyPoly) -> PyResult<PyPoly> {
        ctx().poly_rem(&self.inner, &o.inner).map(pp).map_err(err)
    }

    fn quo(&self, o: &PyPoly) -> PyResult<PyPoly> {
        ctx().poly_quo(&self.inner, &o.inner).map(pp).map_err(err)
    }

    fn exquo(&self, o: &PyPoly) -> PyResult<PyPoly> {
        ctx().poly_exquo(&self.inner, &o.inner).map(pp).map_err(err)
    }

    fn gcd(&self, o: &PyPoly) -> PyResult<PyPoly> {
        ctx().poly_gcd2(&self.inner, &o.inner).map(pp).map_err(err)
    }

    fn lcm(&self, o: &PyPoly) -> PyResult<PyPoly> {
        ctx().poly_lcm2(&self.inner, &o.inner).map(pp).map_err(err)
    }

    fn cofactors(&self, o: &PyPoly) -> PyResult<(PyPoly, PyPoly, PyPoly)> {
        let (h, a, b) = ctx().poly_cofactors(&self.inner, &o.inner).map_err(err)?;
        Ok((pp(h), pp(a), pp(b)))
    }

    fn factor_list(&self) -> PyResult<(Out, Vec<(PyPoly, usize)>)> {
        let (c, fs) = ctx().poly_factor_list_pub(&self.inner).map_err(err)?;
        Ok((Out(c), fs.into_iter().map(|(f, k)| (pp(f), k)).collect()))
    }

    fn sqf_list(&self) -> PyResult<(Out, Vec<(PyPoly, usize)>)> {
        let (c, fs) = ctx().poly_sqf_list_pub(&self.inner).map_err(err)?;
        Ok((Out(c), fs.into_iter().map(|(f, k)| (pp(f), k)).collect()))
    }

    fn nth(&self, n: Vec<usize>) -> Out {
        Out(ctx().poly_nth(&self.inner, &n))
    }

    fn terms_gcd(&self) -> (Vec<usize>, PyPoly) {
        let (j, g) = ctx().poly_terms_gcd(&self.inner);
        (j, pp(g))
    }

    fn shift(&self, a: &Bound<'_, PyAny>) -> PyResult<PyPoly> {
        ctx()
            .poly_shift(&self.inner, &require(a)?)
            .map(pp)
            .map_err(err)
    }

    fn decompose(&self) -> PyResult<Vec<PyPoly>> {
        Ok(ctx()
            .poly_decompose(&self.inner)
            .map_err(err)?
            .into_iter()
            .map(pp)
            .collect())
    }

    fn to_field(&self) -> PyResult<PyPoly> {
        ctx().poly_to_field(&self.inner).map(pp).map_err(err)
    }

    fn to_ring(&self) -> PyResult<PyPoly> {
        ctx().poly_to_ring(&self.inner).map(pp).map_err(err)
    }

    fn to_exact(&self) -> PyResult<PyPoly> {
        ctx().poly_to_exact(&self.inner).map(pp).map_err(err)
    }

    fn is_cyclotomic(&self) -> PyResult<bool> {
        ctx().poly_is_cyclotomic(&self.inner).map_err(err)
    }

    fn clear_denoms(&self, convert: bool) -> PyResult<(Out, PyPoly)> {
        let (c, g) = ctx().poly_clear_denoms(&self.inner, convert).map_err(err)?;
        Ok((Out(c), pp(g)))
    }

    fn ground_op(&self, op: &str, a: &Bound<'_, PyAny>) -> PyResult<PyPoly> {
        ctx()
            .poly_ground_op(&self.inner, op, &require(a)?)
            .map(pp)
            .map_err(err)
    }

    fn sqr(&self) -> PyPoly {
        pp(ctx().poly_sqr(&self.inner))
    }

    fn abs(&self) -> PyPoly {
        pp(ctx().poly_abs(&self.inner))
    }

    fn max_norm(&self) -> Out {
        Out(ctx().poly_max_norm(&self.inner))
    }

    fn l1_norm(&self) -> Out {
        Out(ctx().poly_l1_norm(&self.inner))
    }

    fn deflate(&self) -> (Vec<usize>, PyPoly) {
        let (j, g) = ctx().poly_deflate(&self.inner);
        (j, pp(g))
    }

    fn integrate(&self, i: usize, m: usize) -> PyResult<PyPoly> {
        ctx().poly_integrate(&self.inner, i, m).map(pp).map_err(err)
    }

    fn trunc(&self, p: &Bound<'_, PyAny>) -> PyResult<PyPoly> {
        ctx()
            .poly_trunc(&self.inner, &require(p)?)
            .map(pp)
            .map_err(err)
    }

    fn revert(&self, n: usize) -> PyResult<PyPoly> {
        ctx().poly_revert(&self.inner, n).map(pp).map_err(err)
    }

    fn gcdex(&self, o: &PyPoly) -> PyResult<(PyPoly, PyPoly, PyPoly)> {
        let (s, t, h) = ctx().poly_gcdex(&self.inner, &o.inner).map_err(err)?;
        Ok((pp(s), pp(t), pp(h)))
    }

    fn half_gcdex(&self, o: &PyPoly) -> PyResult<(PyPoly, PyPoly)> {
        let (s, h) = ctx().poly_half_gcdex(&self.inner, &o.inner).map_err(err)?;
        Ok((pp(s), pp(h)))
    }

    fn invert(&self, o: &PyPoly) -> PyResult<PyPoly> {
        ctx()
            .poly_invert(&self.inner, &o.inner)
            .map(pp)
            .map_err(err)
    }

    fn subresultants(&self, o: &PyPoly) -> PyResult<Vec<PyPoly>> {
        Ok(ctx()
            .poly_subresultants(&self.inner, &o.inner)
            .map_err(err)?
            .into_iter()
            .map(pp)
            .collect())
    }

    fn nroots(&self, py: Python<'_>, n: i64, maxsteps: usize, cleanup: bool) -> PyResult<Vec<Out>> {
        let f = self.inner.clone();
        let r = py
            .detach(|| ctx().poly_nroots(&f, n, maxsteps, cleanup))
            .map_err(err)?;
        Ok(r.into_iter().map(Out).collect())
    }

    fn with_gens(&self, gens: Vec<Bound<'_, PyAny>>) -> PyResult<PyPoly> {
        Ok(pp(ctx().poly_with_gens(&self.inner, require_all(&gens)?)))
    }

    fn reorder(&self, perm: Vec<usize>) -> PyPoly {
        pp(ctx().poly_reorder(&self.inner, &perm))
    }

    fn sqf_part(&self) -> PyResult<PyPoly> {
        ctx().poly_sqf_part(&self.inner).map(pp).map_err(err)
    }

    fn monic(&self) -> PyResult<PyPoly> {
        ctx().poly_monic(&self.inner).map(pp).map_err(err)
    }

    fn content(&self) -> Out {
        Out(ctx().poly_content(&self.inner))
    }

    fn primitive(&self) -> PyResult<(Out, PyPoly)> {
        let (c, p) = ctx().poly_primitive(&self.inner).map_err(err)?;
        Ok((Out(c), pp(p)))
    }

    fn resultant<'py>(&self, py: Python<'py>, o: &PyPoly) -> PyResult<Bound<'py, PyAny>> {
        poly_or_expr(py, ctx().poly_resultant(&self.inner, &o.inner))
    }

    fn discriminant<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        poly_or_expr(py, ctx().poly_discriminant(&self.inner))
    }

    fn compose(&self, o: &PyPoly) -> PyResult<PyPoly> {
        ctx()
            .poly_compose(&self.inner, &o.inner)
            .map(pp)
            .map_err(err)
    }

    fn diff(&self, i: usize, n: usize) -> PyResult<PyPoly> {
        ctx().poly_diff(&self.inner, i, n).map(pp).map_err(err)
    }

    fn eval<'py>(
        &self,
        py: Python<'py>,
        i: usize,
        a: &Bound<'py, PyAny>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let a = require(a)?;
        poly_or_expr(py, ctx().poly_eval(&self.inner, i, &a))
    }

    fn is_sqf(&self) -> PyResult<bool> {
        ctx().poly_is_sqf(&self.inner).map_err(err)
    }

    fn is_irreducible(&self) -> PyResult<bool> {
        ctx().poly_is_irreducible(&self.inner).map_err(err)
    }

    fn is_zero(&self) -> bool {
        ctx().poly_is_zero(&self.inner)
    }

    fn same(&self, o: &PyPoly) -> bool {
        self.inner == o.inner
    }

    /// `f.unify(g)`: both over the union of the generators and domains.
    fn unify(&self, g: &PyPoly) -> PyResult<(PyPoly, PyPoly)> {
        let (f, g) = ctx().poly_unify(&self.inner, &g.inner).map_err(err)?;
        Ok((pp(f), pp(g)))
    }

    /// `f.cancel(g)`: `(cp/cq, p, q)`.
    fn cancel(&self, g: &PyPoly) -> PyResult<(Out, PyPoly, PyPoly)> {
        let (c, p, q) = ctx().poly_cancel_pair(&self.inner, &g.inner).map_err(err)?;
        Ok((Out(c), pp(p), pp(q)))
    }

    /// `f.cancel(g, include=True)`: `(p, q)`.
    fn cancel_include(&self, g: &PyPoly) -> PyResult<(PyPoly, PyPoly)> {
        let (p, q) = ctx()
            .poly_cancel_include(&self.inner, &g.inner)
            .map_err(err)?;
        Ok((pp(p), pp(q)))
    }

    /// `f.rat_clear_denoms(g)`.
    fn rat_clear_denoms(&self, g: &PyPoly) -> PyResult<(PyPoly, PyPoly)> {
        let (p, q) = ctx().rat_clear_denoms(&self.inner, &g.inner).map_err(err)?;
        Ok((pp(p), pp(q)))
    }

    fn set_domain(&self, kind: &str, dgens: Vec<Bound<'_, PyAny>>) -> PyResult<PyPoly> {
        let dom = ctx().domain_of(&domain_spec(kind, require_all(&dgens)?)?);
        ctx()
            .poly_set_domain(&self.inner, &dom)
            .map(pp)
            .map_err(err)
    }
}
