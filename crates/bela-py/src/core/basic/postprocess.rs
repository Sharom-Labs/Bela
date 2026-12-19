//! SymPy's constructor postprocessors: `Basic._constructor_postprocessor_mapping`
//! maps a class to the functions (by the name of the operation, `"Add"`,
//! `"Mul"` or `"Pow"`) applied to a new operation with an argument of that
//! class, as `Add(C.i, C.j)` becoming a `VectorAdd`.

use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::types::{PyDict, PyList, PyTuple, PyType};

use crate::PyExpr;
use crate::wrappers::class_of;

/// The mapping: a dict that drops the per-class lookup cache when an
/// entry is set or deleted.
#[pyclass(extends = PyDict, module = "sympy_bela.core.basic", name = "_PostprocessorMapping")]
struct PostprocessorMapping;

#[pymethods]
impl PostprocessorMapping {
    #[new]
    #[pyo3(signature = (*_args, **_kwargs))]
    fn new(_args: &Bound<'_, PyTuple>, _kwargs: Option<&Bound<'_, PyDict>>) -> Self {
        PostprocessorMapping
    }

    fn __setitem__(
        slf: &Bound<'_, Self>,
        key: &Bound<'_, PyAny>,
        value: &Bound<'_, PyAny>,
    ) -> PyResult<()> {
        cache(slf.py()).clear();
        slf.as_super().set_item(key, value)
    }

    fn __delitem__(slf: &Bound<'_, Self>, key: &Bound<'_, PyAny>) -> PyResult<()> {
        cache(slf.py()).clear();
        slf.as_super().del_item(key)
    }
}

static MAPPING: PyOnceLock<Py<PostprocessorMapping>> = PyOnceLock::new();

fn mapping(py: Python<'_>) -> PyResult<&Bound<'_, PostprocessorMapping>> {
    MAPPING
        .get_or_try_init(py, || Py::new(py, PostprocessorMapping))
        .map(|m| m.bind(py))
}

/// For each class seen, `{operation name: [functions]}` from the classes
/// of its MRO.
fn cache(py: Python<'_>) -> &Bound<'_, PyDict> {
    static CACHE: PyOnceLock<Py<PyDict>> = PyOnceLock::new();
    CACHE.get_or_init(py, || PyDict::new(py).unbind()).bind(py)
}

fn postprocessors_of<'py>(t: &Bound<'py, PyType>) -> PyResult<Bound<'py, PyDict>> {
    let py = t.py();
    let cache = cache(py);
    if let Some(found) = cache.get_item(t)? {
        return Ok(found.cast_into()?);
    }
    let found = PyDict::new(py);
    let m = mapping(py)?.as_super();
    for klass in t.getattr(pyo3::intern!(py, "__mro__"))?.try_iter()? {
        let Some(entry) = m.get_item(klass?)? else {
            continue;
        };
        for item in entry.call_method0("items")?.try_iter()? {
            let (k, v): (Bound<'_, PyAny>, Bound<'_, PyAny>) = item?.extract()?;
            let list = match found.get_item(&k)? {
                Some(l) => l.cast_into::<PyList>()?,
                None => {
                    let l = PyList::empty(py);
                    found.set_item(&k, &l)?;
                    l
                }
            };
            for f in v.try_iter()? {
                list.append(f?)?;
            }
        }
    }
    cache.set_item(t, &found)?;
    Ok(found)
}

/// Whether any postprocessors are registered.
pub(crate) fn active(py: Python<'_>) -> bool {
    mapping(py).is_ok_and(|m| !m.as_super().is_empty())
}

/// [`postprocess`] of every `Add`, `Mul` and `Pow` of `obj`, innermost
/// first: the engine builds the subexpressions of an operation (the
/// powers `Mul.flatten` combines, say) without the constructors SymPy
/// postprocesses each of them in.
pub(crate) fn postprocess_deep<'py>(obj: Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    let py = obj.py();
    if !active(py) || !obj.is_instance_of::<PyExpr>() {
        return Ok(obj);
    }
    let root = crate::require(&obj)?;
    let c = crate::ctx();
    let mut memo: bela_core::hash::ExprMap<bela_core::Expr> = Default::default();
    for n in bela_core::traverse::post_order(std::slice::from_ref(&root)) {
        let args: Vec<bela_core::Expr> = n.args().iter().map(|a| memo[a].clone()).collect();
        let rebuilt = if args.iter().zip(n.args()).all(|(a, b)| a == b) {
            n.clone()
        } else {
            c.rebuild(n.node(), args).map_err(crate::err)?
        };
        let out = if matches!(
            rebuilt.node(),
            bela_core::Node::Add(_) | bela_core::Node::Mul(_) | bela_core::Node::Pow(_)
        ) {
            crate::require(&postprocess(
                crate::Out(rebuilt).into_pyobject(py)?.into_any(),
            )?)?
        } else {
            rebuilt
        };
        memo.insert(n, out);
    }
    Ok(crate::Out(memo[&root].clone())
        .into_pyobject(py)?
        .into_any())
}

/// `obj` after the postprocessors its arguments' classes give for its
/// class (`"Add"`, `"Mul"` or `"Pow"`), each applied once.
pub(crate) fn postprocess<'py>(obj: Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    let py = obj.py();
    if !active(py) || !obj.is_instance_of::<PyExpr>() {
        return Ok(obj);
    }
    let e = crate::require(&obj)?;
    let name = class_of(py, &e).name()?;
    let funcs: Vec<Bound<'py, PyAny>> = {
        let mut funcs: Vec<Bound<'py, PyAny>> = Vec::new();
        for a in bela_core::order::sympy_args(&e) {
            let found = postprocessors_of(&class_of(py, &a))?;
            if let Some(fs) = found.get_item(&name)? {
                for f in fs.try_iter()? {
                    let f = f?;
                    if !funcs.iter().any(|g| g.is(&f)) {
                        funcs.push(f);
                    }
                }
            }
        }
        funcs
    };
    let mut obj = obj;
    for f in funcs {
        obj = f.call1((obj,))?;
    }
    Ok(obj)
}

/// `_exec_constructor_postprocessors(obj)`, for a sum or product.
#[pyfunction]
fn _exec_constructor_postprocessors<'py>(obj: Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    postprocess(obj)
}

/// Whether any of `exprs` is of a class with constructor postprocessors.
#[pyfunction]
fn _postprocessed(exprs: &Bound<'_, PyAny>) -> PyResult<bool> {
    for e in exprs.try_iter()? {
        if postprocessors_of(&e?.get_type())?.len() > 0 {
            return Ok(true);
        }
    }
    Ok(false)
}

pub(super) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<PostprocessorMapping>()?;
    m.add("_constructor_postprocessor_mapping", mapping(m.py())?)?;
    m.add_function(wrap_pyfunction!(_exec_constructor_postprocessors, m)?)?;
    m.add_function(wrap_pyfunction!(_postprocessed, m)?)?;
    Ok(())
}
