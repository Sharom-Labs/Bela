//! `sympy.simplify.epathtools`: `EPath` and `epath`, selecting and
//! modifying the parts of an expression (or of nested containers) named
//! by an XPath-like path. The extension module
//! `sympy_bela._sympy_bela.simplify.epathtools`.
//!
//! Ported from SymPy 1.14, Copyright (c) SymPy Development Team,
//! BSD-3-Clause.

use crate::attr::AttrExt as _;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList, PySlice, PyTuple};

use crate::core::classes;

use bela_native::ops::r1_epath::{Selector, Span};

/// Manipulate expressions using paths.
#[pyclass(module = "sympy_bela.simplify.epathtools", name = "EPath", frozen)]
pub(crate) struct EPath {
    #[pyo3(get)]
    _path: String,
    epath: Vec<Selector>,
}

fn is_basic(x: &Bound<'_, PyAny>) -> PyResult<bool> {
    x.is_instance(&classes::basic(x.py())?)
}

/// `_get_ordered_args(expr)`: the arguments in printing order.
fn ordered_args<'py>(expr: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    if expr.getattr("is_Add")?.is_truthy()? {
        expr.call_method0("as_ordered_terms")
    } else if expr.getattr("is_Mul")?.is_truthy()? {
        expr.call_method0("as_ordered_factors")
    } else {
        expr.getattr("args")
    }
}

/// `_has(expr, attrs, types)`.
fn has(expr: &Bound<'_, PyAny>, s: &Selector) -> PyResult<bool> {
    if s.attrs.is_empty() && s.types.is_empty() {
        return Ok(true);
    }
    if !s.attrs.is_empty() {
        let mut all = true;
        for a in &s.attrs {
            all &= expr.has_attr(a.as_str())?;
        }
        if all {
            return Ok(true);
        }
    }
    if !s.types.is_empty() {
        let mro = expr.get_type().getattr("__mro__")?;
        for cls in mro.try_iter()? {
            let name: String = cls?.getattr("__name__")?.extract()?;
            if s.types.contains(&name) {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

fn slice<'py>(
    py: Python<'py>,
    a: Option<isize>,
    b: Option<isize>,
    c: Option<isize>,
) -> PyResult<Bound<'py, PyAny>> {
    let builtins = py.import("builtins")?;
    builtins.getattr("slice")?.call1((a, b, c))
}

impl EPath {
    fn select_rec<'py>(
        &self,
        k: usize,
        expr: &Bound<'py, PyAny>,
        out: &Bound<'py, PyList>,
    ) -> PyResult<()> {
        let py = expr.py();
        let Some(s) = self.epath.get(k) else {
            return out.append(expr);
        };
        let mut args = if is_basic(expr)? {
            ordered_args(expr)?
        } else if expr.has_attr("__iter__")? {
            expr.clone()
        } else {
            return Ok(());
        };
        match &s.span {
            Some(Span::Slice(a, b, c)) => {
                args = args.get_item(slice(py, *a, *b, *c)?)?;
            }
            Some(Span::Index(i)) => match args.get_item(*i) {
                Ok(v) => args = PyList::new(py, [v])?.into_any(),
                Err(e) if e.is_instance_of::<pyo3::exceptions::PyIndexError>(py) => return Ok(()),
                Err(e) => return Err(e),
            },
            None => {}
        }
        for arg in args.try_iter()? {
            let arg = arg?;
            if has(&arg, s)? {
                self.select_rec(k + 1, &arg, out)?;
            }
        }
        Ok(())
    }

    fn apply_rec<'py>(
        &self,
        k: usize,
        expr: &Bound<'py, PyAny>,
        func: &dyn Fn(&Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let py = expr.py();
        let Some(s) = self.epath.get(k) else {
            return func(expr);
        };
        let (args, basic) = if is_basic(expr)? {
            if expr.getattr("is_Atom")?.is_truthy()? {
                return Ok(expr.clone());
            }
            (ordered_args(expr)?, true)
        } else if expr.has_attr("__iter__")? {
            (expr.clone(), false)
        } else {
            return Ok(expr.clone());
        };
        let args: Vec<Bound<'py, PyAny>> = args.try_iter()?.collect::<PyResult<_>>()?;
        let mut args = args;
        let n = args.len() as isize;
        let indices: Vec<isize> = match &s.span {
            Some(Span::Slice(a, b, c)) => {
                let sl = slice(py, *a, *b, *c)?.cast_into::<PySlice>()?;
                let ind = sl.indices(n)?;
                let mut v = vec![];
                let mut i = ind.start;
                while (ind.step > 0 && i < ind.stop) || (ind.step < 0 && i > ind.stop) {
                    v.push(i);
                    i += ind.step;
                }
                v
            }
            Some(Span::Index(i)) => vec![*i],
            None => (0..n).collect(),
        };
        for i in indices {
            let idx = if i < 0 { i + n } else { i };
            if idx < 0 || idx >= n {
                continue;
            }
            let arg = args[idx as usize].clone();
            if has(&arg, s)? {
                args[idx as usize] = self.apply_rec(k + 1, &arg, func)?;
            }
        }
        if basic {
            expr.getattr("func")?.call1(PyTuple::new(py, args)?)
        } else {
            expr.get_type().call1((PyList::new(py, args)?,))
        }
    }
}

#[pymethods]
impl EPath {
    #[new]
    fn new(path: &Bound<'_, PyAny>) -> PyResult<EPath> {
        if let Ok(e) = path.cast::<EPath>() {
            let e = e.get();
            return Ok(EPath {
                _path: e._path.clone(),
                epath: e.epath.clone(),
            });
        }
        let p: String = path.extract()?;
        let epath = bela_native::ops::r1_epath::parse(&p)
            .map_err(|error| crate::native::error(path.py(), error))?;
        Ok(EPath { _path: p, epath })
    }

    fn __repr__(&self, py: Python<'_>) -> PyResult<String> {
        let r = self._path.clone().into_pyobject(py)?.repr()?.to_string();
        Ok(format!("EPath({r})"))
    }

    /// Modify parts of an expression selected by a path.
    #[pyo3(signature = (expr, func, args=None, kwargs=None))]
    fn apply<'py>(
        &self,
        expr: &Bound<'py, PyAny>,
        func: &Bound<'py, PyAny>,
        args: Option<&Bound<'py, PyAny>>,
        kwargs: Option<&Bound<'py, PyDict>>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let py = expr.py();
        let extra: Vec<Bound<'py, PyAny>> = match args {
            Some(a) if !a.is_none() => a.try_iter()?.collect::<PyResult<_>>()?,
            _ => vec![],
        };
        let call = |e: &Bound<'py, PyAny>| -> PyResult<Bound<'py, PyAny>> {
            let mut all = vec![e.clone()];
            all.extend(extra.iter().cloned());
            func.call(PyTuple::new(py, all)?, kwargs.filter(|k| !k.is_empty()))
        };
        self.apply_rec(0, expr, &call)
    }

    /// Retrieve parts of an expression selected by a path.
    fn select<'py>(&self, expr: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyList>> {
        let out = PyList::empty(expr.py());
        self.select_rec(0, expr, &out)?;
        Ok(out)
    }
}

// `epath(path, expr=None, func=None, args=None, kwargs=None)`: the
// compiled path, the selected parts, or `expr` with `func` applied to
// them.
// Python docstring: SymPy's (see crate::sympy_docs).
#[doc = bela_docs::sympy__simplify__epathtools__epath!()]
#[pyfunction]
#[pyo3(signature = (path, expr=None, func=None, args=None, kwargs=None))]
fn epath<'py>(
    py: Python<'py>,
    path: &Bound<'py, PyAny>,
    expr: Option<&Bound<'py, PyAny>>,
    func: Option<&Bound<'py, PyAny>>,
    args: Option<&Bound<'py, PyAny>>,
    kwargs: Option<&Bound<'py, PyDict>>,
) -> PyResult<Bound<'py, PyAny>> {
    let e = EPath::new(path)?;
    let Some(expr) = expr.filter(|x| !x.is_none()) else {
        return Ok(Bound::new(py, e)?.into_any());
    };
    match func.filter(|f| !f.is_none()) {
        None => e.select(expr).map(Bound::into_any),
        Some(f) => e.apply(expr, f, args, kwargs),
    }
}

pub(crate) fn register(simplify: &Bound<'_, PyModule>) -> PyResult<()> {
    crate::submodule::add(simplify, "simplify.epathtools", |m| {
        m.add_class::<EPath>()?;
        m.add_function(wrap_pyfunction!(epath, m)?)?;
        Ok(())
    })?;
    Ok(())
}
