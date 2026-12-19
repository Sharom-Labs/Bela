//! The native side of `DifferentialExtension` (`DiffExtRep`).

use std::sync::{Arc, Mutex};

use pyo3::prelude::*;
use bela_core::Expr;
use bela_integrals::risch::extension::Case;
use bela_integrals::risch::extension::DiffExt;
use bela_integrals::risch::extension::Given;
use bela_integrals::risch::extension::TFunc;

use super::val::poly;
use crate::{ctx, err, require};

/// A `DifferentialExtension`: the tower and its working level.
#[pyclass(frozen, name = "DiffExtRep", module = "sympy_bela._sympy_bela")]
pub(crate) struct PyDE {
    pub(crate) inner: Arc<Mutex<DiffExt>>,
}

impl PyDE {
    pub(crate) fn lock(&self) -> std::sync::MutexGuard<'_, DiffExt> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }
}

fn opt_expr(o: Option<Bound<'_, PyAny>>) -> PyResult<Option<Expr>> {
    match o {
        Some(o) if !o.is_none() => Ok(Some(require(&o)?)),
        _ => Ok(None),
    }
}

fn opt_list<T>(
    o: Option<Bound<'_, PyAny>>,
    f: impl Fn(&Bound<'_, PyAny>) -> PyResult<T>,
) -> PyResult<Option<Vec<T>>> {
    match o {
        Some(o) if !o.is_none() => {
            let v = o
                .try_iter()?
                .map(|x| f(&x?))
                .collect::<PyResult<Vec<_>>>()?;
            Ok(Some(v))
        }
        _ => Ok(None),
    }
}

#[pymethods]
impl PyDE {
    /// `DifferentialExtension(extension={...})`, the attributes converted
    /// (`Tfuncs` as `(var, body, shown)` triples).
    #[staticmethod]
    #[pyo3(signature = (d, t=None, x=None, f=None, fa=None, fd=None, tfuncs=None, backsubs=None, exts=None, extargs=None, newf=None, dummy=None))]
    #[allow(clippy::too_many_arguments)]
    fn from_extension(
        d: Option<Bound<'_, PyAny>>,
        t: Option<Bound<'_, PyAny>>,
        x: Option<Bound<'_, PyAny>>,
        f: Option<Bound<'_, PyAny>>,
        fa: Option<Bound<'_, PyAny>>,
        fd: Option<Bound<'_, PyAny>>,
        tfuncs: Option<Bound<'_, PyAny>>,
        backsubs: Option<Bound<'_, PyAny>>,
        exts: Option<Bound<'_, PyAny>>,
        extargs: Option<Bound<'_, PyAny>>,
        newf: Option<Bound<'_, PyAny>>,
        dummy: Option<bool>,
    ) -> PyResult<PyDE> {
        let given = Given {
            d_list: opt_list(d, poly)?.unwrap_or_default(),
            t_list: opt_list(t, require)?,
            x: opt_expr(x)?,
            f: opt_expr(f)?,
            fa: fa.filter(|o| !o.is_none()).map(|o| poly(&o)).transpose()?,
            fd: fd.filter(|o| !o.is_none()).map(|o| poly(&o)).transpose()?,
            tfuncs: opt_list(tfuncs, |o| {
                let (var, body, shown): (Bound<'_, PyAny>, Bound<'_, PyAny>, String) =
                    o.extract()?;
                Ok(TFunc {
                    var: require(&var)?,
                    body: require(&body)?,
                    shown: Some(shown),
                })
            })?,
            backsubs: opt_list(backsubs, |o| {
                let (a, b): (Bound<'_, PyAny>, Bound<'_, PyAny>) = o.extract()?;
                Ok((require(&a)?, require(&b)?))
            })?,
            exts: opt_list(exts, |o| {
                if o.is_none() {
                    Ok(None)
                } else {
                    Ok(Some(o.extract::<String>()?))
                }
            })?,
            extargs: opt_list(extargs, |o| {
                if o.is_none() {
                    Ok(None)
                } else {
                    Ok(Some(require(o)?))
                }
            })?,
            newf: opt_expr(newf)?,
            dummy,
        };
        let de = DiffExt::from_given(ctx(), given).map_err(err)?;
        Ok(PyDE {
            inner: Arc::new(Mutex::new(de)),
        })
    }

    /// The attribute `name` (`None` where it isn't set).
    fn get(&self, py: Python<'_>, name: &str) -> PyResult<Py<PyAny>> {
        let value = bela_native::ops::slim_ca1_integrals::de_get(&self.lock(), name)
            .map_err(|e| crate::native::error(py, e))?;
        crate::native::value_to_py(py, value, None).map(Bound::unbind)
    }

    fn increment_level(&self) -> PyResult<()> {
        self.lock().increment_level().map_err(err)
    }

    fn decrement_level(&self) -> PyResult<()> {
        self.lock().decrement_level().map_err(err)
    }

    fn indices(&self, ext: &str) -> Vec<usize> {
        self.lock().indices(ext)
    }

    fn repr(&self) -> String {
        self.lock().repr(ctx())
    }

    fn str(&self) -> String {
        self.lock().str(ctx())
    }

    fn same(&self, other: &PyDE) -> bool {
        if Arc::ptr_eq(&self.inner, &other.inner) {
            return true;
        }
        let state = self.lock().clone();
        state == *other.lock()
    }

    /// The case of the current level, checked by name.
    fn case_is(&self, name: &str) -> bool {
        Case::from_name(name) == Some(self.lock().case)
    }
}
