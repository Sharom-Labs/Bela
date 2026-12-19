//! `DMP`'s structural methods: dense coefficient lists, the generators
//! (inject, eject, permute, homogenize), conversions to tuples and SymPy
//! lists, and equality.

use pyo3::IntoPyObjectExt;
use pyo3::prelude::*;
use pyo3::types::{PyList, PyTuple};
use bela_polys::densebasic::{self as db, Dmp, Monom};
use bela_polys::domain::{Coef, Dom};

use super::dmp::{PyDMP, tuple};
use crate::polys::conv::{coef_in, coef_out, dom_of, dom_to_py};

type Obj<'py> = Bound<'py, PyAny>;

/// SymPy's `PolynomialError` of `all_coeffs`, `all_monoms` and `all_terms`.
fn multivariate() -> PyErr {
    crate::PolynomialError::new_err("multivariate polynomials not supported")
}

/// SymPy's `AttributeError` of `dmp_inject`/`dmp_eject` off a polynomial ring.
fn no_ngens(dom: &Obj<'_>) -> PyErr {
    let name = dom
        .get_type()
        .name()
        .map(|n| n.to_string())
        .unwrap_or_default();
    pyo3::exceptions::PyAttributeError::new_err(format!("'{name}' object has no attribute 'ngens'"))
}

impl PyDMP {
    /// `all_terms()`: `((n - i,), c)` for every dense coefficient.
    pub(super) fn dense_terms(&self) -> PyResult<Vec<(usize, Coef)>> {
        if self.lev != 0 {
            return Err(multivariate());
        }
        let f = self.rep.leaf();
        if f.is_empty() {
            return Ok(vec![(0, self.dom.zero())]);
        }
        let n = f.len() - 1;
        Ok(f.iter()
            .enumerate()
            .map(|(i, c)| (n - i, c.clone()))
            .collect())
    }

    pub(super) fn all_items<'py>(
        &self,
        py: Python<'py>,
        monoms: bool,
        coeffs: bool,
    ) -> PyResult<Obj<'py>> {
        let items = self
            .dense_terms()?
            .into_iter()
            .map(|(n, c)| {
                let m = PyTuple::new(py, [n])?.into_any();
                let c = coef_out(py, &c, &self.dom)?;
                match (monoms, coeffs) {
                    (true, true) => tuple(py, vec![m, c]),
                    (true, false) => Ok(m),
                    _ => Ok(c),
                }
            })
            .collect::<PyResult<Vec<_>>>()?;
        items.into_bound_py_any(py)
    }

    /// `homogeneous_order()`: the common total degree, `-oo` for zero.
    pub(super) fn homogeneous_order_of<'py>(&self, py: Python<'py>) -> PyResult<Obj<'py>> {
        if db::dmp_zero_p(&self.rep, self.lev) {
            return py
                .import("sympy_bela.sympy")?
                .getattr("S")?
                .getattr("NegativeInfinity");
        }
        let mut d = self.total_degrees();
        let first = d.next().unwrap_or(0);
        if d.all(|x| x == first) {
            first.into_bound_py_any(py)
        } else {
            Ok(py.None().into_bound(py))
        }
    }

    /// `homogenize(s)`: raise each term to the total degree in `x_s`, or in
    /// a new last generator when `s` is the number of generators.
    pub(super) fn homogenize_of(&self, s: i64) -> PyResult<Self> {
        let n = self.lev + 1;
        let td = self.total_degrees().max().unwrap_or(0);
        let new_symbol = s == n as i64;
        let idx = if s < 0 { s + n as i64 } else { s };
        if !new_symbol && !(0..n as i64).contains(&idx) {
            return Err(pyo3::exceptions::PyIndexError::new_err(
                "list index out of range",
            ));
        }
        let mut out: Vec<(Monom, Coef)> = vec![];
        for (m, c) in db::dmp_list_terms(&self.rep, self.lev, &self.dom) {
            let i = td.saturating_sub(m.iter().sum());
            let mut m = m;
            if new_symbol {
                m.push(i);
            } else {
                m[idx as usize] += i;
            }
            match out.iter_mut().find(|(x, _)| *x == m) {
                Some(slot) => slot.1 = c,
                None => out.push((m, c)),
            }
        }
        let lev = self.lev + usize::from(new_symbol);
        Ok(PyDMP::new(
            db::dmp_from_dict(&out, lev, &self.dom),
            lev,
            self.dom.clone(),
        ))
    }

    /// `inject(front)`: the generators of a polynomial ring domain into `f`.
    pub(super) fn inject_of(&self, py: Python<'_>, front: bool) -> PyResult<Self> {
        let Dom::Poly(r) = &self.dom else {
            return Err(no_ngens(&dom_to_py(py, &self.dom)?));
        };
        let (f, lev) = db::dmp_inject(&self.rep, self.lev, &self.dom, front);
        Ok(PyDMP::new(f, lev, r.dom.clone()))
    }

    /// `eject(dom, front)`: generators of `f` into the polynomial ring `dom`.
    pub(super) fn eject_of(&self, dom: &Obj<'_>, front: bool) -> PyResult<Self> {
        let k = dom_of(dom)?;
        let n = match &k {
            Dom::Poly(r) => r.ngens(),
            _ => return Err(no_ngens(dom)),
        };
        if n > self.lev {
            return Err(pyo3::exceptions::PyValueError::new_err(
                "can't eject every generator",
            ));
        }
        let f = db::dmp_eject(&self.rep, self.lev, &k, front);
        Ok(PyDMP::new(f, self.lev - n, k))
    }

    /// `to_tuple()`: the nested coefficient lists as tuples.
    pub(super) fn tuples<'py>(&self, py: Python<'py>, f: &Dmp) -> PyResult<Obj<'py>> {
        let items = match f {
            Dmp::L(v) => v
                .iter()
                .map(|c| coef_out(py, c, &self.dom))
                .collect::<PyResult<Vec<_>>>()?,
            Dmp::N(v) => v
                .iter()
                .map(|g| self.tuples(py, g))
                .collect::<PyResult<Vec<_>>>()?,
        };
        tuple(py, items)
    }

    /// `to_sympy_list()`: the nested coefficient lists as SymPy numbers.
    pub(super) fn sympy_lists<'py>(py: Python<'py>, f: &Dmp) -> PyResult<Obj<'py>> {
        let ctx = bela_core::Context::global();
        let items = match f {
            Dmp::L(v) => v
                .iter()
                .map(|c| {
                    crate::Out(bela_polytools::bridge::to_sympy(ctx, c)).into_bound_py_any(py)
                })
                .collect::<PyResult<Vec<_>>>()?,
            Dmp::N(v) => v
                .iter()
                .map(|g| Self::sympy_lists(py, g))
                .collect::<PyResult<Vec<_>>>()?,
        };
        Ok(PyList::new(py, items)?.into_any())
    }

    /// `ground_new(c)`: the constant `c` at `f`'s level and domain.
    pub(super) fn ground_new_of(&self, c: &Obj<'_>) -> PyResult<Self> {
        let c = coef_in(c, &self.dom)?;
        Ok(self.per(db::dmp_ground(&c, self.lev)))
    }

    /// `slice(m, n, j)`: the terms of degree `m <= d < n` in `x_j`.
    pub(super) fn slice_of(&self, m: usize, n: usize, j: usize) -> Self {
        if self.lev == 0 && j == 0 {
            return self.per(Dmp::L(db::dup_slice(self.rep.leaf(), m, n, &self.dom)));
        }
        self.per(db::dmp_slice_in(&self.rep, m, n, j, self.lev, &self.dom))
    }

    /// `(J, f')` of `deflate` and `terms_gcd`.
    pub(super) fn monom_and<'py>(
        &self,
        py: Python<'py>,
        j: Vec<usize>,
        f: Dmp,
    ) -> PyResult<Obj<'py>> {
        tuple(
            py,
            vec![
                PyTuple::new(py, j)?.into_any(),
                Bound::new(py, self.per(f))?.into_any(),
            ],
        )
    }

    /// `f.convert(K)` for `K` the domain `f.dom.<method>()` names.
    pub(super) fn convert_by<'py>(&self, py: Python<'py>, method: &str) -> PyResult<Self> {
        let k0 = dom_to_py(py, &self.dom)?;
        let k1 = k0.call_method0(method)?;
        let k = dom_of(&k1)?;
        if k == self.dom {
            return Ok(self.clone());
        }
        match db::dmp_try_convert(&self.rep, self.lev, &self.dom, &k) {
            Ok(f) => Ok(PyDMP::new(f, self.lev, k)),
            Err(e) => {
                // The domain's own error for the first coefficient it refuses.
                for (_, c) in db::dmp_to_dict(&self.rep, self.lev) {
                    k1.call_method1("convert_from", (coef_out(py, &c, &self.dom)?, &k0))?;
                }
                Err(crate::polys::errors::perr(e))
            }
        }
    }
}
