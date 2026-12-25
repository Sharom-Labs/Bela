//! `parse_latex`: the matrix-delimiter check and the backend dispatch.
//! Both of SymPy's backends need an optional package (ANTLR's runtime or
//! Lark); without it they raise SymPy's `ImportError`s. The Lark backend
//! is ported (see `lark`); the ANTLR one is not.
mod lark;
use super::*;
use pyo3::exceptions::{PyImportError, PyNotImplementedError};

const IGNORE_L: &str = r"\s*[{]*\s*";
const IGNORE_R: &str = r"\s*[}]*\s*";
const NO_LEFT: &str = r"(?<!\\left)";
const BEGIN_AMS_MAT: &str = r"\\begin{matrix}";
const END_AMS_MAT: &str = r"\\end{matrix}";
const BEGIN_ARR: &str = r"\\begin{array}{.*?}";
const END_ARR: &str = r"\\end{array}";

/// SymPy's delimiter tables, in order: (begin regex, end regex, ideal
/// begin representative, ideal end representative).
fn delimiters() -> Vec<(String, String, String, String)> {
    let mut out = vec![];
    let opens = [
        (r"\\left\(", r"\\right\)", "\\left(", "\\right)"),
        (r"\(", r"\)", "(", ")"),
        (r"\\left\[", r"\\right\]", "\\left[", "\\right]"),
        (r"\[", r"\]", "[", "]"),
        (r"\\left\|", r"\\right\|", "\\left|", "\\right|"),
        (r"\|", r"\|", "|", "|"),
    ];
    let fenced = |(begin, end, open, close): (&str, &str, &str, &str), array: bool| {
        let (b, e) = if array {
            (BEGIN_ARR, END_ARR)
        } else {
            (BEGIN_AMS_MAT, END_AMS_MAT)
        };
        let guard = if begin.starts_with(r"\\left") {
            ""
        } else {
            NO_LEFT
        };
        let (env, env_end) = if array {
            ("array}{COLUMN_SPECIFIERS", "array")
        } else {
            ("matrix", "matrix")
        };
        (
            format!("{guard}{begin}{IGNORE_L}{b}"),
            format!("{e}{IGNORE_R}{end}"),
            format!("{open}\\begin{{{env}}}"),
            format!("\\end{{{env_end}}}{close}"),
        )
    };
    for f in opens {
        out.push(fenced(f, false));
    }
    for env in ["pmatrix", "bmatrix", "vmatrix"] {
        out.push((
            format!(r"\\begin{{{env}}}"),
            format!(r"\\end{{{env}}}"),
            format!("\\begin{{{env}}}"),
            format!("\\end{{{env}}}"),
        ));
    }
    for f in opens {
        out.push(fenced(f, true));
    }
    out
}

fn latex_error(py: Python<'_>, msg: String) -> PyResult<PyErr> {
    let cls =
        PyModule::import(py, "sympy_bela.parsing.latex.errors")?.getattr("LaTeXParsingError")?;
    Ok(PyErr::from_value(cls.call1((msg,))?))
}

#[pyfunction]
fn _latex_check_matrix_delimiters(latex: &str, py: Python<'_>) -> PyResult<()> {
    let re = re(py)?;
    let table = delimiters();
    // (start, end, match, regex) of every delimiter, sorted by start.
    let mut spans: Vec<(usize, usize, String, String)> = vec![];
    for (begin, end, _, _) in &table {
        for pat in [begin, end] {
            let p = re.call_method1("compile", (pat.as_str(),))?;
            for m in p.call_method1("finditer", (latex,))?.try_iter()? {
                let m = m?;
                let (s, e): (usize, usize) = m.call_method0("span")?.extract()?;
                spans.push((s, e, m.call_method0("group")?.extract()?, pat.clone()));
            }
        }
    }
    spans.sort_by_key(|s| s.0);
    let chars: Vec<char> = latex.chars().collect();
    let n = chars.len();
    let slice = |a: usize, b: usize| -> String { chars[a.min(n)..b.min(n)].iter().collect() };
    let end_repr = |re: &str| table.iter().find(|t| t.1 == re).map(|t| t.3.clone());
    let begin_of_end = |re: &str| table.iter().find(|t| t.1 == re).map(|t| t.2.clone());
    let end_of_begin = |re: &str| table.iter().find(|t| t.0 == re);
    let mut i = 0;
    while i < spans.len() {
        let x = &spans[i];
        let y = spans.get(i + 1);
        i += 2;
        let (mut s, mut sellipsis) = (x.0 as isize - 10, "...");
        if s < 0 {
            s = 0;
            sellipsis = "";
        }
        let (mut e, mut eellipsis) = (x.1 + 10, "...");
        if e > n {
            e = n;
            eellipsis = "";
        }
        if table.iter().any(|t| t.1 == x.3) {
            return Err(latex_error(
                py,
                format!(
                    "Extra '{}' at index {} or missing corresponding '{}' in LaTeX string: {sellipsis}{}{eellipsis}",
                    x.2,
                    x.0,
                    begin_of_end(&x.3).unwrap_or_default(),
                    slice(s as usize, e)
                ),
            )?);
        }
        let Some(y) = y else {
            let correct = end_of_begin(&x.3).map(|t| t.3.clone()).unwrap_or_default();
            return Err(latex_error(
                py,
                format!(
                    "Extra '{}' at index {} or missing corresponding '{correct}' in LaTeX string: {sellipsis}{}{eellipsis}",
                    x.2,
                    x.0,
                    slice(s as usize, e)
                ),
            )?);
        };
        let correct = end_of_begin(&x.3).map(|t| t.1.clone()).unwrap_or_default();
        let sellipsis = if x.0 > 0 { "..." } else { "" };
        let eellipsis = if y.1 < n { "..." } else { "" };
        if y.3 != correct {
            return Err(latex_error(
                py,
                format!(
                    "Expected '{}' to close the '{}' at index {} but found '{}' at index {} of LaTeX string instead: {sellipsis}{}{eellipsis}",
                    end_repr(&correct).unwrap_or_default(),
                    x.2,
                    x.0,
                    y.2,
                    y.0,
                    slice(x.0, y.1)
                ),
            )?);
        }
    }
    Ok(())
}

fn importable(py: Python<'_>, name: &str) -> PyResult<bool> {
    // SymPy's `import_module(name)`: None when the import fails.
    Ok(PyModule::import(py, name).is_ok())
}

#[pyfunction]
#[pyo3(signature = (s, strict=false, backend="antlr"))]
fn _latex_parse<'py>(s: &str, strict: bool, backend: &str, py: Python<'py>) -> PyResult<Obj<'py>> {
    let _ = strict;
    _latex_check_matrix_delimiters(s, py)?;
    match backend {
        "antlr" => {
            if !importable(py, "antlr4")? {
                return Err(PyImportError::new_err(
                    "LaTeX parsing requires the antlr4 Python package, provided by pip (antlr4-python3-runtime) or conda (antlr-python-runtime), version 4.11",
                ));
            }
            Err(PyNotImplementedError::new_err(
                "bela has no ANTLR LaTeX grammar.",
            ))
        }
        "lark" => lark::parse_latex_lark(s, py),
        _ => Err(PyNotImplementedError::new_err(format!(
            "Using the '{backend}' backend in the LaTeX parser is not supported."
        ))),
    }
}

pub(super) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(_latex_check_matrix_delimiters, m)?)?;
    lark::register(m)?;
    m.add_function(wrap_pyfunction!(_latex_parse, m)?)?;
    Ok(())
}
