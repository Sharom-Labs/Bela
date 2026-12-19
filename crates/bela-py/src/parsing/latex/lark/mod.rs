//! SymPy's Lark LaTeX backend (`sympy.parsing.latex.lark`). Lark runs the
//! grammar (`python/sympy_bela/parsing/latex/lark/grammar`); everything else is
//! here: building and running `LarkLaTeXParser`, and the rules of
//! `TransformToSymPyExpr`, which map each parse-tree node to an expression.
//! The Python transformer class only forwards each Lark callback (one per
//! rule or token name in `RULES`) to `_latex_lark_rule`, so Lark wraps rule
//! errors in its `VisitError` and subclasses can override single rules.
mod functions;
mod matrices;

use super::*;
use crate::attr::AttrExt as _;
use pyo3::call::PyCallArgs;
use pyo3::exceptions::PyImportError;
use pyo3::sync::PyOnceLock;
use pyo3::types::{PyDict, PyList, PyTuple};

/// The callbacks `TransformToSymPyExpr` defines: token callbacks (upper
/// case) and rule callbacks, as SymPy names them.
const RULES: &[&str] = &[
    "multi_letter_symbol",
    "latex_string",
    "group_round_parentheses",
    "group_square_brackets",
    "group_curly_parentheses",
    "eq",
    "ne",
    "lt",
    "lte",
    "gt",
    "gte",
    "add",
    "sub",
    "mul",
    "div",
    "fraction",
    "binomial",
    "list_of_expressions",
    "function_applied",
    "min",
    "max",
    "sin",
    "cos",
    "tan",
    "csc",
    "sec",
    "cot",
    "sin_power",
    "cos_power",
    "tan_power",
    "csc_power",
    "sec_power",
    "cot_power",
    "arcsin",
    "arccos",
    "arctan",
    "arccsc",
    "arcsec",
    "arccot",
    "sinh",
    "cosh",
    "tanh",
    "asinh",
    "acosh",
    "atanh",
    "abs",
    "floor",
    "ceil",
    "factorial",
    "conjugate",
    "square_root",
    "exponential",
    "adjugate",
];

/// Python context for the remaining legacy transformer callbacks.
pub(super) struct Cx<'py> {
    py: Python<'py>,
}

impl<'py> Cx<'py> {
    fn new(this: Obj<'py>) -> Self {
        Self { py: this.py() }
    }

    /// `sympy.<name>(*args)`.
    fn call<A: PyCallArgs<'py>>(&self, name: &str, args: A) -> PyResult<Obj<'py>> {
        sy(self.py, name)?.call1(args)
    }

    /// SymPy's `_obj_is_sympy_Matrix`.
    fn is_matrix(&self, obj: &Obj<'py>) -> PyResult<bool> {
        if obj.has_attr("is_Matrix")? {
            return obj.getattr("is_Matrix")?.is_truthy();
        }
        obj.is_instance(&sy(self.py, "Matrix")?)
    }

    fn error(&self, msg: String) -> PyResult<PyErr> {
        latex_error(self.py, msg)
    }
}

/// The callback's argument list: `tokens[i]` with Python's indexing.
pub(super) struct Args<'py>(Bound<'py, PyList>);

impl<'py> Args<'py> {
    fn at(&self, i: isize) -> PyResult<Obj<'py>> {
        self.0.as_any().get_item(i)
    }
}

#[pyfunction]
fn _latex_lark_rule_names() -> Vec<&'static str> {
    RULES.to_vec()
}

/// One `TransformToSymPyExpr` callback: rule `name` applied to `tokens`
/// (the children list, or the token itself for token callbacks).
#[pyfunction]
fn _latex_lark_rule<'py>(this: Obj<'py>, name: &str, tokens: Obj<'py>) -> PyResult<Obj<'py>> {
    let cx = Cx::new(this);
    let list = match tokens.cast::<PyList>() {
        Ok(l) => l.clone(),
        Err(_) => PyList::new(cx.py, tokens.try_iter()?.collect::<PyResult<Vec<_>>>()?)?,
    };
    let t = Args(list);
    let out = match name {
        "adjugate" => matrices::rule(&cx, name, &t)?,
        _ => functions::rule(&cx, name, &t)?,
    };
    Ok(out)
}

/// `LarkLaTeXParser.__init__`.
#[pyfunction]
#[pyo3(signature = (this, print_debug_output, transform, grammar_file, transformer))]
fn _latex_lark_parser_init<'py>(
    this: Obj<'py>,
    print_debug_output: Obj<'py>,
    transform: Obj<'py>,
    grammar_file: Obj<'py>,
    transformer: Obj<'py>,
) -> PyResult<()> {
    let py = this.py();
    let lark = PyModule::import(py, "lark")?;
    let os_path = PyModule::import(py, "os.path")?;
    let path = PyModule::import(py, "pathlib")?.getattr("Path")?;
    let here =
        PyModule::import(py, "sympy_bela.parsing.latex.lark.latex_parser")?.getattr("__file__")?;
    let grammar_dir = os_path.call_method1(
        "join",
        (os_path.call_method1("dirname", (here,))?, "grammar/"),
    )?;
    let file = if grammar_file.is_none() {
        os_path.call_method1("join", (&grammar_dir, "latex.lark"))?
    } else {
        grammar_file
    };
    let kw = PyDict::new(py);
    kw.set_item("encoding", "utf-8")?;
    let grammar = path
        .call1((file,))?
        .call_method("read_text", (), Some(&kw))?;
    let opts = PyDict::new(py);
    opts.set_item("source_path", &grammar_dir)?;
    opts.set_item("parser", "earley")?;
    opts.set_item("start", "latex_string")?;
    opts.set_item("lexer", "auto")?;
    opts.set_item("ambiguity", "explicit")?;
    opts.set_item("propagate_positions", false)?;
    opts.set_item("maybe_placeholders", false)?;
    opts.set_item("keep_all_tokens", true)?;
    this.setattr(
        "parser",
        lark.getattr("Lark")?.call((grammar,), Some(&opts))?,
    )?;
    this.setattr("print_debug_output", print_debug_output)?;
    this.setattr("transform_expr", transform)?;
    let class = if transformer.is_none() {
        PyModule::import(py, "sympy_bela.parsing.latex.lark.transformer")?
            .getattr("TransformToSymPyExpr")?
    } else {
        transformer
    };
    this.setattr("transformer", class.call0()?)?;
    Ok(())
}

/// `LarkLaTeXParser.doparse`.
#[pyfunction]
fn _latex_lark_doparse<'py>(this: Obj<'py>, s: Obj<'py>) -> PyResult<Obj<'py>> {
    let py = this.py();
    let logger = PyModule::import(py, "lark")?.getattr("logger")?;
    let debug = this.getattr("print_debug_output")?.is_truthy()?;
    if debug {
        let level = PyModule::import(py, "logging")?.getattr("DEBUG")?;
        logger.call_method1("setLevel", (level,))?;
    }
    let tree = this.getattr("parser")?.call_method1("parse", (&s,))?;
    if !this.getattr("transform_expr")?.is_truthy()? {
        logger.call_method1("debug", ("expression = %s", &s))?;
        logger.call_method1("debug", (&tree,))?;
        logger.call_method1("debug", (tree.call_method0("pretty")?,))?;
        return Ok(tree);
    }
    if debug {
        logger.call_method1("debug", ("expression = %s", &s))?;
        logger.call_method1("debug", (tree.call_method0("pretty")?,))?;
    }
    let expr = this
        .getattr("transformer")?
        .call_method1("transform", (tree,))?;
    if debug {
        logger.call_method1("debug", ("SymPy expression = %s", &expr))?;
    }
    Ok(expr)
}

/// `parse_latex_lark`: the module's default parser, built on first use.
pub(super) fn parse_latex_lark<'py>(s: &str, py: Python<'py>) -> PyResult<Obj<'py>> {
    if !importable(py, "lark")? {
        return Err(PyImportError::new_err("Lark is probably not installed"));
    }
    static PARSER: PyOnceLock<Py<PyAny>> = PyOnceLock::new();
    let parser = PARSER.get_or_try_init(py, || {
        let class = PyModule::import(py, "sympy_bela.parsing.latex.lark.latex_parser")?
            .getattr("LarkLaTeXParser")?;
        Ok::<_, PyErr>(class.call0()?.unbind())
    })?;
    parser.bind(py).call_method1("doparse", (s,))
}

#[pyfunction]
fn _latex_parse_lark<'py>(s: &str, py: Python<'py>) -> PyResult<Obj<'py>> {
    parse_latex_lark(s, py)
}

pub(super) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(_latex_lark_rule_names, m)?)?;
    m.add_function(wrap_pyfunction!(_latex_lark_rule, m)?)?;
    m.add_function(wrap_pyfunction!(_latex_lark_parser_init, m)?)?;
    m.add_function(wrap_pyfunction!(_latex_lark_doparse, m)?)?;
    m.add_function(wrap_pyfunction!(_latex_parse_lark, m)?)?;
    Ok(())
}
