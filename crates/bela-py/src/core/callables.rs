//! The helpers of `sympy.core` over plain Python callables:
//! `rules.Transform` (a mapping computed by a function),
//! `multidimensional.vectorize` (a scalar function applied elementwise to
//! nested structures) and `function.arity`.

use crate::attr::AttrExt as _;
use pyo3::exceptions::{PyKeyError, PyTypeError};
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyInt, PyList, PyString, PyTuple};

/// SymPy's `Transform(transform, filter=lambda x: True)`: an immutable
/// mapping of the keys `filter` accepts to `transform(key)`.
#[pyclass(frozen, module = "sympy_bela.core.rules", name = "Transform")]
struct Transform {
    transform: Py<PyAny>,
    filter: Option<Py<PyAny>>,
}

impl Transform {
    fn accepts(&self, item: &Bound<'_, PyAny>) -> PyResult<bool> {
        match &self.filter {
            Some(f) => f.bind(item.py()).call1((item,))?.is_truthy(),
            None => Ok(true),
        }
    }
}

#[pymethods]
impl Transform {
    #[new]
    #[pyo3(signature = (transform, filter=None))]
    fn new(transform: Py<PyAny>, filter: Option<Py<PyAny>>) -> Self {
        Transform { transform, filter }
    }

    fn __contains__(&self, item: &Bound<'_, PyAny>) -> PyResult<bool> {
        self.accepts(item)
    }

    fn __getitem__<'py>(&self, key: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
        if self.accepts(key)? {
            self.transform.bind(key.py()).call1((key,))
        } else {
            Err(PyKeyError::new_err(key.clone().unbind()))
        }
    }

    #[pyo3(signature = (item, default=None))]
    fn get<'py>(
        &self,
        item: &Bound<'py, PyAny>,
        default: Option<Bound<'py, PyAny>>,
    ) -> PyResult<Bound<'py, PyAny>> {
        if self.accepts(item)? {
            self.__getitem__(item)
        } else {
            Ok(default.unwrap_or_else(|| item.py().None().into_bound(item.py())))
        }
    }
}

/// The arguments `vectorize` treats as data structures: positions and
/// keyword names.
#[derive(Clone)]
enum MdArg {
    Pos(isize),
    Key(String),
}

fn mdargs_of(mdargs: &Bound<'_, PyTuple>) -> PyResult<Vec<MdArg>> {
    mdargs
        .iter()
        .map(|a| {
            if a.is_instance_of::<PyInt>() {
                Ok(MdArg::Pos(a.extract()?))
            } else if let Ok(s) = a.cast::<PyString>() {
                Ok(MdArg::Key(s.to_str()?.to_string()))
            } else {
                Err(PyTypeError::new_err("a is of invalid type"))
            }
        })
        .collect()
}

/// SymPy's `vectorize(*mdargs)`: a decorator applying a scalar function to
/// every element of the (nested) structures passed at the given positions
/// or keywords.
#[pyclass(
    frozen,
    module = "sympy_bela.core.multidimensional",
    name = "vectorize"
)]
struct Vectorize {
    mdargs: Vec<MdArg>,
}

#[pymethods]
impl Vectorize {
    #[new]
    #[pyo3(signature = (*mdargs))]
    fn new(mdargs: &Bound<'_, PyTuple>) -> PyResult<Self> {
        Ok(Vectorize {
            mdargs: mdargs_of(mdargs)?,
        })
    }

    /// The positions and keyword names given.
    #[getter]
    fn mdargs<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyTuple>> {
        let items = self
            .mdargs
            .iter()
            .map(|a| match a {
                MdArg::Pos(i) => Ok(i.into_pyobject(py)?.into_any()),
                MdArg::Key(k) => Ok(k.into_pyobject(py)?.into_any()),
            })
            .collect::<PyResult<Vec<_>>>()?;
        PyTuple::new(py, items)
    }

    /// Pickles as `vectorize(*mdargs)`.
    fn __reduce__<'py>(slf: &Bound<'py, Self>) -> PyResult<Bound<'py, PyTuple>> {
        let py = slf.py();
        let args = slf.get().mdargs(py)?;
        PyTuple::new(py, [slf.get_type().into_any(), args.into_any()])
    }

    fn __call__<'py>(&self, f: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
        let py = f.py();
        let w = Bound::new(
            py,
            Vectorized {
                f: f.clone().unbind(),
                mdargs: self.mdargs.clone(),
            },
        )?;
        // `functools.wraps(f)`
        py.import("functools")?
            .getattr("update_wrapper")?
            .call1((&w, f))
    }
}

/// A function decorated with `vectorize`.
#[pyclass(
    dict,
    frozen,
    module = "sympy_bela.core.multidimensional",
    name = "_vectorized"
)]
struct Vectorized {
    f: Py<PyAny>,
    mdargs: Vec<MdArg>,
}

/// `structure_copy(structure)`: its `copy()`, else nested lists of its
/// items.
fn structure_copy<'py>(s: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    if s.has_attr("copy")? {
        return s.call_method0("copy");
    }
    iter_copy(s)
}

fn iter_copy<'py>(s: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    let items = s
        .try_iter()?
        .map(|i| {
            let i = i?;
            if i.has_attr("__iter__")? {
                iter_copy(&i)
            } else {
                Ok(i)
            }
        })
        .collect::<PyResult<Vec<_>>>()?;
    Ok(PyList::new(s.py(), items)?.into_any())
}

/// `apply_on_element(wrapper, args, kwargs, n)`: the structure at `n`
/// with each innermost element `x` replaced by `wrapper` called with `x`
/// in place of the structure.
fn apply_on_element<'py>(
    wrapper: &Bound<'py, PyAny>,
    args: &Bound<'py, PyList>,
    kwargs: &Bound<'py, PyDict>,
    n: &MdArg,
) -> PyResult<Bound<'py, PyAny>> {
    let structure = match n {
        MdArg::Pos(i) => args.as_any().get_item(*i)?,
        MdArg::Key(k) => kwargs.as_any().get_item(k)?,
    };
    fn reduced<'py>(
        x: &Bound<'py, PyAny>,
        wrapper: &Bound<'py, PyAny>,
        args: &Bound<'py, PyList>,
        kwargs: &Bound<'py, PyDict>,
        n: &MdArg,
    ) -> PyResult<Bound<'py, PyAny>> {
        if x.has_attr("__iter__")? {
            let items = x
                .try_iter()?
                .map(|i| reduced(&i?, wrapper, args, kwargs, n))
                .collect::<PyResult<Vec<_>>>()?;
            return Ok(PyList::new(x.py(), items)?.into_any());
        }
        match n {
            MdArg::Pos(i) => args.as_any().set_item(*i, x)?,
            MdArg::Key(k) => kwargs.set_item(k, x)?,
        }
        wrapper.call(args.to_tuple(), Some(kwargs))
    }
    let items = structure
        .try_iter()?
        .map(|i| reduced(&i?, wrapper, args, kwargs, n))
        .collect::<PyResult<Vec<_>>>()?;
    Ok(PyList::new(wrapper.py(), items)?.into_any())
}

#[pymethods]
impl Vectorized {
    #[pyo3(signature = (*args, **kwargs))]
    fn __call__<'py>(
        slf: &Bound<'py, Self>,
        args: &Bound<'py, PyTuple>,
        kwargs: Option<&Bound<'py, PyDict>>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let py = slf.py();
        let this = slf.get();
        if this.mdargs.is_empty() {
            // SymPy's `range(len(args)) + kwargs.keys()`
            return Err(PyTypeError::new_err(
                "unsupported operand type(s) for +: 'range' and 'dict_keys'",
            ));
        }
        let kwargs = match kwargs {
            Some(k) => k.copy()?,
            None => PyDict::new(py),
        };
        let arglength = args.len() as isize;
        for n in &this.mdargs {
            let entry = match n {
                MdArg::Pos(i) if *i >= arglength => continue,
                MdArg::Pos(i) => args.as_any().get_item(*i)?,
                MdArg::Key(k) => match kwargs.get_item(k)? {
                    Some(v) => v,
                    None => continue,
                },
            };
            if entry.has_attr("__iter__")? {
                let args = PyList::new(py, args.iter())?;
                let copy = structure_copy(&entry)?;
                match n {
                    MdArg::Pos(i) => args.as_any().set_item(*i, copy)?,
                    MdArg::Key(k) => kwargs.set_item(k, copy)?,
                }
                return apply_on_element(slf.as_any(), &args, &kwargs, n);
            }
        }
        this.f.bind(py).call(args, Some(&kwargs))
    }

    /// Bound as a method when looked up on an instance.
    fn __get__<'py>(
        slf: &Bound<'py, Self>,
        obj: Option<&Bound<'py, PyAny>>,
        _owner: Option<&Bound<'py, PyAny>>,
    ) -> PyResult<Bound<'py, PyAny>> {
        match obj.filter(|o| !o.is_none()) {
            None => Ok(slf.clone().into_any()),
            Some(o) => slf
                .py()
                .import("types")?
                .getattr("MethodType")?
                .call1((slf, o)),
        }
    }
}

// SymPy's `arity(cls)`: the number of positional arguments of `cls.eval`
// (or of the callable itself), a tuple of the possible numbers when some
// have defaults, None when it takes `*args`.
// Python docstring: SymPy's (see crate::sympy_docs).
#[doc = bela_docs::sympy__core__function__arity!()]
#[pyfunction]
pub(crate) fn arity<'py>(cls: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    let py = cls.py();
    let eval = cls.getattr("eval").unwrap_or_else(|_| cls.clone());
    let inspect = py.import("inspect")?;
    let param = inspect.getattr("Parameter")?;
    let var_positional = param.getattr("VAR_POSITIONAL")?;
    let pos_or_kw = param.getattr("POSITIONAL_OR_KEYWORD")?;
    let empty = param.getattr("empty")?;
    let params = inspect
        .getattr("signature")?
        .call1((eval,))?
        .getattr("parameters")?
        .call_method0("values")?;
    let (mut no, mut yes) = (0usize, 0usize);
    for p in params.try_iter()? {
        let p = p?;
        let kind = p.getattr("kind")?;
        if kind.eq(&var_positional)? {
            return nargs_arity(cls);
        }
        if kind.eq(&pos_or_kw)? {
            if p.getattr("default")?.eq(&empty)? {
                no += 1;
            } else {
                yes += 1;
            }
        }
    }
    if yes == 0 {
        return Ok(no.into_pyobject(py)?.into_any());
    }
    Ok(PyTuple::new(py, no..no + yes + 1)?.into_any())
}

/// The arity of a function class whose `eval` takes `*args` (as the
/// engine's built-in functions' does): from its `nargs`, None unless finite.
fn nargs_arity<'py>(cls: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    let py = cls.py();
    let none = || Ok(py.None().into_bound(py));
    let Ok(nargs) = cls.getattr("nargs") else {
        return none();
    };
    if !nargs
        .getattr("is_FiniteSet")
        .is_ok_and(|v| v.is_truthy().unwrap_or(false))
    {
        return none();
    }
    let mut ns: Vec<usize> = nargs
        .try_iter()?
        .map(|n| n?.extract())
        .collect::<PyResult<_>>()?;
    ns.sort_unstable();
    match ns.as_slice() {
        [] => none(),
        [n] => Ok(n.into_pyobject(py)?.into_any()),
        _ => Ok(PyTuple::new(py, ns)?.into_any()),
    }
}

pub(super) fn register_rules(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<Transform>()
}

pub(super) fn register_multidimensional(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<Vectorize>()?;
    m.add_class::<Vectorized>()
}
