//! `DMP`'s root bounds, counts and isolating intervals: the univariate
//! `rootisolation` functions on the representation.

use pyo3::prelude::*;

use super::dmp::PyDMP;
use pyo3::types::{PyDict, PyTuple};

type Obj<'py> = Bound<'py, PyAny>;
type Opt<'a, 'py> = Option<&'a Obj<'py>>;

impl PyDMP {
    /// `(f.to_list(), f.dom)` of a univariate `f`, else `PolynomialError(msg)`.
    fn dup_args<'py>(&self, py: Python<'py>, msg: &str) -> PyResult<(Obj<'py>, Obj<'py>)> {
        if self.lev != 0 {
            return Err(crate::PolynomialError::new_err(msg.to_string()));
        }
        self.list_dom(py)
    }

    /// `(f.to_list(), f.dom)` of a univariate `f`, else SymPy's `ValueError`.
    fn dup_args_value<'py>(&self, py: Python<'py>) -> PyResult<(Obj<'py>, Obj<'py>)> {
        self.univariate()?;
        self.list_dom(py)
    }

    fn list_dom<'py>(&self, py: Python<'py>) -> PyResult<(Obj<'py>, Obj<'py>)> {
        let _out = crate::polys::conv::with_out_dom(&self.dom);
        let f = crate::polys::conv::Py2::py(self.rep.clone(), py)?;
        Ok((f, crate::polys::conv::dom_to_py(py, &self.dom)?))
    }

    pub(super) fn cauchy_bound(&self, py: Python<'_>, upper: bool) -> PyResult<Py<PyAny>> {
        let (f, k) = self.dup_args_value(py)?;
        if upper {
            op(py, "dup_cauchy_upper_bound", vec![f, k], None)
        } else {
            op(py, "dup_cauchy_lower_bound", vec![f, k], None)
        }
    }

    pub(super) fn mignotte_bound(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        let (f, k) = self.dup_args_value(py)?;
        op(py, "dup_mignotte_sep_bound_squared", vec![f, k], None)
    }

    pub(super) fn count_roots(
        &self,
        py: Python<'_>,
        inf: Opt<'_, '_>,
        sup: Opt<'_, '_>,
        complex: bool,
    ) -> PyResult<Py<PyAny>> {
        let (f, k) = self.list_dom(py)?;
        if complex {
            op(
                py,
                "dup_count_complex_roots",
                vec![f, k, opt(py, inf), opt(py, sup)],
                None,
            )
        } else {
            op(
                py,
                "dup_count_real_roots",
                vec![f, k, opt(py, inf), opt(py, sup)],
                None,
            )
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn isolate(
        &self,
        py: Python<'_>,
        all: bool,
        eps: Opt<'_, '_>,
        inf: Opt<'_, '_>,
        sup: Opt<'_, '_>,
        fast: bool,
        sqf: bool,
    ) -> PyResult<Py<PyAny>> {
        let (f, k) = self.dup_args(py, "Cannot isolate roots of a multivariate polynomial")?;
        let name = match (all, sqf) {
            (true, true) => "dup_isolate_all_roots_sqf",
            (true, false) => "dup_isolate_all_roots",
            (false, true) => "dup_isolate_real_roots_sqf",
            (false, false) => "dup_isolate_real_roots",
        };
        let kw = PyDict::new(py);
        kw.set_item("fast", fast)?;
        let args = vec![f, k, opt(py, eps), opt(py, inf), opt(py, sup)];
        op(py, name, args, Some(&kw))
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn refine(
        &self,
        py: Python<'_>,
        s: &Obj<'_>,
        t: &Obj<'_>,
        eps: Opt<'_, '_>,
        steps: Opt<'_, '_>,
        fast: bool,
    ) -> PyResult<Py<PyAny>> {
        let (f, k) = self.dup_args(py, "Cannot refine a root of a multivariate polynomial")?;
        let kw = PyDict::new(py);
        kw.set_item("fast", fast)?;
        let args = vec![f, s.clone(), t.clone(), k, opt(py, eps), opt(py, steps)];
        op(py, "dup_refine_real_root", args, Some(&kw))
    }
}

/// `None` for a missing optional argument.
fn opt<'py>(py: Python<'py>, x: Opt<'_, 'py>) -> Obj<'py> {
    x.cloned().unwrap_or_else(|| py.None().into_bound(py))
}

/// The table's `rootisolation` function `name`.
fn op<'py>(
    py: Python<'py>,
    name: &str,
    args: Vec<Obj<'py>>,
    kwargs: Option<&Bound<'py, PyDict>>,
) -> PyResult<Py<PyAny>> {
    crate::native::call(py, name, &PyTuple::new(py, args)?, kwargs)
}
