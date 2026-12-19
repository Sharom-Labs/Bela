//! `parse_maxima`: Maxima's syntax rewritten into SymPy's by regular
//! substitutions, then sympified with the Maxima helper functions.
use super::*;
use pyo3::types::PyDict;

/// SymPy's `sub_dict`, in its order: replacement, pattern.
const SUBSTITUTIONS: [(&str, &str); 15] = [
    ("pi", r"%pi"),
    ("E", r"%e"),
    ("I", r"%i"),
    ("**", r"\^"),
    ("oo", r"\binf\b"),
    ("-oo", r"\bminf\b"),
    ("'-'", r"\bminus\b"),
    ("maxima_expand", r"\bexpand\b"),
    ("maxima_float", r"\bfloat\b"),
    ("maxima_trigexpand", r"\btrigexpand"),
    ("maxima_sum", r"\bsum\b"),
    ("maxima_product", r"\bproduct\b"),
    ("cancel", r"\bratsimp\b"),
    ("maxima_csc", r"\bcsc\b"),
    ("maxima_sec", r"\bsec\b"),
];

#[pyfunction]
#[pyo3(signature = (s, globals=None, name_dict=None))]
fn _parse_maxima<'py>(
    s: &str,
    globals: Option<Bound<'py, PyAny>>,
    name_dict: Option<Bound<'py, PyAny>>,
    py: Python<'py>,
) -> PyResult<Obj<'py>> {
    let re = re(py)?;
    // str.strip() then str.rstrip('; ').
    let mut text: Obj<'py> = s
        .into_pyobject(py)?
        .call_method0("strip")?
        .call_method1("rstrip", ("; ",))?;
    for (replacement, pattern) in SUBSTITUTIONS {
        text = re
            .call_method1("compile", (pattern,))?
            .call_method1("sub", (replacement, &text))?;
    }
    let var_match = re
        .call_method1("compile", (r"^\s*(\w+)\s*:",))?
        .call_method1("search", (&text,))?;
    let mut assign = None;
    if var_match.is_truthy()? {
        assign = Some(var_match.call_method1("group", (1,))?);
        let end = var_match.call_method0("end")?;
        text = text
            .get_item(pyo3::types::PySlice::new(py, end.extract()?, isize::MAX, 1))?
            .call_method0("strip")?;
    }
    let helpers = PyModule::import(py, "sympy_bela.parsing.maxima")?.getattr("MaximaHelpers")?;
    let dct = helpers.getattr("__dict__")?.call_method0("copy")?;
    if let Some(names) = name_dict {
        dct.call_method1("update", (names,))?;
    }
    let kw = PyDict::new(py);
    kw.set_item("locals", &dct)?;
    let obj = sy(py, "sympify")?.call((text,), Some(&kw))?;
    if let (Some(var), Some(g)) = (assign, globals) {
        if g.is_truthy()? {
            g.set_item(var, &obj)?;
        }
    }
    Ok(obj)
}

pub(super) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(_parse_maxima, m)?)?;
    Ok(())
}
