//! The methods of `DMP`, each a dense function of `bela-polys` on the
//! representation.

use pyo3::IntoPyObjectExt;
use pyo3::exceptions::{PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyTuple};
use bela_polys::densearith as da;
use bela_polys::densebasic::{self as db, Dmp};
use bela_polys::densetools as dt;
use bela_polys::domain::Coef;
use bela_polys::euclidtools as eu;
use bela_polys::sqfreetools as sq;
use bela_polys_factor::factortools as ft;

use super::dmp::{PyDMP, int_arg, tuple, var_arg};
use crate::polys::conv::{Deg, Py2, coef_in, coef_out, dom_of, dom_to_py};
use crate::polys::errors::perr;

type Obj<'py> = Bound<'py, PyAny>;

fn obj<'py>(py: Python<'py>, f: PyDMP) -> PyResult<Obj<'py>> {
    Ok(Bound::new(py, f)?.into_any())
}

/// `[(f, k), ...]` as a Python list.
fn pairs<'py>(py: Python<'py>, f: &PyDMP, fs: Vec<(Dmp, usize)>) -> PyResult<Obj<'py>> {
    let items = fs
        .into_iter()
        .map(|(g, k)| tuple(py, vec![obj(py, f.per(g))?, k.into_bound_py_any(py)?]))
        .collect::<PyResult<Vec<_>>>()?;
    items.into_bound_py_any(py)
}

#[pymethods]
impl PyDMP {
    /// A missing attribute, named as SymPy's.
    fn __getattr__(slf: &Bound<'_, Self>, name: &str) -> PyResult<Py<PyAny>> {
        Err(crate::polys::no_attribute(
            slf.as_any(),
            name,
            Some("DMP_Python"),
        ))
    }

    #[new]
    #[pyo3(signature = (rep, dom, lev=None))]
    fn py_new(rep: &Obj<'_>, dom: &Obj<'_>, lev: Option<usize>) -> PyResult<Self> {
        PyDMP::construct(rep, dom, lev)
    }

    /// `cls(dict(zip(monoms, coeffs)), dom, lev)`.
    #[classmethod]
    fn from_monoms_coeffs<'py>(
        cls: &Bound<'py, pyo3::types::PyType>,
        monoms: &Obj<'py>,
        coeffs: &Obj<'py>,
        lev: usize,
        dom: &Obj<'py>,
    ) -> PyResult<Obj<'py>> {
        let d = PyDict::new(cls.py());
        for (m, c) in monoms.try_iter()?.zip(coeffs.try_iter()?) {
            d.set_item(m?, c?)?;
        }
        cls.call1((d, dom, lev))
    }

    /// The nested lists of SymPy numbers converted into `dom`.
    #[staticmethod]
    fn from_sympy_list(rep: &Obj<'_>, lev: usize, dom: &Obj<'_>) -> PyResult<Self> {
        PyDMP::from_py(rep, lev, dom_of(dom)?)
    }

    #[staticmethod]
    fn from_list(rep: &Obj<'_>, lev: usize, dom: &Obj<'_>) -> PyResult<Self> {
        PyDMP::from_py(rep, lev, dom_of(dom)?)
    }

    #[staticmethod]
    fn from_dict(rep: &Bound<'_, PyDict>, lev: usize, dom: &Obj<'_>) -> PyResult<Self> {
        let k = dom_of(dom)?;
        let mut terms = vec![];
        for (m, c) in rep.iter() {
            let m: Vec<usize> = match m.extract::<usize>() {
                Ok(i) => vec![i],
                Err(_) => m.extract()?,
            };
            terms.push((m, coef_in(&c, &k)?));
        }
        Ok(PyDMP::new(db::dmp_from_dict(&terms, lev, &k), lev, k))
    }

    #[staticmethod]
    fn zero(lev: usize, dom: &Obj<'_>) -> PyResult<Self> {
        Ok(PyDMP::new(db::dmp_zero(lev), lev, dom_of(dom)?))
    }

    #[staticmethod]
    fn one(lev: usize, dom: &Obj<'_>) -> PyResult<Self> {
        let k = dom_of(dom)?;
        Ok(PyDMP::new(db::dmp_one(lev, &k), lev, k))
    }

    // -- representation -------------------------------------------------------

    #[getter]
    fn lev(&self) -> usize {
        self.lev
    }

    #[getter]
    fn dom<'py>(&self, py: Python<'py>) -> PyResult<Obj<'py>> {
        dom_to_py(py, &self.dom)
    }

    #[getter]
    fn _rep<'py>(&self, py: Python<'py>) -> PyResult<Obj<'py>> {
        self.to_list(py)
    }

    /// `f.rep`, deprecated since SymPy 1.13 for `f.to_list()`.
    #[getter]
    fn rep<'py>(&self, py: Python<'py>) -> PyResult<Obj<'py>> {
        let _out = crate::polys::conv::with_out_dom(&self.dom);
        let kw = pyo3::types::PyDict::new(py);
        kw.set_item("deprecated_since_version", "1.13")?;
        kw.set_item("active_deprecations_target", "dmp-rep")?;
        kw.set_item("stacklevel", 2)?;
        py.import("sympy_bela.utilities.exceptions")?
            .getattr("sympy_deprecation_warning")?
            .call(
                ("Accessing the DMP.rep attribute is deprecated. Use to_list() instead.",),
                Some(&kw),
            )?;
        self.rep.clone().py(py)
    }

    fn to_list<'py>(&self, py: Python<'py>) -> PyResult<Obj<'py>> {
        if let Some(rep) = &self.raw_rep {
            return crate::native::convert::to_py(py, rep.clone(), None);
        }
        let _out = crate::polys::conv::with_out_dom(&self.dom);
        self.rep.clone().py(py)
    }

    /// `(DMP, (f.to_list(), f.dom, f.lev))`, for pickling and copying.
    fn __reduce__<'py>(slf: &Bound<'py, Self>) -> PyResult<Bound<'py, PyTuple>> {
        let py = slf.py();
        let f = slf.get();
        let args = (f.to_list(py)?, f.dom(py)?, f.lev).into_pyobject(py)?;
        PyTuple::new(py, [slf.get_type().into_any(), args.into_any()])
    }

    #[pyo3(signature = (zero=false))]
    fn to_dict<'py>(&self, py: Python<'py>, zero: bool) -> PyResult<Obj<'py>> {
        let d = PyDict::new(py);
        let terms = if zero {
            db::dmp_to_dict_zero(&self.rep, self.lev, &self.dom)
        } else {
            db::dmp_to_dict(&self.rep, self.lev)
        };
        for (m, c) in terms {
            d.set_item(PyTuple::new(py, m)?, coef_out(py, &c, &self.dom)?)?;
        }
        Ok(d.into_any())
    }

    #[pyo3(signature = (zero=false))]
    fn to_sympy_dict<'py>(&self, py: Python<'py>, zero: bool) -> PyResult<Obj<'py>> {
        let d = PyDict::new(py);
        let terms = if zero {
            db::dmp_to_dict_zero(&self.rep, self.lev, &self.dom)
        } else {
            db::dmp_to_dict(&self.rep, self.lev)
        };
        let ctx = bela_core::Context::global();
        for (m, c) in terms {
            let e = bela_polytools::bridge::to_sympy(ctx, &c);
            d.set_item(PyTuple::new(py, m)?, crate::Out(e))?;
        }
        Ok(d.into_any())
    }

    fn convert(&self, dom: &Obj<'_>) -> PyResult<Self> {
        Ok(self.convert_to(&dom_of(dom)?))
    }

    #[allow(non_snake_case)]
    fn unify_DMP<'py>(&self, py: Python<'py>, g: &Obj<'py>) -> PyResult<Obj<'py>> {
        let (f, g) = self.unify(g)?;
        tuple(py, vec![obj(py, f)?, obj(py, g)?])
    }

    fn terms<'py>(&self, py: Python<'py>) -> PyResult<Obj<'py>> {
        let items = db::dmp_list_terms(&self.rep, self.lev, &self.dom)
            .into_iter()
            .map(|(m, c)| {
                tuple(
                    py,
                    vec![
                        PyTuple::new(py, m)?.into_any(),
                        coef_out(py, &c, &self.dom)?,
                    ],
                )
            })
            .collect::<PyResult<Vec<_>>>()?;
        items.into_bound_py_any(py)
    }

    fn monoms<'py>(&self, py: Python<'py>) -> PyResult<Obj<'py>> {
        let items = db::dmp_list_terms(&self.rep, self.lev, &self.dom)
            .into_iter()
            .map(|(m, _)| Ok(PyTuple::new(py, m)?.into_any()))
            .collect::<PyResult<Vec<_>>>()?;
        items.into_bound_py_any(py)
    }

    fn coeffs<'py>(&self, py: Python<'py>) -> PyResult<Obj<'py>> {
        let items = db::dmp_list_terms(&self.rep, self.lev, &self.dom)
            .into_iter()
            .map(|(_, c)| coef_out(py, &c, &self.dom))
            .collect::<PyResult<Vec<_>>>()?;
        items.into_bound_py_any(py)
    }

    // -- properties -----------------------------------------------------------

    #[getter]
    fn is_zero(&self) -> bool {
        db::dmp_zero_p(&self.rep, self.lev)
    }

    #[getter]
    fn is_one(&self) -> bool {
        db::dmp_one_p(&self.rep, self.lev, &self.dom)
    }

    #[getter]
    fn is_ground(&self) -> bool {
        db::dmp_ground_p(&self.rep, None, self.lev)
    }

    #[getter]
    fn is_sqf(&self) -> PyResult<bool> {
        sq::dmp_sqf_p(&self.rep, self.lev, &self.dom).map_err(perr)
    }

    #[getter]
    fn is_monic(&self) -> bool {
        self.dom
            .is_one(&db::dmp_ground_lc(&self.rep, self.lev, &self.dom))
    }

    #[getter]
    fn is_primitive(&self) -> bool {
        self.dom
            .is_one(&dt::dmp_ground_content(&self.rep, self.lev, &self.dom))
    }

    #[getter]
    fn is_linear(&self) -> bool {
        self.total_degrees().all(|d| d <= 1)
    }

    #[getter]
    fn is_quadratic(&self) -> bool {
        self.total_degrees().all(|d| d <= 2)
    }

    #[getter]
    fn is_monomial(&self) -> bool {
        db::dmp_to_dict(&self.rep, self.lev).len() <= 1
    }

    #[getter]
    fn is_homogeneous(&self) -> bool {
        let mut d = self.total_degrees();
        match d.next() {
            Some(first) => d.all(|x| x == first),
            None => true,
        }
    }

    // -- degrees and coefficients -------------------------------------------

    #[pyo3(signature = (j=None))]
    fn degree<'py>(&self, py: Python<'py>, j: Option<&Obj<'py>>) -> PyResult<Obj<'py>> {
        let j = match j {
            Some(j) => var_arg(j, self.lev)?,
            None => 0,
        };
        Deg(db::dmp_degree_in(&self.rep, j, self.lev)).py(py)
    }

    fn degree_list<'py>(&self, py: Python<'py>) -> PyResult<Obj<'py>> {
        let ds = db::dmp_degree_list(&self.rep, self.lev)
            .into_iter()
            .map(|d| Deg(d).py(py))
            .collect::<PyResult<Vec<_>>>()?;
        tuple(py, ds)
    }

    fn total_degree(&self) -> usize {
        self.total_degrees().max().unwrap_or(0)
    }

    #[allow(non_snake_case)]
    fn LC<'py>(&self, py: Python<'py>) -> PyResult<Obj<'py>> {
        coef_out(
            py,
            &db::dmp_ground_lc(&self.rep, self.lev, &self.dom),
            &self.dom,
        )
    }

    #[allow(non_snake_case)]
    fn TC<'py>(&self, py: Python<'py>) -> PyResult<Obj<'py>> {
        coef_out(
            py,
            &db::dmp_ground_tc(&self.rep, self.lev, &self.dom),
            &self.dom,
        )
    }

    #[pyo3(signature = (*n))]
    fn nth<'py>(&self, py: Python<'py>, n: &Bound<'py, PyTuple>) -> PyResult<Obj<'py>> {
        let mut idx = vec![];
        for i in n.iter() {
            match (i.cast::<pyo3::types::PyInt>().is_ok(), i.extract::<usize>()) {
                (true, Ok(i)) => idx.push(i),
                _ => return Err(PyTypeError::new_err("a sequence of integers expected")),
            }
        }
        if idx.len() != self.lev + 1 {
            return Err(PyValueError::new_err(format!(
                "Exactly {} integers expected",
                self.lev + 1
            )));
        }
        coef_out(
            py,
            &db::dmp_ground_nth(&self.rep, &idx, self.lev, &self.dom),
            &self.dom,
        )
    }

    fn max_norm<'py>(&self, py: Python<'py>) -> PyResult<Obj<'py>> {
        coef_out(
            py,
            &da::dmp_max_norm(&self.rep, self.lev, &self.dom),
            &self.dom,
        )
    }

    fn l1_norm<'py>(&self, py: Python<'py>) -> PyResult<Obj<'py>> {
        coef_out(
            py,
            &da::dmp_l1_norm(&self.rep, self.lev, &self.dom),
            &self.dom,
        )
    }

    fn exclude<'py>(&self, py: Python<'py>) -> PyResult<Obj<'py>> {
        let (j, f, u) = db::dmp_exclude(&self.rep, self.lev, &self.dom);
        tuple(
            py,
            vec![
                j.into_bound_py_any(py)?,
                obj(py, PyDMP::new(f, u, self.dom.clone()))?,
            ],
        )
    }

    // -- arithmetic -----------------------------------------------------------

    fn __neg__(slf: &Bound<'_, Self>) -> PyResult<Py<PyAny>> {
        slf.call_method0("neg").map(Bound::unbind)
    }

    fn __pos__(&self) -> Self {
        self.clone()
    }

    fn __abs__(slf: &Bound<'_, Self>) -> PyResult<Py<PyAny>> {
        slf.call_method0("abs").map(Bound::unbind)
    }

    fn sqr(&self) -> Self {
        self.per(da::dmp_sqr(&self.rep, self.lev, &self.dom))
    }

    fn __rsub__(slf: &Bound<'_, Self>, g: &Obj<'_>) -> PyResult<Py<PyAny>> {
        slf.neg()?.call_method1("__add__", (g,)).map(Bound::unbind)
    }

    fn __pow__(slf: &Bound<'_, Self>, n: &Obj<'_>, _m: &Obj<'_>) -> PyResult<Py<PyAny>> {
        slf.call_method1("pow", (n,)).map(Bound::unbind)
    }

    fn __divmod__(slf: &Bound<'_, Self>, g: &Obj<'_>) -> PyResult<Py<PyAny>> {
        slf.call_method1("div", (g,)).map(Bound::unbind)
    }

    fn __mod__(slf: &Bound<'_, Self>, g: &Obj<'_>) -> PyResult<Py<PyAny>> {
        slf.call_method1("rem", (g,)).map(Bound::unbind)
    }

    // -- division -------------------------------------------------------------

    fn pdiv<'py>(&self, py: Python<'py>, g: &Obj<'py>) -> PyResult<Obj<'py>> {
        let (f, g) = self.unify(g)?;
        let (q, r) = da::dmp_pdiv(&f.rep, &g.rep, f.lev, &f.dom).map_err(perr)?;
        tuple(py, vec![obj(py, f.per(q))?, obj(py, f.per(r))?])
    }

    fn pquo(&self, g: &Obj<'_>) -> PyResult<Self> {
        let (f, g) = self.unify(g)?;
        f.per_r(da::dmp_pquo(&f.rep, &g.rep, f.lev, &f.dom))
    }

    fn prem(&self, g: &Obj<'_>) -> PyResult<Self> {
        let (f, g) = self.unify(g)?;
        f.per_r(da::dmp_prem(&f.rep, &g.rep, f.lev, &f.dom))
    }

    fn pexquo(&self, g: &Obj<'_>) -> PyResult<Self> {
        let (f, g) = self.unify(g)?;
        da::dmp_pexquo(&f.rep, &g.rep, f.lev, &f.dom)
            .map(|r| f.per(r))
            .map_err(|e| crate::polys::errors::dense_quotient_err(&f.rep, &g.rep, &f.dom, e))
    }

    // -- calculus and evaluation --------------------------------------------

    #[pyo3(signature = (m=None, j=None))]
    fn diff(&self, m: Option<&Obj<'_>>, j: Option<&Obj<'_>>) -> PyResult<Self> {
        let m = match m {
            Some(m) => int_arg(m)?.max(0) as usize,
            None => 1,
        };
        let j = match j {
            Some(j) => var_arg(j, self.lev)?,
            None => 0,
        };
        self.per_r(dt::dmp_diff_in(&self.rep, m, j, self.lev, &self.dom))
    }

    #[pyo3(signature = (a, j=None))]
    fn eval<'py>(&self, py: Python<'py>, a: &Obj<'py>, j: Option<&Obj<'py>>) -> PyResult<Obj<'py>> {
        let j = match j {
            Some(j) => var_arg(j, self.lev)?,
            None => 0,
        };
        let a = coef_in(a, &self.dom)?;
        if self.lev == 0 {
            return coef_out(py, &dt::dup_eval(self.rep.leaf(), &a, &self.dom), &self.dom);
        }
        let rep = dt::dmp_eval_in(&self.rep, &a, j, self.lev, &self.dom).map_err(perr)?;
        obj(py, PyDMP::new(rep, self.lev - 1, self.dom.clone()))
    }

    fn compose(&self, g: &Obj<'_>) -> PyResult<Self> {
        let (f, g) = self.unify(g)?;
        Ok(f.per(dt::dmp_compose(&f.rep, &g.rep, f.lev, &f.dom)))
    }

    fn decompose<'py>(&self, py: Python<'py>) -> PyResult<Obj<'py>> {
        let fs = dt::dup_decompose(self.univariate()?, &self.dom).map_err(perr)?;
        let items = fs
            .into_iter()
            .map(|g| obj(py, self.per(Dmp::L(g))))
            .collect::<PyResult<Vec<_>>>()?;
        items.into_bound_py_any(py)
    }

    fn sturm<'py>(&self, py: Python<'py>) -> PyResult<Obj<'py>> {
        let fs =
            bela_polys_roots::bounds::dup_sturm(self.univariate()?, &self.dom).map_err(perr)?;
        let items = fs
            .into_iter()
            .map(|g| obj(py, self.per(Dmp::L(g))))
            .collect::<PyResult<Vec<_>>>()?;
        items.into_bound_py_any(py)
    }

    fn trunc(&self, p: &Obj<'_>) -> PyResult<Self> {
        let p = coef_in(p, &self.dom)?;
        self.per_r(dt::dmp_ground_trunc(&self.rep, &p, self.lev, &self.dom))
    }

    fn monic(&self) -> PyResult<Self> {
        self.per_r(dt::dmp_ground_monic(&self.rep, self.lev, &self.dom))
    }

    fn content<'py>(&self, py: Python<'py>) -> PyResult<Obj<'py>> {
        coef_out(
            py,
            &dt::dmp_ground_content(&self.rep, self.lev, &self.dom),
            &self.dom,
        )
    }

    fn primitive<'py>(&self, py: Python<'py>) -> PyResult<Obj<'py>> {
        let (c, f) = dt::dmp_ground_primitive(&self.rep, self.lev, &self.dom).map_err(perr)?;
        tuple(
            py,
            vec![coef_out(py, &c, &self.dom)?, obj(py, self.per(f))?],
        )
    }

    // -- gcds, resultants, factorization --------------------------------------

    fn cofactors<'py>(&self, py: Python<'py>, g: &Obj<'py>) -> PyResult<Obj<'py>> {
        let (f, g) = self.unify(g)?;
        let (h, a, b) = eu::dmp_inner_gcd(&f.rep, &g.rep, f.lev, &f.dom).map_err(perr)?;
        tuple(
            py,
            vec![obj(py, f.per(h))?, obj(py, f.per(a))?, obj(py, f.per(b))?],
        )
    }

    fn gcd(&self, g: &Obj<'_>) -> PyResult<Self> {
        let (f, g) = self.unify(g)?;
        f.per_r(eu::dmp_gcd(&f.rep, &g.rep, f.lev, &f.dom))
    }

    fn lcm(&self, g: &Obj<'_>) -> PyResult<Self> {
        let (f, g) = self.unify(g)?;
        f.per_r(eu::dmp_lcm(&f.rep, &g.rep, f.lev, &f.dom))
    }

    #[pyo3(signature = (g, include=true))]
    fn cancel<'py>(&self, py: Python<'py>, g: &Obj<'py>, include: bool) -> PyResult<Obj<'py>> {
        let (f, g) = self.unify(g)?;
        if include {
            let (p, q) = eu::dmp_cancel(&f.rep, &g.rep, f.lev, &f.dom).map_err(perr)?;
            return tuple(py, vec![obj(py, f.per(p))?, obj(py, f.per(q))?]);
        }
        let (cp, cq, p, q) = eu::dmp_cancel_parts(&f.rep, &g.rep, f.lev, &f.dom).map_err(perr)?;
        let items = vec![
            coef_out(py, &cp, &self.dom)?,
            coef_out(py, &cq, &self.dom)?,
            obj(py, f.per(p))?,
            obj(py, f.per(q))?,
        ];
        tuple(py, items)
    }

    fn subresultants<'py>(&self, py: Python<'py>, g: &Obj<'py>) -> PyResult<Obj<'py>> {
        let (f, g) = self.unify(g)?;
        let prs = if f.lev == 0 {
            eu::dup_subresultants(f.rep.leaf(), g.rep.leaf(), &f.dom)
                .map(|v| v.into_iter().map(Dmp::L).collect::<Vec<_>>())
        } else {
            eu::dmp_subresultants(&f.rep, &g.rep, f.lev, &f.dom)
        }
        .map_err(perr)?;
        let items = prs
            .into_iter()
            .map(|h| obj(py, f.per(h)))
            .collect::<PyResult<Vec<_>>>()?;
        items.into_bound_py_any(py)
    }

    #[pyo3(signature = (g, includePRS=false))]
    #[allow(non_snake_case)]
    fn resultant<'py>(
        &self,
        py: Python<'py>,
        g: &Obj<'py>,
        includePRS: bool,
    ) -> PyResult<Obj<'py>> {
        let (f, g) = self.unify(g)?;
        if includePRS {
            let (res, prs) = if f.lev == 0 {
                let (r, prs) =
                    eu::dup_prs_resultant(f.rep.leaf(), g.rep.leaf(), &f.dom).map_err(perr)?;
                (
                    coef_out(py, &r, &self.dom)?,
                    prs.into_iter().map(Dmp::L).collect::<Vec<_>>(),
                )
            } else {
                let (r, prs) =
                    eu::dmp_prs_resultant(&f.rep, &g.rep, f.lev, &f.dom).map_err(perr)?;
                (obj(py, PyDMP::new(r, f.lev - 1, f.dom.clone()))?, prs)
            };
            let prs = prs
                .into_iter()
                .map(|h| obj(py, f.per(h)))
                .collect::<PyResult<Vec<_>>>()?;
            return tuple(py, vec![res, prs.into_bound_py_any(py)?]);
        }
        if f.lev == 0 {
            let r = eu::dup_resultant(f.rep.leaf(), g.rep.leaf(), &f.dom).map_err(perr)?;
            return coef_out(py, &r, &self.dom);
        }
        let r = eu::dmp_resultant(&f.rep, &g.rep, f.lev, &f.dom).map_err(perr)?;
        obj(py, PyDMP::new(r, f.lev - 1, f.dom.clone()))
    }

    fn discriminant<'py>(&self, py: Python<'py>) -> PyResult<Obj<'py>> {
        if self.lev == 0 {
            let r = eu::dup_discriminant(self.rep.leaf(), &self.dom).map_err(perr)?;
            return coef_out(py, &r, &self.dom);
        }
        let r = eu::dmp_discriminant(&self.rep, self.lev, &self.dom).map_err(perr)?;
        obj(py, PyDMP::new(r, self.lev - 1, self.dom.clone()))
    }

    fn half_gcdex<'py>(&self, py: Python<'py>, g: &Obj<'py>) -> PyResult<Obj<'py>> {
        let (f, g) = self.unify(g)?;
        let (s, h) = eu::dup_half_gcdex(f.univariate()?, g.univariate()?, &f.dom).map_err(perr)?;
        tuple(
            py,
            vec![obj(py, f.per(Dmp::L(s)))?, obj(py, f.per(Dmp::L(h)))?],
        )
    }

    fn gcdex<'py>(&self, py: Python<'py>, g: &Obj<'py>) -> PyResult<Obj<'py>> {
        let (f, g) = self.unify(g)?;
        let (s, t, h) = eu::dup_gcdex(f.univariate()?, g.univariate()?, &f.dom).map_err(perr)?;
        let w = |p| obj(py, f.per(Dmp::L(p)));
        tuple(py, vec![w(s)?, w(t)?, w(h)?])
    }

    fn invert(&self, g: &Obj<'_>) -> PyResult<Self> {
        let (f, g) = self.unify(g)?;
        let s = eu::dup_invert(f.univariate()?, g.univariate()?, &f.dom).map_err(perr)?;
        Ok(f.per(Dmp::L(s)))
    }

    fn sqf_part(&self) -> PyResult<Self> {
        self.per_r(sq::dmp_sqf_part(&self.rep, self.lev, &self.dom))
    }

    #[pyo3(signature = (all=false))]
    fn sqf_list<'py>(&self, py: Python<'py>, all: bool) -> PyResult<Obj<'py>> {
        let (c, fs) = sq::dmp_sqf_list(&self.rep, self.lev, &self.dom, all).map_err(perr)?;
        tuple(py, vec![coef_out(py, &c, &self.dom)?, pairs(py, self, fs)?])
    }

    fn factor_list<'py>(&self, py: Python<'py>) -> PyResult<Obj<'py>> {
        let (c, fs) = ft::dmp_factor_list(&self.rep, self.lev, &self.dom).map_err(perr)?;
        tuple(py, vec![coef_out(py, &c, &self.dom)?, pairs(py, self, fs)?])
    }

    fn factor_list_include<'py>(&self, py: Python<'py>) -> PyResult<Obj<'py>> {
        let fs = ft::dmp_factor_list_include(&self.rep, self.lev, &self.dom).map_err(perr)?;
        self.factor_pairs(py, fs)
    }

    #[pyo3(signature = (all=false))]
    fn sqf_list_include<'py>(&self, py: Python<'py>, all: bool) -> PyResult<Obj<'py>> {
        let fs = sq::dmp_sqf_list_include(&self.rep, self.lev, &self.dom, all).map_err(perr)?;
        self.factor_pairs(py, fs)
    }

    fn gff_list<'py>(&self, py: Python<'py>) -> PyResult<Obj<'py>> {
        PyDMP::gff_list_of(self, py)
    }

    fn sqf_norm<'py>(&self, py: Python<'py>) -> PyResult<Obj<'py>> {
        PyDMP::sqf_norm_of(self, py)
    }

    fn norm(&self) -> PyResult<Self> {
        PyDMP::norm_of(self)
    }

    fn lift(&self) -> PyResult<Self> {
        PyDMP::lift_of(self)
    }

    #[getter]
    fn is_cyclotomic(&self) -> PyResult<bool> {
        if self.lev != 0 {
            return Ok(false);
        }
        ft::dup_cyclotomic_p(self.rep.leaf(), &self.dom, false).map_err(perr)
    }

    #[getter]
    fn is_irreducible(&self) -> PyResult<bool> {
        ft::dmp_irreducible_p(&self.rep, self.lev, &self.dom).map_err(perr)
    }

    fn l2_norm_squared<'py>(&self, py: Python<'py>) -> PyResult<Obj<'py>> {
        let c = da::dmp_l2_norm_squared(&self.rep, self.lev, &self.dom);
        coef_out(py, &c, &self.dom)
    }

    fn clear_denoms<'py>(&self, py: Python<'py>) -> PyResult<Obj<'py>> {
        PyDMP::clear_denoms_of(self, py)
    }

    // -- calculus, shifts and transforms ---------------------------------------

    #[pyo3(signature = (m=None, j=None))]
    fn integrate(&self, m: Option<&Obj<'_>>, j: Option<&Obj<'_>>) -> PyResult<Self> {
        PyDMP::integrate_of(self, m, j)
    }

    fn revert(&self, n: usize) -> PyResult<Self> {
        PyDMP::revert_of(self, n)
    }

    fn shift(&self, a: &Obj<'_>) -> PyResult<Self> {
        PyDMP::shift_of(self, a)
    }

    fn shift_list(&self, a: &Obj<'_>) -> PyResult<Self> {
        PyDMP::shift_list_of(self, a)
    }

    fn transform(&self, p: &Obj<'_>, q: &Obj<'_>) -> PyResult<Self> {
        PyDMP::transform_of(self, p, q)
    }

    // -- roots ----------------------------------------------------------------

    fn cauchy_upper_bound(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        self.cauchy_bound(py, true)
    }

    fn cauchy_lower_bound(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        self.cauchy_bound(py, false)
    }

    fn mignotte_sep_bound_squared(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        self.mignotte_bound(py)
    }

    #[pyo3(signature = (inf=None, sup=None))]
    fn count_real_roots(
        &self,
        py: Python<'_>,
        inf: Option<&Obj<'_>>,
        sup: Option<&Obj<'_>>,
    ) -> PyResult<Py<PyAny>> {
        self.count_roots(py, inf, sup, false)
    }

    #[pyo3(signature = (inf=None, sup=None))]
    fn count_complex_roots(
        &self,
        py: Python<'_>,
        inf: Option<&Obj<'_>>,
        sup: Option<&Obj<'_>>,
    ) -> PyResult<Py<PyAny>> {
        self.count_roots(py, inf, sup, true)
    }

    #[pyo3(signature = (all=false, eps=None, inf=None, sup=None, fast=false, sqf=false))]
    #[allow(clippy::too_many_arguments)]
    fn intervals(
        &self,
        py: Python<'_>,
        all: bool,
        eps: Option<&Obj<'_>>,
        inf: Option<&Obj<'_>>,
        sup: Option<&Obj<'_>>,
        fast: bool,
        sqf: bool,
    ) -> PyResult<Py<PyAny>> {
        self.isolate(py, all, eps, inf, sup, fast, sqf)
    }

    #[pyo3(signature = (s, t, eps=None, steps=None, fast=false))]
    #[allow(clippy::too_many_arguments)]
    fn refine_root(
        &self,
        py: Python<'_>,
        s: &Obj<'_>,
        t: &Obj<'_>,
        eps: Option<&Obj<'_>>,
        steps: Option<&Obj<'_>>,
        fast: bool,
    ) -> PyResult<Py<PyAny>> {
        self.refine(py, s, t, eps, steps, fast)
    }

    // -- structure ------------------------------------------------------------

    fn all_coeffs<'py>(&self, py: Python<'py>) -> PyResult<Obj<'py>> {
        self.all_items(py, false, true)
    }

    fn all_monoms<'py>(&self, py: Python<'py>) -> PyResult<Obj<'py>> {
        self.all_items(py, true, false)
    }

    fn all_terms<'py>(&self, py: Python<'py>) -> PyResult<Obj<'py>> {
        self.all_items(py, true, true)
    }

    fn ground_new(&self, coeff: &Obj<'_>) -> PyResult<Self> {
        PyDMP::ground_new_of(self, coeff)
    }

    fn homogeneous_order<'py>(&self, py: Python<'py>) -> PyResult<Obj<'py>> {
        PyDMP::homogeneous_order_of(self, py)
    }

    fn homogenize(&self, s: i64) -> PyResult<Self> {
        PyDMP::homogenize_of(self, s)
    }

    #[pyo3(signature = (front=false))]
    fn inject(&self, py: Python<'_>, front: bool) -> PyResult<Self> {
        PyDMP::inject_of(self, py, front)
    }

    #[pyo3(signature = (dom, front=false))]
    fn eject(&self, dom: &Obj<'_>, front: bool) -> PyResult<Self> {
        PyDMP::eject_of(self, dom, front)
    }

    fn permute(&self, p: Vec<usize>) -> Self {
        self.per(db::dmp_permute(&self.rep, &p, self.lev, &self.dom))
    }

    fn deflate<'py>(&self, py: Python<'py>) -> PyResult<Obj<'py>> {
        let (j, f) = db::dmp_deflate(&self.rep, self.lev, &self.dom);
        self.monom_and(py, j, f)
    }

    fn terms_gcd<'py>(&self, py: Python<'py>) -> PyResult<Obj<'py>> {
        let (j, f) = db::dmp_terms_gcd(&self.rep, self.lev, &self.dom);
        self.monom_and(py, j, f)
    }

    #[pyo3(signature = (m, n, j=0))]
    fn slice(&self, m: usize, n: usize, j: usize) -> Self {
        PyDMP::slice_of(self, m, n, j)
    }

    fn to_tuple<'py>(&self, py: Python<'py>) -> PyResult<Obj<'py>> {
        self.tuples(py, &self.rep)
    }

    fn to_sympy_list<'py>(&self, py: Python<'py>) -> PyResult<Obj<'py>> {
        PyDMP::sympy_lists(py, &self.rep)
    }

    fn to_best(&self) -> Self {
        self.clone()
    }

    fn to_exact(&self, py: Python<'_>) -> PyResult<Self> {
        self.convert_by(py, "get_exact")
    }

    fn to_field(&self, py: Python<'_>) -> PyResult<Self> {
        self.convert_by(py, "get_field")
    }

    fn to_ring(&self, py: Python<'_>) -> PyResult<Self> {
        self.convert_by(py, "get_ring")
    }
}

impl PyDMP {
    /// The total degrees of the terms.
    pub(super) fn total_degrees(&self) -> impl Iterator<Item = usize> {
        db::dmp_to_dict(&self.rep, self.lev)
            .into_iter()
            .map(|(m, _): (Vec<usize>, Coef)| m.iter().sum())
    }
}
