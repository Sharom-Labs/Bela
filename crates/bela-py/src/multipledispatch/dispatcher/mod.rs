//! `sympy_bela._sympy_bela.multipledispatch.dispatcher`: `Dispatcher`, a callable
//! that picks an implementation by the types of its arguments, and
//! `MethodDispatcher`, its descriptor form for methods.
//!
//! A dispatcher holds `(signature, implementation)` pairs in registration
//! order, the order to try them in (most specific first, from
//! `bela-core`) and a cache from argument types to implementation.

use std::collections::HashMap;

use pyo3::exceptions::{PyDeprecationWarning, PyNotImplementedError, PyTypeError};
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList, PyTuple, PyType};

use super::conflict::{ambiguity_set, order};
use super::utils::expand_sig;
use super::{issubclass, signature, str_signature, tuple};

mod ambiguity;
mod introspect;

pub(crate) use ambiguity::MDNotImplementedError;

type Sig = Vec<Py<PyAny>>;

#[pyclass(module = "sympy_bela.multipledispatch.dispatcher", subclass)]
pub struct Dispatcher {
    name: Py<PyAny>,
    doc: Py<PyAny>,
    funcs: Vec<(Sig, Py<PyAny>)>,
    /// Indices into `funcs`, in the order to try them.
    ordering: Vec<usize>,
    /// Argument types (by address, the types kept alive alongside) to the
    /// implementation found for them.
    cache: HashMap<Vec<usize>, (Sig, Py<PyAny>)>,
    /// A `MethodDispatcher`: calls pass the bound instance first, without
    /// caching, and annotations skip `self`.
    method: bool,
}

#[pyclass(module = "sympy_bela.multipledispatch.dispatcher", extends = Dispatcher)]
pub struct MethodDispatcher {
    #[pyo3(get)]
    obj: Py<PyAny>,
    #[pyo3(get)]
    cls: Py<PyAny>,
}

fn bind<'py>(py: Python<'py>, sig: &[Py<PyAny>]) -> Vec<Bound<'py, PyAny>> {
    sig.iter().map(|t| t.bind(py).clone()).collect()
}

fn key(types: &[Bound<'_, PyAny>]) -> Vec<usize> {
    types.iter().map(|t| t.as_ptr() as usize).collect()
}

fn name_of(d: &Bound<'_, Dispatcher>) -> PyResult<String> {
    Ok(d.borrow().name.bind(d.py()).str()?.to_string())
}

fn not_found(d: &Bound<'_, Dispatcher>, types: &[Bound<'_, PyAny>]) -> PyResult<PyErr> {
    Ok(PyNotImplementedError::new_err(format!(
        "Could not find signature for {}: <{}>",
        name_of(d)?,
        str_signature(types.iter().cloned())?
    )))
}

impl MethodDispatcher {
    pub(crate) fn create(py: Python<'_>, name: Py<PyAny>) -> PyResult<PyClassInitializer<Self>> {
        Ok(Self::new(py, name, None))
    }
}

impl Dispatcher {
    pub(crate) fn create(py: Python<'_>, name: Py<PyAny>) -> Self {
        Self::fresh(py, name, None, false)
    }

    fn fresh(py: Python<'_>, name: Py<PyAny>, doc: Option<Py<PyAny>>, method: bool) -> Self {
        Dispatcher {
            name,
            doc: doc.unwrap_or_else(|| py.None()),
            funcs: Vec::new(),
            ordering: Vec::new(),
            cache: HashMap::new(),
            method,
        }
    }

    /// The signatures, in registration order.
    fn signatures<'py>(&self, py: Python<'py>) -> Vec<Vec<Bound<'py, PyAny>>> {
        self.funcs.iter().map(|(s, _)| bind(py, s)).collect()
    }

    /// The `(signature, implementation)` pairs in the order to try them.
    fn ordered<'py>(&self, py: Python<'py>) -> Vec<(Vec<Bound<'py, PyAny>>, Bound<'py, PyAny>)> {
        let f = |i: &usize| {
            (
                bind(py, &self.funcs[*i].0),
                self.funcs[*i].1.bind(py).clone(),
            )
        };
        self.ordering.iter().map(f).collect()
    }

    fn set_funcs(&mut self, py: Python<'_>, funcs: Vec<(Sig, Py<PyAny>)>) -> PyResult<()> {
        self.funcs = funcs;
        self.ordering = order(py, &self.signatures(py))?;
        self.cache.clear();
        Ok(())
    }
}

/// The implementations matching `types`, most specific first; only the
/// first when `first`.
fn matching<'py>(
    d: &Bound<'py, Dispatcher>,
    types: &[Bound<'py, PyAny>],
    first: bool,
) -> PyResult<Vec<Bound<'py, PyAny>>> {
    let ordered = d.borrow().ordered(d.py());
    bela_multipledispatch::dispatch::matching(ordered, types, first, issubclass)
}

/// The implementation for `types`: the one registered for exactly them,
/// else the most specific match.
fn resolve<'py>(
    d: &Bound<'py, Dispatcher>,
    types: &[Bound<'py, PyAny>],
) -> PyResult<Option<Bound<'py, PyAny>>> {
    let exact = {
        let this = d.borrow();
        let py = d.py();
        bela_multipledispatch::dispatch::exact(
            this.funcs.iter().map(|(signature, _)| signature.as_slice()),
            types,
            |a, b| a.is(b),
        )
        .map(|index| this.funcs[index].1.bind(py).clone())
    };
    if exact.is_some() {
        return Ok(exact);
    }
    Ok(matching(d, types, true)?.into_iter().next())
}

fn arg_types<'py>(args: &Bound<'py, PyTuple>) -> Vec<Bound<'py, PyAny>> {
    args.iter().map(|a| a.get_type().into_any()).collect()
}

fn types_of<'py>(types: &Bound<'py, PyTuple>) -> Vec<Bound<'py, PyAny>> {
    types.iter().collect()
}

/// `Dispatcher.register(*types, **kwargs)`: a decorator adding the function
/// it decorates and returning it unchanged.
#[pyclass(module = "sympy_bela.multipledispatch.dispatcher")]
pub struct Register {
    dispatcher: Py<PyAny>,
    types: Py<PyTuple>,
    kwargs: Option<Py<PyDict>>,
}

#[pymethods]
impl Register {
    fn __call__<'py>(&self, func: Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
        let py = func.py();
        let kwargs = self.kwargs.as_ref().map(|k| k.bind(py));
        self.dispatcher
            .bind(py)
            .call_method("add", (self.types.bind(py), &func), kwargs)?;
        Ok(func)
    }
}

#[pymethods]
impl Dispatcher {
    #[new]
    #[pyo3(signature = (name, doc=None))]
    fn new(py: Python<'_>, name: Py<PyAny>, doc: Option<Py<PyAny>>) -> Self {
        Dispatcher::fresh(py, name, doc, false)
    }

    #[getter]
    fn name(&self, py: Python<'_>) -> Py<PyAny> {
        self.name.clone_ref(py)
    }

    #[setter]
    fn set_name(&mut self, name: Py<PyAny>) {
        self.name = name;
    }

    #[getter(__name__)]
    fn dunder_name(&self, py: Python<'_>) -> Py<PyAny> {
        self.name.clone_ref(py)
    }

    #[setter(__name__)]
    fn set_dunder_name(&mut self, name: Py<PyAny>) {
        self.name = name;
    }

    #[getter]
    fn doc(&self, py: Python<'_>) -> Py<PyAny> {
        self.doc.clone_ref(py)
    }

    #[setter]
    fn set_doc(&mut self, doc: Py<PyAny>) {
        self.doc = doc;
    }

    /// `{signature: implementation}`, in registration order.
    #[getter]
    fn funcs<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let d = PyDict::new(py);
        for (sig, func) in &self.funcs {
            d.set_item(tuple(py, &bind(py, sig))?, func)?;
        }
        Ok(d)
    }

    /// The signatures in the order they are tried.
    #[getter]
    fn ordering<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyList>> {
        let sigs = self
            .ordering
            .iter()
            .map(|&i| tuple(py, &bind(py, &self.funcs[i].0)));
        PyList::new(py, sigs.collect::<PyResult<Vec<_>>>()?)
    }

    /// A decorator registering a new implementation for `types`.
    #[pyo3(signature = (*types, **kwargs))]
    fn register(slf: &Bound<'_, Self>, types: Py<PyTuple>, kwargs: Option<Py<PyDict>>) -> Register {
        Register {
            dispatcher: slf.clone().into_any().unbind(),
            types,
            kwargs,
        }
    }

    /// Add an implementation for `signature` (a tuple in it stands for
    /// each of its types; an empty one means the function's annotations).
    /// On ambiguity `on_ambiguity(dispatcher, pairs)` is called.
    #[pyo3(signature = (signature, func, on_ambiguity=None))]
    fn add(
        slf: &Bound<'_, Self>,
        signature: &Bound<'_, PyAny>,
        func: &Bound<'_, PyAny>,
        on_ambiguity: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<()> {
        let py = slf.py();
        let mut sig = super::signature(signature)?;
        if sig.is_empty() {
            let method = slf.borrow().method;
            if let Some(ann) = introspect::annotations(func, method)? {
                sig = ann;
            }
        }
        if sig.iter().any(|t| t.is_instance_of::<PyTuple>()) {
            for typs in expand_sig(&sig)? {
                let args = (tuple(py, &typs)?, func, on_ambiguity);
                slf.call_method1("add", args)?;
            }
            return Ok(());
        }
        if let Some(bad) = sig.iter().find(|t| !t.is_instance_of::<PyType>()) {
            return Err(non_type(slf, bad, &sig)?);
        }
        {
            let mut this = slf.borrow_mut();
            let func = func.clone().unbind();
            match bela_multipledispatch::dispatch::exact(
                this.funcs.iter().map(|(signature, _)| signature.as_slice()),
                &sig,
                |a, b| a.is(b),
            ) {
                Some(i) => this.funcs[i].1 = func,
                None => this
                    .funcs
                    .push((sig.iter().map(|t| t.clone().unbind()).collect(), func)),
            }
        }
        Self::reorder(slf, on_ambiguity)?;
        slf.borrow_mut().cache.clear();
        Ok(())
    }

    /// Recompute the order of the signatures and report ambiguities, or,
    /// while ordering is halted, queue this dispatcher until it restarts.
    #[pyo3(signature = (on_ambiguity=None))]
    fn reorder(slf: &Bound<'_, Self>, on_ambiguity: Option<&Bound<'_, PyAny>>) -> PyResult<()> {
        if !ambiguity::resolving() {
            ambiguity::defer(slf.as_any());
            return Ok(());
        }
        let py = slf.py();
        let sigs = slf.borrow().signatures(py);
        let ord = order(py, &sigs)?;
        slf.borrow_mut().ordering = ord;
        let amb = ambiguity_set(py, &sigs)?;
        if !amb.is_empty() {
            match on_ambiguity {
                Some(f) => {
                    f.call1((slf, amb))?;
                }
                None => ambiguity::ambiguity_warn(slf.as_any(), amb.as_any())?,
            }
        }
        Ok(())
    }

    #[pyo3(signature = (*args, **kwargs))]
    fn __call__<'py>(
        slf: &Bound<'py, Self>,
        args: &Bound<'py, PyTuple>,
        kwargs: Option<&Bound<'py, PyDict>>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let py = slf.py();
        let types = arg_types(args);
        if slf.borrow().method {
            let Some(func) = resolve(slf, &types)? else {
                return Err(not_found(slf, &types)?);
            };
            let obj = slf.cast::<MethodDispatcher>()?.borrow().obj.clone_ref(py);
            let mut full = vec![obj.into_bound(py)];
            full.extend(args.iter());
            return func.call(PyTuple::new(py, full)?, kwargs);
        }
        let k = key(&types);
        let cached = slf.borrow().cache.get(&k).map(|(_, f)| f.bind(py).clone());
        let func = match cached {
            Some(f) => f,
            None => {
                let Some(f) = resolve(slf, &types)? else {
                    return Err(not_found(slf, &types)?);
                };
                let held = types.iter().map(|t| t.clone().unbind()).collect();
                slf.borrow_mut().cache.insert(k, (held, f.clone().unbind()));
                f
            }
        };
        match func.call(args, kwargs) {
            Err(e) if e.is_instance_of::<MDNotImplementedError>(py) => {
                for f in matching(slf, &types, false)?.into_iter().skip(1) {
                    match f.call(args, kwargs) {
                        Err(e) if e.is_instance_of::<MDNotImplementedError>(py) => {}
                        r => return r,
                    }
                }
                Err(PyNotImplementedError::new_err(format!(
                    "Matching functions for {}: <{}> found, but none completed successfully",
                    name_of(slf)?,
                    str_signature(types)?
                )))
            }
            r => r,
        }
    }

    fn __str__(slf: &Bound<'_, Self>) -> PyResult<String> {
        Ok(format!("<dispatched {}>", name_of(slf)?))
    }

    fn __repr__(slf: &Bound<'_, Self>) -> PyResult<String> {
        Self::__str__(slf)
    }

    /// The implementation for these types, or `None`.
    #[pyo3(signature = (*types))]
    fn dispatch<'py>(
        slf: &Bound<'py, Self>,
        types: &Bound<'py, PyTuple>,
    ) -> PyResult<Option<Bound<'py, PyAny>>> {
        resolve(slf, &types_of(types))
    }

    /// Every implementation matching these types, most specific first.
    #[pyo3(signature = (*types))]
    fn dispatch_iter<'py>(
        slf: &Bound<'py, Self>,
        types: &Bound<'py, PyTuple>,
    ) -> PyResult<Bound<'py, PyAny>> {
        PyList::new(slf.py(), matching(slf, &types_of(types), false)?)?
            .try_iter()
            .map(Bound::into_any)
    }

    /// Deprecated: `dispatch(*types)`.
    fn resolve<'py>(
        slf: &Bound<'py, Self>,
        types: &Bound<'py, PyAny>,
    ) -> PyResult<Option<Bound<'py, PyAny>>> {
        let py = slf.py();
        let category = py.get_type::<PyDeprecationWarning>();
        PyErr::warn(
            py,
            &category,
            c"resolve() is deprecated, use dispatch(*types)",
            1,
        )?;
        resolve(slf, &signature(types)?)
    }

    fn __getstate__<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let d = PyDict::new(py);
        d.set_item("name", &self.name)?;
        d.set_item("funcs", self.funcs(py)?)?;
        Ok(d)
    }

    fn __setstate__(&mut self, d: &Bound<'_, PyAny>) -> PyResult<()> {
        let py = d.py();
        self.name = d.get_item("name")?.unbind();
        let mut funcs = Vec::new();
        for item in d.get_item("funcs")?.call_method0("items")?.try_iter()? {
            let (sig, func): (Bound<'_, PyAny>, Py<PyAny>) = item?.extract()?;
            funcs.push((
                signature(&sig)?.into_iter().map(Bound::unbind).collect(),
                func,
            ));
        }
        self.set_funcs(py, funcs)
    }

    fn __reduce__<'py>(slf: &Bound<'py, Self>) -> PyResult<Bound<'py, PyTuple>> {
        let py = slf.py();
        let state = slf.borrow().__getstate__(py)?;
        let name = slf.borrow().name.clone_ref(py);
        PyTuple::new(
            py,
            [
                slf.get_type().into_any(),
                PyTuple::new(py, [name])?.into_any(),
                state.into_any(),
            ],
        )
    }

    #[pyo3(signature = (*args))]
    fn _help<'py>(
        slf: &Bound<'py, Self>,
        args: &Bound<'py, PyTuple>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let func = resolve(slf, &arg_types(args))?;
        func.unwrap_or_else(|| slf.py().None().into_bound(slf.py()))
            .getattr("__doc__")
    }

    /// Print the docstring of the implementation for these arguments.
    #[pyo3(signature = (*args, **_kwargs))]
    fn help(
        slf: &Bound<'_, Self>,
        args: &Bound<'_, PyTuple>,
        _kwargs: Option<&Bound<'_, PyDict>>,
    ) -> PyResult<()> {
        introspect::print(&Self::_help(slf, args)?)
    }

    #[pyo3(signature = (*args))]
    fn _source<'py>(slf: &Bound<'py, Self>, args: &Bound<'py, PyTuple>) -> PyResult<String> {
        match resolve(slf, &arg_types(args))? {
            Some(f) if f.is_truthy()? => introspect::source(&f),
            _ => Err(PyTypeError::new_err("No function found")),
        }
    }

    /// Print the source of the implementation for these arguments.
    #[pyo3(signature = (*args, **_kwargs))]
    fn source(
        slf: &Bound<'_, Self>,
        args: &Bound<'_, PyTuple>,
        _kwargs: Option<&Bound<'_, PyDict>>,
    ) -> PyResult<()> {
        let s = Self::_source(slf, args)?;
        introspect::print(&s.into_pyobject(slf.py())?.into_any())
    }

    #[classmethod]
    fn get_func_params<'py>(
        cls: &Bound<'py, PyType>,
        func: &Bound<'py, PyAny>,
    ) -> PyResult<Bound<'py, PyList>> {
        introspect::params(func, cls.is_subclass_of::<MethodDispatcher>()?)
    }

    /// The annotations of the function's positional parameters, if all
    /// have one.
    #[classmethod]
    fn get_func_annotations<'py>(
        cls: &Bound<'py, PyType>,
        func: &Bound<'py, PyAny>,
    ) -> PyResult<Option<Bound<'py, PyTuple>>> {
        let ann = introspect::annotations(func, cls.is_subclass_of::<MethodDispatcher>()?)?;
        ann.map(|a| PyTuple::new(func.py(), a)).transpose()
    }
}

fn non_type(
    d: &Bound<'_, Dispatcher>,
    typ: &Bound<'_, PyAny>,
    sig: &[Bound<'_, PyAny>],
) -> PyResult<PyErr> {
    let mut names = Vec::new();
    for c in sig {
        let s = if c.is_instance_of::<PyType>() {
            c.getattr("__name__")?.str()?
        } else {
            c.str()?
        };
        names.push(s.to_string());
    }
    Ok(PyTypeError::new_err(format!(
        "Tried to dispatch on non-type: {}\nIn signature: <{}>\nIn function: {}",
        typ.str()?,
        names.join(", "),
        name_of(d)?
    )))
}

#[pymethods]
impl MethodDispatcher {
    #[new]
    #[pyo3(signature = (name, doc=None))]
    fn new(py: Python<'_>, name: Py<PyAny>, doc: Option<Py<PyAny>>) -> PyClassInitializer<Self> {
        PyClassInitializer::from(Dispatcher::fresh(py, name, doc, true)).add_subclass(
            MethodDispatcher {
                obj: py.None(),
                cls: py.None(),
            },
        )
    }

    fn __get__<'py>(
        slf: Bound<'py, Self>,
        instance: Option<Bound<'py, PyAny>>,
        owner: Option<Bound<'py, PyAny>>,
    ) -> Bound<'py, Self> {
        let py = slf.py();
        {
            let mut this = slf.borrow_mut();
            this.obj = instance.map_or_else(|| py.None(), Bound::unbind);
            this.cls = owner.map_or_else(|| py.None(), Bound::unbind);
        }
        slf
    }
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<Dispatcher>()?;
    m.add_class::<MethodDispatcher>()?;
    ambiguity::register(m)?;
    introspect::register(m)?;
    let py = m.py();
    introspect::install_doc(&[
        py.get_type::<Dispatcher>(),
        py.get_type::<MethodDispatcher>(),
    ])?;
    Ok(())
}
