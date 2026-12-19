//! What a dispatcher reads from its implementations through `inspect`:
//! parameter annotations (a signature for `add`), docstrings and source.

use pyo3::prelude::*;
use pyo3::types::{PyList, PyTuple, PyType};

use super::super::{signature, str_signature};
use super::Dispatcher;

/// The function's parameters, without the first (`self`) for a method.
pub(super) fn params<'py>(func: &Bound<'py, PyAny>, method: bool) -> PyResult<Bound<'py, PyList>> {
    let py = func.py();
    let sig = py.import("inspect")?.call_method1("signature", (func,))?;
    let all = PyList::new(
        py,
        sig.getattr("parameters")?
            .call_method0("values")?
            .try_iter()?
            .collect::<PyResult<Vec<_>>>()?,
    )?;
    if method && !all.is_empty() {
        return PyList::new(py, all.iter().skip(1));
    }
    Ok(all)
}

/// The annotations of the positional parameters when every one has one.
/// A plain function with no parameters at all has none.
pub(super) fn annotations<'py>(
    func: &Bound<'py, PyAny>,
    method: bool,
) -> PyResult<Option<Vec<Bound<'py, PyAny>>>> {
    let py = func.py();
    let ps = params(func, method)?;
    if !method && ps.is_empty() {
        return Ok(None);
    }
    let param = py.import("inspect")?.getattr("Parameter")?;
    let positional = PyTuple::new(
        py,
        [
            param.getattr("POSITIONAL_ONLY")?,
            param.getattr("POSITIONAL_OR_KEYWORD")?,
        ],
    )?;
    let empty = param.getattr("empty")?;
    let mut out = Vec::new();
    for p in ps.iter() {
        if positional.contains(p.getattr("kind")?)? {
            let ann = p.getattr("annotation")?;
            if ann.is(&empty) {
                return Ok(None);
            }
            out.push(ann);
        }
    }
    Ok(Some(out))
}

/// The dispatcher's docstring: its own doc, then each implementation's
/// under its signature (least specific first), then the signatures of
/// those without one.
pub(super) fn docstring(d: &Bound<'_, Dispatcher>) -> PyResult<String> {
    let py = d.py();
    let (name, doc, ordered) = {
        let this = d.borrow();
        (
            this.name.bind(py).str()?.to_string(),
            this.doc.bind(py).clone(),
            this.ordered(py),
        )
    };
    let mut docs = vec![format!("Multiply dispatched method: {name}")];
    if doc.is_truthy()? {
        docs.push(doc.str()?.to_string());
    }
    let mut other = Vec::new();
    for (sig, func) in ordered.into_iter().rev() {
        let sig = str_signature(sig)?;
        let fdoc = func
            .getattr("__doc__")
            .ok()
            .filter(|f| f.is_truthy().unwrap_or(false));
        match fdoc {
            Some(fdoc) => {
                let head = format!("Inputs: <{sig}>\n");
                let rule = "-".repeat(head.chars().count());
                let body = fdoc.call_method0("strip")?.str()?.to_string();
                docs.push(format!("{head}{rule}\n{body}"));
            }
            None => other.push(sig),
        }
    }
    if !other.is_empty() {
        docs.push(format!("Other signatures:\n    {}", other.join("\n    ")));
    }
    Ok(docs.join("\n\n"))
}

pub(super) fn print(obj: &Bound<'_, PyAny>) -> PyResult<()> {
    obj.py().import("builtins")?.call_method1("print", (obj,))?;
    Ok(())
}

// The file and source code of `func`.
#[doc = ""]
#[pyfunction]
pub(super) fn source(func: &Bound<'_, PyAny>) -> PyResult<String> {
    let inspect = func.py().import("inspect")?;
    let file = inspect.call_method1("getsourcefile", (func,))?.str()?;
    let code = inspect.call_method1("getsource", (func,))?.str()?;
    Ok(format!("File: {file}\n\n{code}"))
}

// The names of the types in a signature, joined by commas.
// Python docstring: SymPy's (see crate::sympy_docs).
#[doc = bela_docs::sympy__multipledispatch__dispatcher__str_signature!()]
#[pyfunction(name = "str_signature")]
fn str_signature_py(sig: &Bound<'_, PyAny>) -> PyResult<String> {
    str_signature(signature(sig)?)
}

#[pyfunction]
fn dispatcher_doc(d: &Bound<'_, Dispatcher>) -> PyResult<String> {
    docstring(d)
}

/// Make `__doc__` of the dispatcher classes the computed docstring. The
/// class docstring the type is created with would shadow a getter.
pub(super) fn install_doc(classes: &[Bound<'_, PyType>]) -> PyResult<()> {
    let Some(first) = classes.first() else {
        return Ok(());
    };
    let py = first.py();
    let fget = wrap_pyfunction!(dispatcher_doc, py)?;
    let prop = py.import("builtins")?.getattr("property")?.call1((fget,))?;
    for cls in classes {
        cls.setattr("__doc__", &prop)?;
    }
    Ok(())
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(source, m)?)?;
    m.add_function(wrap_pyfunction!(str_signature_py, m)?)?;
    Ok(())
}
