//! `DMP`'s algebraic methods: denominators, factor lists with the content
//! included, integration, shifts and transforms, series reversion, and the
//! norms over an algebraic field.

use pyo3::IntoPyObjectExt;
use pyo3::prelude::*;
use bela_polys::densebasic::Dmp;
use bela_polys::densetools as dt;
use bela_polys::domain::Dom;
use bela_polys_factor::algfactor as af;

use super::dmp::{PyDMP, int_arg, tuple};
use crate::polys::conv::{coef_in, coef_out};
use crate::polys::errors::perr;

type Obj<'py> = Bound<'py, PyAny>;

impl PyDMP {
    /// `[(f_i, k_i), ...]` as a Python list.
    pub(super) fn factor_pairs<'py>(
        &self,
        py: Python<'py>,
        fs: Vec<(Dmp, usize)>,
    ) -> PyResult<Obj<'py>> {
        let items = fs
            .into_iter()
            .map(|(g, k)| {
                tuple(
                    py,
                    vec![
                        Bound::new(py, self.per(g))?.into_any(),
                        k.into_bound_py_any(py)?,
                    ],
                )
            })
            .collect::<PyResult<Vec<_>>>()?;
        items.into_bound_py_any(py)
    }

    /// `clear_denoms()`: `(c, c*f)` with `c*f` over the ring of the domain,
    /// kept in `f`'s domain.
    pub(super) fn clear_denoms_of<'py>(&self, py: Python<'py>) -> PyResult<Obj<'py>> {
        let ring = if self.dom.has_assoc_ring() {
            self.dom.get_ring()
        } else {
            self.dom.clone()
        };
        let (c, f) = dt::dmp_clear_denoms(&self.rep, self.lev, &self.dom, None, false);
        tuple(
            py,
            vec![
                coef_out(py, &c, &ring)?,
                Bound::new(py, self.per(f))?.into_any(),
            ],
        )
    }

    /// `gff_list()`: the greatest factorial factorization.
    pub(super) fn gff_list_of<'py>(&self, py: Python<'py>) -> PyResult<Obj<'py>> {
        let fs =
            bela_polys::sqfreetools::dup_gff_list(self.univariate()?, &self.dom).map_err(perr)?;
        self.factor_pairs(py, fs.into_iter().map(|(g, k)| (Dmp::L(g), k)).collect())
    }

    /// `integrate(m, j)`: the `m`-th integral in `x_j`.
    pub(super) fn integrate_of(&self, m: Option<&Obj<'_>>, j: Option<&Obj<'_>>) -> PyResult<Self> {
        let m = m.map(int_arg).transpose()?.unwrap_or(1);
        let j = j.map(int_arg).transpose()?.unwrap_or(0);
        if j < 0 || j as usize > self.lev {
            return Err(pyo3::exceptions::PyIndexError::new_err(format!(
                "0 <= j <= u expected, got u = {}, j = {j}",
                self.lev
            )));
        }
        let m = m.max(0) as usize;
        self.per_r(dt::dmp_integrate_in(
            &self.rep, m, j as usize, self.lev, &self.dom,
        ))
    }

    /// `lift()`: `f` times its conjugates, over the field's ground domain.
    pub(super) fn lift_of(&self) -> PyResult<Self> {
        // `dmp_lift` (an algebraic or Gaussian domain), over `K.dom`.
        let f = af::dmp_lift(&self.rep, self.lev, &self.dom).map_err(perr)?;
        let ground = if self.dom == Dom::ZZ_I {
            Dom::ZZ
        } else {
            Dom::QQ
        };
        Ok(PyDMP::new(f, self.lev, ground))
    }

    /// `norm()`: the norm of `f`, over `QQ`.
    pub(super) fn norm_of(&self) -> PyResult<Self> {
        let a = alg_of(&self.dom).map_err(perr)?;
        let f = af::dmp_norm(&self.rep, self.lev, a).map_err(perr)?;
        Ok(PyDMP::new(f, self.lev, Dom::QQ))
    }

    /// `sqf_norm()`: `(s, f(x - s*a), norm)` with a square-free norm.
    pub(super) fn sqf_norm_of<'py>(&self, py: Python<'py>) -> PyResult<Obj<'py>> {
        let a = alg_of(&self.dom).map_err(perr)?;
        let (s, g, r) = af::dmp_sqf_norm(&self.rep, self.lev, a).map_err(perr)?;
        tuple(
            py,
            vec![
                s.into_bound_py_any(py)?,
                Bound::new(py, self.per(g))?.into_any(),
                Bound::new(py, PyDMP::new(r, self.lev, Dom::QQ))?.into_any(),
            ],
        )
    }

    /// `revert(n)`: the series reversion of `f` modulo `x**n`.
    pub(super) fn revert_of(&self, n: usize) -> PyResult<Self> {
        let f = dt::dup_revert(self.univariate()?, n, &self.dom)
            .map_err(|e| crate::polys::errors::revert_err(e, &self.dom))?;
        Ok(self.per(Dmp::L(f)))
    }

    /// `shift(a)`: `f(x + a)`.
    pub(super) fn shift_of(&self, a: &Obj<'_>) -> PyResult<Self> {
        let f = self.univariate()?;
        let a = coef_in(a, &self.dom)?;
        Ok(self.per(Dmp::L(dt::dup_shift(f, &a, &self.dom))))
    }

    /// `shift_list(a)`: `f(x_0 + a_0, ..., x_n + a_n)`.
    pub(super) fn shift_list_of(&self, a: &Obj<'_>) -> PyResult<Self> {
        let a = a
            .try_iter()?
            .map(|c| coef_in(&c?, &self.dom))
            .collect::<PyResult<Vec<_>>>()?;
        if a.len() != self.lev + 1 {
            return Err(pyo3::exceptions::PyValueError::new_err(
                "expecting one shift for each generator",
            ));
        }
        Ok(self.per(dt::dmp_shift(&self.rep, &a, self.lev, &self.dom)))
    }

    /// `transform(p, q)`: `q**n * f(p/q)`.
    pub(super) fn transform_of(&self, p: &Obj<'_>, q: &Obj<'_>) -> PyResult<Self> {
        let py = p.py();
        self.univariate()?;
        let (p, q) = p.cast::<PyDMP>()?.get().unify(q)?;
        let (f, p) = self.unify(&Bound::new(py, p)?.into_any())?;
        let (f, q) = f.unify(&Bound::new(py, q)?.into_any())?;
        let p = p.convert_to(&f.dom);
        Ok(f.per(Dmp::L(dt::dup_transform(
            f.rep.leaf(),
            p.rep.leaf(),
            q.rep.leaf(),
            &f.dom,
        ))))
    }
}

/// The algebraic field `K`, else SymPy's `DomainError`.
fn alg_of(k: &Dom) -> bela_polys::domain::PResult<&std::sync::Arc<bela_polys::anp::AlgDom>> {
    match k {
        Dom::Alg(a) => Ok(a),
        _ => Err(bela_polys::domain::PolyError::Domain(
            "ground domain must be algebraic".into(),
        )),
    }
}
