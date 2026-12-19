//! `experimental_lambdify`'s `Lambdifier`: translates an expression's
//! printed form into Python source over a chosen numeric namespace (NumPy,
//! `math`, `cmath` or interval arithmetic) and compiles it.
//!
//! The translation works on the printed string: it is split into a tree of
//! function calls, function names are mapped to the namespace's (or wrapped
//! in `evalf` calls), and constants are substituted in the plain text.
use pyo3::exceptions::{PyImportError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyString, PyTuple, PyType};

use bela_plotting::lambdifier::*;

fn tree_to_py<'py>(py: Python<'py>, t: &Tree) -> PyResult<Bound<'py, PyAny>> {
    Ok(match t {
        Tree::Str(s) => PyString::new(py, s).into_any(),
        Tree::Func(f, a) => {
            PyTuple::new(py, [PyString::new(py, f).into_any(), tree_to_py(py, a)?])?.into_any()
        }
        Tree::Seq(h, f, r) => PyTuple::new(
            py,
            [
                PyString::new(py, h).into_any(),
                tree_to_py(py, f)?,
                tree_to_py(py, r)?,
            ],
        )?
        .into_any(),
    })
}

fn tree_from_py(t: &Bound<'_, PyAny>) -> PyResult<Tree> {
    if let Ok(s) = t.cast::<PyString>() {
        return Ok(Tree::Str(s.to_str()?.to_owned()));
    }
    let items: Vec<Bound<'_, PyAny>> = t.try_iter()?.collect::<PyResult<_>>()?;
    match items.as_slice() {
        [f, a] => Ok(Tree::Func(f.extract()?, Box::new(tree_from_py(a)?))),
        [h, f, r] => Ok(Tree::Seq(
            h.extract()?,
            Box::new(tree_from_py(f)?),
            Box::new(tree_from_py(r)?),
        )),
        _ => Err(PyValueError::new_err("malformed expression tree")),
    }
}

fn table_to_py<'py>(py: Python<'py>, table: &Table) -> PyResult<Bound<'py, PyDict>> {
    let d = PyDict::new(py);
    for (k, v) in &table.0 {
        d.set_item(k, v)?;
    }
    Ok(d)
}

fn pairs_dict<'py>(py: Python<'py>, p: &[(&str, &str)]) -> PyResult<Bound<'py, PyDict>> {
    let d = PyDict::new(py);
    for (k, v) in p {
        d.set_item(k, v)?;
    }
    Ok(d)
}

#[pyclass(
    name = "Lambdifier",
    module = "sympy_bela.plotting.experimental_lambdify",
    subclass,
    dict
)]
pub(crate) struct Lambdifier {
    #[pyo3(get, set)]
    print_lambda: bool,
    #[pyo3(get, set)]
    use_evalf: bool,
    #[pyo3(get, set)]
    float_wrap_evalf: bool,
    #[pyo3(get, set)]
    complex_wrap_evalf: bool,
    #[pyo3(get, set)]
    use_np: bool,
    #[pyo3(get, set)]
    use_python_math: bool,
    #[pyo3(get, set)]
    use_python_cmath: bool,
    #[pyo3(get, set)]
    use_interval: bool,
    #[pyo3(get)]
    eval_str: String,
    #[pyo3(get)]
    lambda_func: Py<PyAny>,
    dict_str: Table,
    dict_fun: Table,
}

impl Lambdifier {
    fn portable(&self) -> Translator<'_> {
        Translator {
            use_evalf: self.use_evalf,
            float_wrap_evalf: self.float_wrap_evalf,
            complex_wrap_evalf: self.complex_wrap_evalf,
            use_np: self.use_np,
            use_python_math: self.use_python_math,
            use_python_cmath: self.use_python_cmath,
            use_interval: self.use_interval,
            dict_str: &self.dict_str,
            dict_fun: &self.dict_fun,
        }
    }
    fn make_dict_str(&self) -> Table {
        self.portable().make_dict_str()
    }
    fn make_dict_fun(&self) -> Table {
        self.portable().make_dict_fun()
    }
    fn translate_str_(&self, s: &str) -> String {
        self.portable().translate_str_(s)
    }
    fn translate(&self, tree: &Tree) -> String {
        self.portable().translate(tree)
    }
    fn translate_func_(&self, name: &str, tree: &Tree) -> String {
        self.portable().translate_func_(name, tree)
    }
}

/// `str(func)` reduced to the bare name, as the source's workaround for
/// classes (`<class '...Integral'>`) and functions (`<function sqrt at ...>`).
fn func_name(func: &Bound<'_, PyAny>) -> PyResult<String> {
    Ok(function_name(func.str()?.to_str()?))
}

fn sympy_expression_namespace<'py>(
    expr: &Bound<'py, PyAny>,
    d: &Bound<'py, PyDict>,
) -> PyResult<()> {
    if expr.is_none() {
        return Ok(());
    }
    let py = expr.py();
    let root = py.import("sympy_bela.sympy")?;
    let skip = (root.getattr("Symbol")?, root.getattr("NumberSymbol")?);
    let special = [
        root.getattr("I")?,
        root.getattr("zoo")?,
        root.getattr("oo")?,
    ];
    let func = expr.getattr("func")?;
    let name = func_name(&func)?;
    let sub = PyDict::new(py);
    for a in expr.getattr("args")?.try_iter()? {
        let a = a?;
        if a.is_instance(&skip.0)? || a.is_instance(&skip.1)? {
            continue;
        }
        let mut is_special = false;
        for s in &special {
            if a.eq(s)? {
                is_special = true;
                break;
            }
        }
        if !is_special {
            sympy_expression_namespace(&a, &sub)?;
        }
    }
    sub.set_item(name, func)?;
    d.update(sub.as_mapping())
}

fn sympy_atoms_namespace<'py>(expr: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyDict>> {
    let py = expr.py();
    let root = py.import("sympy_bela.sympy")?;
    let atoms = expr.call_method1(
        "atoms",
        (
            root.getattr("Symbol")?,
            root.getattr("NumberSymbol")?,
            root.getattr("I")?,
            root.getattr("zoo")?,
            root.getattr("oo")?,
        ),
    )?;
    let d = PyDict::new(py);
    for a in atoms.try_iter()? {
        let a = a?;
        d.set_item(a.str()?, a)?;
    }
    Ok(d)
}

#[pymethods]
impl Lambdifier {
    #[new]
    #[pyo3(signature = (args, expr, print_lambda=false, use_evalf=false, float_wrap_evalf=false,
        complex_wrap_evalf=false, use_np=false, use_python_math=false, use_python_cmath=false,
        use_interval=false))]
    #[allow(clippy::too_many_arguments)]
    fn new(
        args: &Bound<'_, PyAny>,
        expr: &Bound<'_, PyAny>,
        print_lambda: bool,
        use_evalf: bool,
        float_wrap_evalf: bool,
        complex_wrap_evalf: bool,
        use_np: bool,
        use_python_math: bool,
        use_python_cmath: bool,
        use_interval: bool,
    ) -> PyResult<Self> {
        let py = args.py();
        let mut me = Lambdifier {
            print_lambda,
            use_evalf,
            float_wrap_evalf,
            complex_wrap_evalf,
            use_np,
            use_python_math,
            use_python_cmath,
            use_interval,
            eval_str: String::new(),
            lambda_func: py.None(),
            dict_str: Table::default(),
            dict_fun: Table::default(),
        };
        let root = py.import("sympy_bela.sympy")?;
        let symbol = root.getattr("Symbol")?;
        let args: Vec<Bound<'_, PyAny>> = args.try_iter()?.collect::<PyResult<_>>()?;
        for a in &args {
            if !a.is_instance(&symbol)? {
                return Err(PyValueError::new_err("The arguments must be Symbols."));
            }
        }
        // Rename the arguments to fresh `x0, x1, ...` names.
        let kw = PyDict::new(py);
        kw.set_item("exclude", expr.getattr("free_symbols")?)?;
        let syms = py
            .import("sympy_bela.utilities.iterables")?
            .getattr("numbered_symbols")?
            .call((), Some(&kw))?;
        let mapping = PyDict::new(py);
        let mut names = Vec::new();
        for a in &args {
            let s = syms.call_method0("__next__")?;
            names.push(s.str()?.to_str()?.to_owned());
            mapping.set_item(a, s)?;
        }
        let expr = expr.call_method1("xreplace", (mapping,))?;
        me.dict_str = me.make_dict_str();
        me.dict_fun = me.make_dict_fun();
        let exprstr: Vec<char> = (crate::host().source_str)(&expr)?.chars().collect();
        let newexpr = me.translate(&str2tree(&exprstr));

        let ns = PyDict::new(py);
        ns.update(sympy_atoms_namespace(&expr)?.as_mapping())?;
        sympy_expression_namespace(&expr, &ns)?;
        ns.set_item("sqrt", root.getattr("sqrt")?)?;
        let ops = py.import("operator")?;
        ns.set_item("Eq", ops.getattr("eq")?)?;
        ns.set_item("Ne", ops.getattr("ne")?)?;
        if use_python_math {
            ns.set_item("math", py.import("math")?)?;
        }
        if use_python_cmath {
            ns.set_item("cmath", py.import("cmath")?)?;
        }
        if use_np {
            match py.import("numpy") {
                Ok(np) => ns.set_item("np", np)?,
                Err(e) if e.is_instance_of::<PyImportError>(py) => {
                    return Err(PyImportError::new_err(
                        "experimental_lambdify failed to import numpy.",
                    ));
                }
                Err(e) => return Err(e),
            }
        }
        if use_interval {
            ns.set_item("imath", py.import("sympy_bela.plotting.intervalmath")?)?;
            ns.set_item("math", py.import("math")?)?;
        }
        if print_lambda {
            py.import("builtins")?
                .getattr("print")?
                .call1((&newexpr,))?;
        }
        me.eval_str = format!("lambda {} : ( {} )", names.join(", "), newexpr);
        let code = std::ffi::CString::new(format!("MYNEWLAMBDA = {}", me.eval_str))?;
        py.run(&code, Some(&ns), None)?;
        me.lambda_func = ns
            .get_item("MYNEWLAMBDA")?
            .expect("compiled lambda")
            .unbind();
        Ok(me)
    }

    #[pyo3(signature = (*args, **kwargs))]
    fn __call__<'py>(
        &self,
        py: Python<'py>,
        args: &Bound<'py, PyTuple>,
        kwargs: Option<&Bound<'py, PyDict>>,
    ) -> PyResult<Bound<'py, PyAny>> {
        self.lambda_func.bind(py).call(args, kwargs)
    }

    #[getter(dict_str)]
    fn dict_str_attr<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        table_to_py(py, &self.dict_str)
    }

    #[getter(dict_fun)]
    fn dict_fun_attr<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        table_to_py(py, &self.dict_fun)
    }

    fn get_dict_str<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        table_to_py(py, &self.make_dict_str())
    }

    fn get_dict_fun<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        table_to_py(py, &self.make_dict_fun())
    }

    fn str2tree<'py>(&self, exprstr: &Bound<'py, PyString>) -> PyResult<Bound<'py, PyAny>> {
        let s: Vec<char> = exprstr.to_str()?.chars().collect();
        tree_to_py(exprstr.py(), &str2tree(&s))
    }

    #[classmethod]
    fn tree2str(_cls: &Bound<'_, PyType>, tree: &Bound<'_, PyAny>) -> PyResult<String> {
        Ok(tree2str(&tree_from_py(tree)?))
    }

    fn tree2str_translate(&mut self, tree: &Bound<'_, PyAny>) -> PyResult<String> {
        let t = tree_from_py(tree)?;
        Ok(self.translate(&t))
    }

    fn translate_str(&self, estr: &str) -> String {
        self.translate_str_(estr)
    }

    fn translate_func(&mut self, func_name: &str, argtree: &Bound<'_, PyAny>) -> PyResult<String> {
        let t = tree_from_py(argtree)?;
        Ok(self.translate_func_(func_name, &t))
    }

    #[classmethod]
    fn sympy_expression_namespace<'py>(
        _cls: &Bound<'py, PyType>,
        expr: &Bound<'py, PyAny>,
    ) -> PyResult<Bound<'py, PyDict>> {
        let d = PyDict::new(expr.py());
        sympy_expression_namespace(expr, &d)?;
        Ok(d)
    }

    #[staticmethod]
    #[pyo3(name = "sympy_atoms_namespace")]
    fn atoms_namespace<'py>(expr: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyDict>> {
        sympy_atoms_namespace(expr)
    }

    #[classattr]
    fn builtin_functions_different(py: Python<'_>) -> PyResult<Py<PyDict>> {
        Ok(pairs_dict(py, BUILTIN_FUNCTIONS_DIFFERENT)?.unbind())
    }
    #[classattr]
    fn builtin_not_functions(py: Python<'_>) -> PyResult<Py<PyDict>> {
        Ok(pairs_dict(py, BUILTIN_NOT_FUNCTIONS)?.unbind())
    }
    #[classattr]
    fn numpy_functions_same() -> Vec<&'static str> {
        NUMPY_FUNCTIONS_SAME.to_vec()
    }
    #[classattr]
    fn numpy_functions_different(py: Python<'_>) -> PyResult<Py<PyDict>> {
        Ok(pairs_dict(py, NUMPY_FUNCTIONS_DIFFERENT)?.unbind())
    }
    #[classattr]
    fn numpy_not_functions(py: Python<'_>) -> PyResult<Py<PyDict>> {
        Ok(pairs_dict(py, NUMPY_NOT_FUNCTIONS)?.unbind())
    }
    #[classattr]
    fn math_functions_same() -> Vec<&'static str> {
        MATH_FUNCTIONS_SAME.to_vec()
    }
    #[classattr]
    fn math_functions_different(py: Python<'_>) -> PyResult<Py<PyDict>> {
        Ok(pairs_dict(py, MATH_FUNCTIONS_DIFFERENT)?.unbind())
    }
    #[classattr]
    fn math_not_functions(py: Python<'_>) -> PyResult<Py<PyDict>> {
        Ok(pairs_dict(py, MATH_NOT_FUNCTIONS)?.unbind())
    }
    #[classattr]
    fn cmath_functions_same() -> Vec<&'static str> {
        CMATH_FUNCTIONS_SAME.to_vec()
    }
    #[classattr]
    fn cmath_functions_different(py: Python<'_>) -> PyResult<Py<PyDict>> {
        Ok(pairs_dict(py, CMATH_FUNCTIONS_DIFFERENT)?.unbind())
    }
    #[classattr]
    fn cmath_not_functions(py: Python<'_>) -> PyResult<Py<PyDict>> {
        Ok(pairs_dict(py, CMATH_NOT_FUNCTIONS)?.unbind())
    }
    #[classattr]
    fn interval_not_functions(py: Python<'_>) -> PyResult<Py<PyDict>> {
        Ok(pairs_dict(py, INTERVAL_NOT_FUNCTIONS)?.unbind())
    }
    #[classattr]
    fn interval_functions_same() -> Vec<&'static str> {
        INTERVAL_FUNCTIONS_SAME.to_vec()
    }
    #[classattr]
    fn interval_functions_different(py: Python<'_>) -> PyResult<Py<PyDict>> {
        Ok(pairs_dict(py, INTERVAL_FUNCTIONS_DIFFERENT)?.unbind())
    }
}

// `experimental_lambdify(*args, **kwargs)`: a `Lambdifier`.
#[doc = ""]
#[pyfunction(signature = (*args, **kwargs))]
fn experimental_lambdify<'py>(
    args: &Bound<'py, PyTuple>,
    kwargs: Option<&Bound<'py, PyDict>>,
) -> PyResult<Bound<'py, PyAny>> {
    args.py().get_type::<Lambdifier>().call(args, kwargs)
}

pub(crate) fn fill(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<Lambdifier>()?;
    m.add_function(wrap_pyfunction!(experimental_lambdify, m)?)?;
    Ok(())
}
