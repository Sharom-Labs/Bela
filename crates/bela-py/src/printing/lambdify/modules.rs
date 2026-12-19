//! `lambdify`'s tables of module namespaces, its choice of printer, the
//! generated function's docstring and `_imp_namespace`.

use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList, PyTuple};

use super::super::native::native_expr;
use super::Names;

use bela_printing::lambdify::modules::MODULES;

/// `{name: (default, translations, import_commands)}` for the modules.
#[pyfunction]
fn _lambdify_modules(py: Python<'_>) -> PyResult<Bound<'_, PyDict>> {
    let out = PyDict::new(py);
    for (name, complex_i, translations, imports) in MODULES {
        let default = PyDict::new(py);
        if *complex_i {
            default.set_item("I", pyo3::types::PyComplex::from_doubles(py, 0.0, 1.0))?;
        }
        let tr = PyDict::new(py);
        for (k, v) in *translations {
            tr.set_item(k, v)?;
        }
        let imp = PyTuple::new(py, *imports)?;
        out.set_item(name, (default, tr, imp))?;
    }
    Ok(out)
}

/// The printer `lambdify` uses for `namespaces` (the modules and dicts it
/// was given): the module's printer, printing unknown functions by name
/// and the names the dicts define as they are.
#[pyfunction]
fn _lambdify_printer<'py>(
    py: Python<'py>,
    namespaces: &Bound<'py, PyList>,
) -> PyResult<Bound<'py, PyAny>> {
    // Capture builtin list storage before imports, as the former Vec did.
    let namespaces = PyTuple::new(py, namespaces.iter())?;
    let pycode = py.import("sympy_bela.printing.pycode")?;
    let numpy = py.import("sympy_bela.printing.numpy")?;
    let args = (&namespaces,).into_pyobject(py)?;
    let (module, name): (String, String) =
        crate::native::call(py, "printing_pr4.printer_select", &args, None)?.extract(py)?;
    // Resolve and retain the real class before namespace-key hash callbacks.
    let cls = match module.as_str() {
        "sympy.printing.pycode" => pycode.getattr(name.as_str())?,
        "sympy.printing.numpy" => numpy.getattr(name.as_str())?,
        path => py
            .import(path.replacen("sympy.", "sympy_bela.", 1).as_str())?
            .getattr(name.as_str())?,
    };
    let settings = crate::native::call(py, "printing_pr4.printer_settings", &args, None)?;
    cls.call1((settings,))
}

/// Whether `expr` has more than `limit` nodes, counted as
/// `postorder_traversal` visits them.
fn too_large(
    py: Python<'_>,
    n: &Names<'_>,
    e: &Bound<'_, PyAny>,
    limit: i64,
    count: &mut i64,
) -> PyResult<bool> {
    if let Some(x) = native_expr(e) {
        return Ok(bela_printing::lambdify::too_large(&x, limit, count));
    }
    let bindings = (
        &n.basic,
        &n.expr,
        &n.dummy,
        &n.function,
        &n.derivative,
        &n.matrix_base,
        &n.sympify,
    )
        .into_pyobject(py)?;
    let args = (e, limit, *count, bindings).into_pyobject(py)?;
    let (result, new_count): (bool, i64) =
        crate::native::call(py, "printing_pr4.too_large", &args, None)?.extract(py)?;
    *count = new_count;
    Ok(result)
}

/// The generated function's docstring.
#[pyfunction]
#[pyo3(signature = (names, expr, funcstr, imp_mod_lines, docstring_limit=None))]
fn _lambdify_docstring(
    py: Python<'_>,
    names: Vec<String>,
    expr: &Bound<'_, PyAny>,
    funcstr: &str,
    imp_mod_lines: Vec<String>,
    docstring_limit: Option<i64>,
) -> PyResult<String> {
    let n = Names::new(py)?;
    let textwrap = py.import("textwrap")?;
    let sig = format!("func({})", names.join(", "));
    let kw = PyDict::new(py);
    kw.set_item("subsequent_indent", " ".repeat(8))?;
    let sig: String = textwrap.call_method("fill", (sig,), Some(&kw))?.extract()?;
    let large = match docstring_limit {
        Some(limit) => too_large(py, &n, expr, limit, &mut 0)?,
        None => false,
    };
    let (expr_str, src_str) = if large {
        (
            "EXPRESSION REDACTED DUE TO LENGTH, (see lambdify's `docstring_limit`)".to_string(),
            "SOURCE CODE REDACTED DUE TO LENGTH, (see lambdify's `docstring_limit`)".to_string(),
        )
    } else {
        let mut s = expr.str()?.to_string();
        if s.chars().count() > 78 {
            let first: String = textwrap
                .call_method1("wrap", (s.as_str(), 75))?
                .get_item(0)?
                .extract()?;
            s = first + "...";
        }
        (s, funcstr.to_string())
    };
    Ok(bela_printing::lambdify::docstring(
        &sig,
        &expr_str,
        &src_str,
        &imp_mod_lines,
    ))
}

/// `_imp_namespace(expr, namespace=None)`: the implementations of the
/// functions in `expr`, by name.
#[pyfunction]
#[pyo3(signature = (expr, namespace=None))]
fn _imp_namespace<'py>(
    py: Python<'py>,
    expr: &Bound<'py, PyAny>,
    namespace: Option<&Bound<'py, PyDict>>,
) -> PyResult<Bound<'py, PyDict>> {
    let namespace = match namespace {
        Some(ns) => ns.clone(),
        None => PyDict::new(py),
    };
    let n = Names::new(py)?;
    let function_class = py.import("sympy_bela.core")?.getattr("FunctionClass")?;
    let storage_iter = pyo3::wrap_pyfunction!(crate::native::builtin_dict_storage_iterator, py)?;
    let bindings = (
        &n.basic,
        &n.expr,
        &n.dummy,
        &n.function,
        &n.derivative,
        &n.matrix_base,
        &n.sympify,
        &function_class,
        storage_iter,
    )
        .into_pyobject(py)?;
    let args = (expr, &namespace, bindings).into_pyobject(py)?;
    Ok(
        crate::native::call(py, "printing_pr4.imp_namespace", &args, None)?
            .into_bound(py)
            .cast_into::<PyDict>()?,
    )
}

pub(super) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(_lambdify_modules, m)?)?;
    m.add_function(wrap_pyfunction!(_lambdify_printer, m)?)?;
    m.add_function(wrap_pyfunction!(_lambdify_docstring, m)?)?;
    m.add_function(wrap_pyfunction!(_imp_namespace, m)?)?;
    Ok(())
}
