//! function adapter support.

use crate::*;

/// Raise the exception stashed by a user function's callback, if any.
pub(crate) fn take_callback_error() -> PyResult<()> {
    let deferred = bela_core::take_pending_error();
    match deferred {
        Some(error) => Err(err(error)),
        None => Ok(()),
    }
}

/// Drop the stashed callback exception (after a panic); never panics.
pub(crate) fn clear_callback_error() {
    let _ = PENDING.try_with(|p| p.try_borrow_mut().map(|mut p| p.take()));
}

pub(crate) fn stash(e: PyErr) {
    bela_core::defer_error(Error::Foreign(bela_core::foreign::ForeignError::new(
        foreign_errors::PythonException::new(e),
    )));
}

/// A user-defined function head, as held by its Python class.
#[pyclass(frozen, name = "Head", module = "sympy_bela._sympy_bela")]
pub(crate) struct PyHead {
    pub(crate) inner: FunctionHead,
}

#[pymethods]
impl PyHead {
    #[getter]
    fn name(&self) -> &str {
        self.inner.name()
    }

    #[getter]
    fn id(&self) -> u64 {
        self.inner.id()
    }

    #[getter]
    fn is_undefined(&self) -> bool {
        self.inner.is_undefined()
    }

    #[getter]
    fn nargs(&self) -> Option<Vec<usize>> {
        self.inner.nargs().map(<[usize]>::to_vec)
    }

    /// The assumptions as given, as a dict.
    #[getter]
    fn given<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let d = PyDict::new(py);
        for (f, v) in self.inner.given() {
            d.set_item(f.name(), *v)?;
        }
        Ok(d)
    }

    fn __eq__(&self, o: &Bound<'_, PyAny>) -> bool {
        o.cast::<PyHead>()
            .is_ok_and(|h| h.get().inner == self.inner)
    }

    fn __hash__(&self) -> u64 {
        self.inner.id()
    }
}

/// A `FunctionDef` implemented by a Python `Function` subclass: its
/// `eval`, `_eval_is_<fact>` and `fdiff` methods.
pub(crate) struct PyFunctionDef {
    cls: Py<PyAny>,
    /// The class's `precedence` attribute.
    precedence: Option<u32>,
    /// Whether the class defines `_sympystr`.
    sympystr: bool,
    /// Whether `free_symbols` differs from Basic's generic property.
    free_symbols: bool,
}

impl PyFunctionDef {
    fn call<T>(
        &self,
        f: impl FnOnce(Python<'_>, &Bound<'_, PyAny>) -> PyResult<Option<T>>,
    ) -> Option<T> {
        crate::host_attach(|py| match f(py, self.cls.bind(py)) {
            Ok(v) => v,
            Err(e) => {
                stash(e);
                None
            }
        })
    }
}

impl FunctionDef for PyFunctionDef {
    fn is_pure(&self) -> bool {
        crate::host_attach(|py| crate::attr::pure_marked(self.cls.bind(py)))
    }

    fn eval_is_pure(&self) -> bool {
        self.is_pure()
            || crate::host_attach(|py| {
                self.cls
                    .bind(py)
                    .getattr("eval")
                    .is_ok_and(|v| crate::attr::pure_marked(&v))
            })
    }

    fn eval(&self, _ctx: &Context, args: &[Expr]) -> Option<Expr> {
        self.call(|_, cls| core::function::hook_eval(cls, args))
    }

    fn fact(&self, args: &[Expr], fact: Fact) -> Option<bool> {
        self.call(|_, cls| core::function::hook_fact(cls, args, fact.name()))
    }

    fn fdiff(&self, _ctx: &Context, args: &[Expr], i: usize) -> Option<Expr> {
        self.call(|_, cls| core::function::hook_fdiff(cls, args, i))
    }

    fn eval_derivative(&self, e: &Expr, s: &Expr) -> Option<Expr> {
        self.call(|_, cls| core::function::hook_eval_derivative(cls, e, s))
    }

    fn evalf(&self, e: &Expr, prec: u32) -> Option<Expr> {
        self.call(|_, cls| core::function::hook_evalf(cls, e, prec))
    }

    fn free_symbols(&self, e: &Expr) -> Option<Vec<Expr>> {
        if !self.free_symbols {
            return None;
        }
        self.call(|py, _| {
            let value = Out(e.clone()).into_pyobject(py)?.getattr("free_symbols")?;
            let symbols = value
                .try_iter()?
                .map(|item| require(&item?))
                .collect::<PyResult<Vec<_>>>()?;
            Ok(Some(symbols))
        })
    }

    fn precedence(&self) -> Option<u32> {
        self.precedence
    }

    fn inverse_class(&self, e: &Expr) -> Option<bela_core::function::Inverse> {
        self.call(|py, cls| {
            if !cls.has_attr("inverse")? {
                return Ok(None);
            }
            let obj = Out(e.clone()).into_pyobject(py)?;
            let kw = PyDict::new(py);
            kw.set_item("argindex", 1)?;
            let inv = obj.getattr("inverse")?.call((), Some(&kw))?;
            if let Ok(h) = inv.getattr("_head")
                && let Ok(h) = h.cast::<PyHead>()
            {
                return Ok(Some(bela_core::function::Inverse::Head(
                    h.get().inner.clone(),
                )));
            }
            let name: String = inv.getattr("__name__")?.extract()?;
            Ok(Func::from_name(&name).map(bela_core::function::Inverse::Func))
        })
    }

    fn str(&self, e: &Expr) -> Option<String> {
        if !self.sympystr {
            return None;
        }
        self.call(|py, _| {
            // The node is being printed, so its arguments print nested (as
            // StrPrinter._print has entered it).
            let printer = core::classes::str_printer(py)?.call0()?;
            printer.setattr("_print_level", 1)?;
            let s = Out(e.clone())
                .into_pyobject(py)?
                .call_method1(pyo3::intern!(py, "_sympystr"), (printer,))?;
            Ok(Some(s.str()?.to_string()))
        })
    }
}

/// The head of a `Function` subclass `cls`, whose hooks define it.
#[pyfunction]
#[pyo3(signature = (name, nargs, assumptions, cls))]
pub(crate) fn defined_function(
    name: &str,
    nargs: Option<Vec<usize>>,
    assumptions: Option<&Bound<'_, PyDict>>,
    cls: Py<PyAny>,
) -> PyResult<PyHead> {
    defined_head(name, nargs, assumptions, cls, None)
}

/// The head of an undefined function class with methods of its own
/// (`Function("f", fdiff=...)`), which its hooks define.
pub(crate) fn undefined_head_with_hooks(
    name: &str,
    nargs: Option<Vec<usize>>,
    assumptions: Option<&Bound<'_, PyDict>>,
    cls: Py<PyAny>,
) -> PyResult<PyHead> {
    let given = given_assumptions(assumptions)?;
    let def = Box::new(PyFunctionDef {
        cls,
        precedence: None,
        sympystr: false,
        free_symbols: false,
    });
    Ok(PyHead {
        inner: FunctionHead::undefined_with_def(name, nargs.as_deref(), &given, def)
            .map_err(err)?,
    })
}

/// [`defined_function`] of a subclass of the built-in function `base`.
pub(crate) fn defined_head(
    name: &str,
    nargs: Option<Vec<usize>>,
    assumptions: Option<&Bound<'_, PyDict>>,
    cls: Py<PyAny>,
    base: Option<Func>,
) -> PyResult<PyHead> {
    let given = given_assumptions(assumptions)?;
    let precedence = crate::host_attach(|py| {
        cls.bind(py)
            .getattr("precedence")
            .ok()
            .and_then(|p| p.extract::<u32>().ok())
    });
    let sympystr = crate::host_attach(|py| cls.bind(py).has_attr("_sympystr").unwrap_or(false));
    let free_symbols = crate::host_attach(|py| -> PyResult<bool> {
        // FunctionClass.free_symbols describes the class itself (an empty
        // set), not the instance property. Resolve the latter statically
        // through the instance MRO, without invoking metaclass descriptors.
        let default = core::classes::basic(py)?.getattr("free_symbols")?;
        for owner in cls.bind(py).cast::<PyType>()?.mro().iter() {
            let own = owner
                .getattr("__dict__")?
                .call_method1("get", ("free_symbols",))?;
            if !own.is_none() {
                return Ok(!own.is(&default));
            }
        }
        Ok(false)
    })?;
    let def = Box::new(PyFunctionDef {
        cls,
        precedence,
        sympystr,
        free_symbols,
    });
    Ok(PyHead {
        inner: FunctionHead::subclassing(name, nargs.as_deref(), &given, def, base).map_err(err)?,
    })
}

/// The head of `HyperRep_<name>` (defined in Rust, with `HyperRep.eval`),
/// for its class to register.
#[pyfunction]
pub(crate) fn _hyperrep_head(name: &str) -> PyResult<PyHead> {
    Ok(PyHead {
        inner: bela_simplify::hyperexpand::hyperrep_head(name).map_err(err)?,
    })
}
