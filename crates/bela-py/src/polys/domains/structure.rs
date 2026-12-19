//! The structure of domains: their attributes, associated rings and
//! fields, unification, and composite domains over them.
use bela_polytools::prelude::DomainsContext as _;
use bela_polytools::prelude::NumberfieldsContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use std::sync::Arc;

use pyo3::exceptions::PyAttributeError;
use pyo3::prelude::*;
use pyo3::types::PyTuple;
use bela_polys::anp::AlgDom;
use bela_polys::densebasic::Dmp;
use bela_polys::domain::{Coef, Dom};
use bela_polys::rings::Gen;

use super::elements::{Anp, Expression, GaussianInteger, GaussianRational, ModInt};
use super::errors::poly_error;
use super::mpq::Mpq;
use super::wrap_dom;
use crate::{Out, ctx};

type Obj = Py<PyAny>;

fn gens_tuple<'py>(py: Python<'py>, gs: &[Gen]) -> PyResult<Bound<'py, PyTuple>> {
    let c = ctx();
    PyTuple::new(py, gs.iter().map(|g| Out(c.gen_expr(g))))
}

/// The attributes of a `MonogenicFiniteExtension`.
const FINEXT_ATTRS: [&str; 9] = [
    "domain",
    "dom",
    "rank",
    "modulus",
    "mod",
    "ring",
    "symbol",
    "generator",
    "basis",
];

/// The other attributes of a domain (`K.domain`, `K.symbols`, `K.mod`, ...).
pub(crate) fn attr(py: Python<'_>, d: &Dom, name: &str) -> PyResult<Obj> {
    let some = |b: Bound<'_, PyAny>| Ok(b.unbind());
    match (name, d) {
        ("domain" | "dom", Dom::Poly(r) | Dom::Frac(r)) => some(wrap_dom(py, r.dom.clone())?),
        (_, Dom::FinExt(e)) if FINEXT_ATTRS.contains(&name) => {
            some(super::super::extensions::attr(py, e, name)?)
        }
        (_, Dom::Agca(_)) if crate::polys::agca::rings::ATTRS.contains(&name) => {
            some(crate::polys::agca::rings::attr(py, d, name)?)
        }
        ("domain" | "dom", Dom::FF(_) | Dom::ZZ_I) => some(wrap_dom(py, Dom::ZZ)?),
        ("domain" | "dom", Dom::Alg(_) | Dom::QQ_I) => some(wrap_dom(py, Dom::QQ)?),
        ("symbols", Dom::Poly(r) | Dom::Frac(r)) => some(gens_tuple(py, &r.symbols)?.into_any()),
        // `K.gens`: the ring's (or field's) generators as its elements.
        ("gens", Dom::Poly(r) | Dom::Frac(r)) => {
            let gs = (0..r.symbols.len())
                .map(|i| {
                    let g = bela_polys::rings::SPoly::generator(r, i);
                    let c = match d {
                        Dom::Poly(_) => Coef::Poly(Arc::new(g)),
                        _ => Coef::Frac(Arc::new(
                            bela_polys::fields::SFrac::from_poly(g).map_err(poly_error)?,
                        )),
                    };
                    crate::polys::conv::coef_out(py, &c, d)
                })
                .collect::<PyResult<Vec<_>>>()?;
            some(PyTuple::new(py, gs)?.into_any())
        }
        ("ring", Dom::Poly(r)) => some(crate::polys::rings::ring_obj(py, r)?.into_any()),
        ("field", Dom::Frac(r)) => some(crate::polys::fields::field_obj(py, r)?.into_any()),
        ("order", Dom::Poly(r) | Dom::Frac(r)) => {
            some(crate::polys::orderings::order_obj(py, r.order)?)
        }
        ("ngens", Dom::Poly(r) | Dom::Frac(r)) => {
            some(r.symbols.len().into_pyobject(py)?.into_any())
        }
        ("mod", Dom::FF(f)) => some(f.p.clone().into_pyobject(py)?.into_any()),
        ("sym", Dom::FF(f)) => some(pyo3::types::PyBool::new(py, f.sym).to_owned().into_any()),
        ("prec" | "precision", Dom::RR(p) | Dom::CC(p)) => some(p.into_pyobject(py)?.into_any()),
        ("has_default_precision", Dom::RR(p) | Dom::CC(p)) => {
            some(pyo3::types::PyBool::new(py, *p == 53).to_owned().into_any())
        }
        ("_default_precision", Dom::RR(_) | Dom::CC(_)) => {
            some(53i64.into_pyobject(py)?.into_any())
        }
        ("dps", Dom::RR(p) | Dom::CC(p)) => some(
            bela_core::bela_mp::mpf::prec_to_dps(*p)
                .into_pyobject(py)?
                .into_any(),
        ),
        // `K.one / K._max_denom`: an `mpc` for `CC`, as SymPy's.
        ("tolerance", Dom::RR(p) | Dom::CC(p)) => some(
            py.import("sympy_bela.polys.domains.realfield")?
                .call_method1("_tolerance", (*p, matches!(d, Dom::CC(_))))?,
        ),
        ("ext", Dom::Alg(k)) => some(super::super::numberfields::subfield::field_ext(py, k)?),
        ("orig_ext", Dom::Alg(k)) => {
            some(PyTuple::new(py, ctx().field_orig_ext(k).into_iter().map(Out))?.into_any())
        }
        ("symbols" | "gens", Dom::Alg(k)) => some(
            PyTuple::new(
                py,
                [super::super::numberfields::subfield::field_ext(py, k)?],
            )?
            .into_any(),
        ),
        ("ngens", Dom::Alg(_)) => some(1usize.into_pyobject(py)?.into_any()),
        ("unit", Dom::Alg(k)) => some(super::elements::alg_element(
            py,
            &[
                num_rational::BigRational::from_integer(1.into()),
                num_rational::BigRational::from_integer(0.into()),
            ],
            k,
        )?),
        // `K.mod`: the minimal polynomial of the generator as a `DMP`.
        ("mod", Dom::Alg(k)) => {
            let rep = k.modulus.iter().map(|q| Coef::Rat(q.clone())).collect();
            let m = crate::polys::polyclasses::PyDMP::new(Dmp::L(rep), 0, Dom::QQ);
            some(Bound::new(py, m)?.into_any())
        }
        _ => Err(PyAttributeError::new_err(format!(
            "'{}' object has no attribute '{name}'",
            super::kind(d)
        ))),
    }
}

/// The name of a ground domain as `Poly`'s native constructor takes it.
fn ground_spec(d: &Dom) -> PyResult<String> {
    Ok(match d {
        Dom::ZZ | Dom::QQ | Dom::ZZ_I | Dom::QQ_I => d.name(),
        Dom::RR(p) => format!("RR_{p}"),
        Dom::CC(p) => format!("CC_{p}"),
        Dom::FF(f) if f.is_field() => {
            format!("GF({},{})", f.p, if f.sym { "True" } else { "False" })
        }
        _ => {
            return Err(pyo3::exceptions::PyNotImplementedError::new_err(format!(
                "Poly over {}",
                d.name()
            )));
        }
    })
}

/// `(kind, gens)` of a domain for `Poly`'s native constructor.
pub(crate) fn spec(d: &Dom) -> PyResult<(String, Vec<Out>)> {
    let c = ctx();
    Ok(match d {
        Dom::EX(_) => ("EX".into(), vec![]),
        Dom::Poly(r) => (
            format!("{}[]", ground_spec(&r.dom)?),
            r.symbols.iter().map(|g| Out(c.gen_expr(g))).collect(),
        ),
        Dom::Frac(r) => (
            format!("{}()", ground_spec(&r.dom)?),
            r.symbols.iter().map(|g| Out(c.gen_expr(g))).collect(),
        ),
        _ => (ground_spec(d)?, vec![]),
    })
}

/// `K.dtype`.
pub(crate) fn dtype<'py>(py: Python<'py>, d: &Dom) -> PyResult<Bound<'py, PyAny>> {
    Ok(match d {
        Dom::ZZ => py.import("builtins")?.getattr("int")?,
        Dom::QQ => py.get_type::<Mpq>().into_any(),
        Dom::FF(_) => py.get_type::<ModInt>().into_any(),
        Dom::ZZ_I => py.get_type::<GaussianInteger>().into_any(),
        Dom::QQ_I => py.get_type::<GaussianRational>().into_any(),
        Dom::RR(p) | Dom::CC(p) => py
            .import("sympy_bela.polys.domains.realfield")?
            .call_method1("_dtype", (*p, matches!(d, Dom::CC(_))))?,
        Dom::EX(_) => py.get_type::<Expression>().into_any(),
        Dom::EXRAW(_) => py.import("sympy_bela.sympy")?.getattr("sympify")?,
        Dom::Alg(_) => py.get_type::<Anp>().into_any(),
        Dom::Poly(_) | Dom::Frac(_) => {
            return Err(PyAttributeError::new_err("dtype of a composite domain"));
        }
        Dom::FinExt(_) => py.get_type::<super::elements::ExtElem>().into_any(),
        Dom::Agca(_) => crate::polys::agca::elements::dtype(py, d)?,
    })
}

/// `AlgebraicField(K, *ext, alias=alias)`.
pub(crate) fn algebraic_field(
    k: &Dom,
    ext: &[Bound<'_, PyAny>],
    alias: Option<&Bound<'_, PyAny>>,
) -> PyResult<Dom> {
    super::super::algebraic_field(k, ext, alias)
}

/// `K(rep)` for an algebraic field: an element from its coefficients.
pub(crate) fn alg_new<'py>(
    py: Python<'py>,
    k: &Arc<AlgDom>,
    args: &Bound<'py, PyTuple>,
) -> PyResult<Bound<'py, PyAny>> {
    let a = args.get_item(0)?;
    let d = Dom::Alg(k.clone());
    let c = if a.is_instance_of::<pyo3::types::PyList>() {
        let mut v = vec![];
        for x in a.try_iter()? {
            match super::convert::convert(&x?, &Dom::QQ)? {
                bela_polys::domain::Coef::Rat(q) => v.push(q),
                _ => unreachable!(),
            }
        }
        while v
            .first()
            .is_some_and(|q| *q == num_rational::BigRational::default())
        {
            v.remove(0);
        }
        let rep = bela_polys::domain::Coef::Alg(Arc::new(v));
        // Reduce modulo the minimal polynomial.
        d.mul(&rep, &d.one())
    } else {
        super::convert::convert(&a, &d)?
    };
    super::convert::to_py(py, &c, &d)
}
