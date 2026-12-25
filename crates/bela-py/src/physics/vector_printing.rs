//! Dynamic-symbol specializations of the standard native printers.
use crate::attr::AttrExt as _;
use pyo3::prelude::*;
use pyo3::types::{PyList, PyTuple};
fn base<'py>(py: Python<'py>, kind: &str) -> PyResult<Bound<'py, PyAny>> {
    let (module, name) = match kind {
        "str" => ("sympy_bela.printing.str", "StrPrinter"),
        "latex" => ("sympy_bela.printing.latex", "LatexPrinter"),
        _ => ("sympy_bela.printing.pretty.pretty", "PrettyPrinter"),
    };
    PyModule::import(py, module)?.getattr(name)
}
fn undef(e: &Bound<'_, PyAny>) -> PyResult<bool> {
    e.get_type().is_instance(
        &PyModule::import(e.py(), "sympy_bela.core.function")?.getattr("UndefinedFunction")?,
    )
}
fn time(py: Python<'_>) -> PyResult<Bound<'_, PyAny>> {
    PyModule::import(py, "sympy_bela.physics.vector.functions")?
        .getattr("dynamicsymbols")?
        .getattr("_t")
}
#[pyfunction]
fn _vp_function<'py>(
    printer: &Bound<'py, PyAny>,
    e: &Bound<'py, PyAny>,
    kind: &str,
    exp: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    let py = e.py();
    let t = time(py)?;
    let func = e.getattr("func")?;
    let name = func.getattr("__name__")?.extract::<String>()?;
    let undefined = undef(e)?;
    if kind == "str" {
        let s = if undefined {
            base(py, "str")?
                .call0()?
                .call_method1("doprint", (e,))?
                .extract::<String>()?
                .replace(&format!("({})", t.str()?), "")
        } else {
            format!(
                "{name}({})",
                printer
                    .call_method1("stringify", (e.getattr("args")?, ", "))?
                    .extract::<String>()?
            )
        };
        return Ok(s.into_pyobject(py)?.into_any());
    }
    if kind == "latex" {
        let method = format!("_print_{name}");
        if printer.has_attr(&method)? && !undefined {
            let f = printer.getattr(method.as_str())?;
            if crate::printing::is_builtin_print_method(&f) {
                let kw = pyo3::types::PyDict::new(py);
                kw.set_item("exp", exp)?;
                return f.call((e,), Some(&kw));
            }
            return f.call1((e, exp));
        }
        if undefined && e.getattr("args")?.eq(PyTuple::new(py, [&t])?)? {
            let symbol = PyModule::import(py, "sympy_bela.sympy")?
                .getattr("Symbol")?
                .call1((name,))?;
            if !exp.is_none() {
                let b = printer.call_method1("parenthesize", (symbol, 50))?;
                let b = printer.call_method1("parenthesize_super", (b,))?;
                return Ok(format!("{}^{{{}}}", b.extract::<String>()?, exp.str()?)
                    .into_pyobject(py)?
                    .into_any());
            }
            return base(py, "latex")?
                .getattr("_print")?
                .call1((printer, symbol));
        }
        let kw = pyo3::types::PyDict::new(py);
        kw.set_item("exp", exp)?;
        return base(py, "latex")?
            .getattr("_print_Function")?
            .call((printer, e), Some(&kw));
    }
    let symbol = PyModule::import(py, "sympy_bela.sympy")?
        .getattr("Symbol")?
        .call1((name,))?;
    let form = printer.call_method1("_print_Symbol", (symbol,))?;
    if undefined && e.getattr("args")?.eq(PyTuple::new(py, [t])?)? {
        Ok(form)
    } else {
        base(py, "pretty")?
            .getattr("_print_Function")?
            .call1((printer, e))
    }
}
#[pyfunction]
fn _vp_derivative<'py>(
    printer: &Bound<'py, PyAny>,
    e: &Bound<'py, PyAny>,
    kind: &str,
) -> PyResult<Bound<'py, PyAny>> {
    let py = e.py();
    let t = time(py)?;
    let vars = e.getattr("variables")?;
    if kind == "str" {
        let mut found = false;
        for v in vars.try_iter()? {
            if v?.eq(&t)? {
                found = true;
            }
        }
        let dynamic = undef(&e.getattr("args")?.get_item(0)?)?;
        if found & dynamic {
            let mut text = e
                .getattr("args")?
                .get_item(0)?
                .getattr("func")?
                .str()?
                .extract::<String>()?;
            let mark = PyModule::import(py, "sympy_bela.physics.vector.functions")?
                .getattr("dynamicsymbols")?
                .getattr("_str")?;
            for _ in 0..vars.len()? {
                text.push_str(&mark.extract::<String>()?);
            }
            return Ok(text.into_pyobject(py)?.into_any());
        }
        return base(py, "str")?.call0()?.call_method1("doprint", (e,));
    }
    if kind == "latex" {
        let e = e.call_method0("doit")?;
        if !e.is_instance(
            &PyModule::import(py, "sympy_bela.core.function")?.getattr("Derivative")?,
        )? {
            return Ok(format!(
                "\\left({}\\right)",
                printer.call_method1("doprint", (e,))?.extract::<String>()?
            )
            .into_pyobject(py)?
            .into_any());
        }
        // Keep the source generator's atom/free-symbol evaluation even though it
        // yields only True and therefore never rejects an expression.
        let ts = pyo3::types::PySet::new(py, [&t])?;
        for atom in e
            .getattr("expr")?
            .call_method1(
                "atoms",
                (PyModule::import(py, "sympy_bela.core.function")?.getattr("AppliedUndef")?,),
            )?
            .try_iter()?
        {
            let _ = atom?.getattr("free_symbols")?.eq(&ts)?;
        }
        let variables = e.getattr("variables")?;
        for v in variables.try_iter()? {
            if !v?.eq(&t)? {
                return base(py, "latex")?
                    .getattr("_print_Derivative")?
                    .call1((printer, e));
            }
        }
        // The source's AppliedUndef/free_symbols generator yields only True values,
        // so its `not all(...)` test never rejects an expression.
        let dots = variables.len()?;
        let b = printer
            .call_method1("_print_Function", (e.getattr("expr")?,))?
            .extract::<String>()?;
        let (head, tail) = b
            .split_once('_')
            .map_or((b.as_str(), None), |(h, t)| (h, Some(t)));
        let accent = match dots {
            1 => "dot",
            2 => "ddot",
            3 => "dddot",
            4 => "ddddot",
            _ => {
                return base(py, "latex")?
                    .getattr("_print_Derivative")?
                    .call1((printer, e));
            }
        };
        let mut text = format!("\\{accent}{{{head}}}");
        if let Some(tail) = tail {
            text.push('_');
            text.push_str(tail);
        }
        return Ok(text.into_pyobject(py)?.into_any());
    }
    let expr = e.getattr("expr")?;
    for v in vars.try_iter()? {
        if !v?.eq(&t)? {
            return base(py, "pretty")?
                .getattr("_print_Derivative")?
                .call1((printer, e));
        }
    }
    if !undef(&expr)? || !expr.getattr("args")?.eq(PyTuple::new(py, [t])?)? {
        return base(py, "pretty")?
            .getattr("_print_Derivative")?
            .call1((printer, e));
    }
    let form = printer.call_method1("_print_Function", (expr,))?;
    let picture = form.getattr("picture")?;
    let dots = vars.len()?;
    if picture.len()? > 1 || dots >= 5 {
        return base(py, "pretty")?
            .getattr("_print_Derivative")?
            .call1((printer, e));
    }
    let text = picture.get_item(0)?.extract::<String>()?;
    if !printer.getattr("_use_unicode")?.is_truthy()? {
        form.setattr(
            "picture",
            PyList::new(py, [format!("{text}{}(t)", "'".repeat(dots))])?,
        )?;
    } else {
        let accent = ["", "\u{0307}", "\u{0308}", "\u{20db}", "\u{20dc}"][dots];
        let value = PyModule::import(py, "sympy_bela.printing.pretty.pretty_symbology")?
            .getattr("center_accent")?
            .call1((text, accent))?;
        form.setattr("picture", PyList::new(py, [value])?)?;
    }
    Ok(form)
}
#[pyfunction]
fn _vp_repr<'py>(s: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    Ok(s.repr()?.into_any())
}
#[pyfunction]
fn _vp_entry<'py>(
    expr: &Bound<'py, PyAny>,
    settings: &Bound<'py, pyo3::types::PyDict>,
    kind: &str,
) -> PyResult<Bound<'py, PyAny>> {
    let py = expr.py();
    let module = PyModule::import(py, "sympy_bela.physics.vector.printing")?;
    let cls = match kind {
        "str" | "print" => "VectorStrPrinter",
        "repr" => "VectorStrReprPrinter",
        "latex" => "VectorLatexPrinter",
        _ => "VectorPrettyPrinter",
    };
    if kind == "print" {
        let result = module.getattr("vsprint")?.call((expr,), Some(settings))?;
        if !result.eq("None")? {
            let b = PyModule::import(py, "builtins")?;
            b.setattr("_", &result)?;
            b.call_method1("print", (result,))?;
        }
        return Ok(py.None().into_bound(py));
    }
    let printer = module.getattr(cls)?.call1((settings,))?;
    if kind == "pretty" {
        let unicode = printer.getattr("_settings")?.get_item("use_unicode")?;
        let toggle = PyModule::import(py, "sympy_bela.printing.pretty.pretty_symbology")?
            .getattr("pretty_use_unicode")?;
        let old = toggle.call1((unicode,))?;
        let result = printer.call_method1("doprint", (expr,));
        toggle.call1((old,))?;
        return result;
    }
    printer.call_method1("doprint", (expr,))
}
#[pyfunction]
fn _vp_init(kwargs: &Bound<'_, pyo3::types::PyDict>) -> PyResult<()> {
    let py = kwargs.py();
    let m = PyModule::import(py, "sympy_bela.physics.vector.printing")?;
    for (key, name) in [
        ("str_printer", "vsstrrepr"),
        ("pretty_printer", "vpprint"),
        ("latex_printer", "vlatex"),
    ] {
        kwargs.set_item(key, m.getattr(name)?)?;
    }
    m.getattr("init_printing")?.call((), Some(kwargs))?;
    Ok(())
}
pub(super) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(_vp_repr, m)?)?;
    m.add_function(wrap_pyfunction!(_vp_entry, m)?)?;
    m.add_function(wrap_pyfunction!(_vp_init, m)?)?;
    m.add_function(wrap_pyfunction!(_vp_function, m)?)?;
    m.add_function(wrap_pyfunction!(_vp_derivative, m)?)?;
    Ok(())
}
