//! `sympy.core.sympify`: converting Python values to expressions.
//!
//! The converter registries are Python dicts held here: `converter` (the
//! user's, `converter[MyType] = f`, consulted first) and
//! `_sympy_converter` (bela's own, filled at import with the builtin
//! types and, the first time one of their numbers is seen, with mpmath's,
//! gmpy2's and python-flint's). Both are looked up along the MRO of the
//! value's class. Strings are parsed by `sympy_bela.parsing.sympy_parser`.

use crate::attr::AttrExt as _;
use bela_core::Expr;
use pyo3::IntoPyObjectExt;
use pyo3::exceptions::PyTypeError;
use pyo3::intern;
use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::types::{PyBool, PyComplex, PyDict, PyFloat, PyInt, PyList, PyString, PyTuple, PyType};

use super::core_attr;
use crate::{PyExpr, evaluating};

pub(crate) mod converters;
pub(crate) mod function_class;
mod numpy;
pub(crate) mod parse;
pub(crate) mod raw_object;

use converters::*;
use numpy::*;
use parse::*;

pub(crate) static CONVERTER: PyOnceLock<Py<PyDict>> = PyOnceLock::new();

pub(crate) static SYMPY_CONVERTER: PyOnceLock<Py<PyDict>> = PyOnceLock::new();

/// Our converter of `int` and `float`, which `sympify` runs inline.
pub(crate) static NUMBER_CONVERTER: PyOnceLock<Py<PyAny>> = PyOnceLock::new();

/// `converter`, the user's conversions.
pub(crate) fn converter(py: Python<'_>) -> &Bound<'_, PyDict> {
    CONVERTER
        .get_or_init(py, || PyDict::new(py).unbind())
        .bind(py)
}

/// `_sympy_converter`, bela's own conversions.
pub(crate) fn sympy_converter(py: Python<'_>) -> &Bound<'_, PyDict> {
    SYMPY_CONVERTER
        .get_or_init(py, || PyDict::new(py).unbind())
        .bind(py)
}

/// A `SympifyError(expr, base_exc)`.
pub(crate) fn sympify_error<'py, T: IntoPyObject<'py>>(
    py: Python<'py>,
    expr: T,
    base_exc: Option<Bound<'py, PyAny>>,
) -> PyErr {
    static CLS: PyOnceLock<Py<PyAny>> = PyOnceLock::new();
    let made = core_attr(py, &CLS, "sympify", "SympifyError").and_then(|cls| {
        let expr = expr.into_bound_py_any(py)?;
        cls.call1((expr, base_exc))
    });
    match made {
        Ok(e) => PyErr::from_value(e),
        Err(e) => e,
    }
}

/// The options of `sympify` passed on to recursive calls.
#[derive(Clone)]
pub(crate) struct Options<'py> {
    pub(crate) locals: Option<Bound<'py, PyAny>>,
    pub(crate) convert_xor: bool,
    pub(crate) strict: bool,
    pub(crate) rational: bool,
    pub(crate) evaluate: Option<bool>,
}

impl<'py> Options<'py> {
    pub(crate) fn new(strict: bool) -> Self {
        Options {
            locals: None,
            convert_xor: true,
            strict,
            rational: false,
            evaluate: None,
        }
    }
}

/// `sympify(a)`, with the default options.
pub(crate) fn sympify_value<'py>(a: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    convert_with(a, &Options::new(false))
}

/// `sympify(a, strict=True)`: for internal use, it converts only numbers,
/// expressions and objects with a conversion, not strings.
#[pyfunction]
#[pyo3(name = "_sympify")]
pub(crate) fn sympify_strict<'py>(a: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    convert_with(a, &Options::new(true))
}

/// `[_sympify(a) for a in args]`.
#[pyfunction]
pub(crate) fn _sympify_args<'py>(args: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyList>> {
    let out = PyList::empty(args.py());
    for a in args.try_iter()? {
        out.append(sympify_strict(&a?)?)?;
    }
    Ok(out)
}

pub(crate) fn convert_with<'py>(
    a: &Bound<'py, PyAny>,
    opts: &Options<'py>,
) -> PyResult<Bound<'py, PyAny>> {
    let _py = a.py();
    if a.is_none() && !opts.strict {
        return Ok(a.clone());
    }
    if a.cast::<PyExpr>().is_ok() {
        return Ok(a.clone());
    }
    if let Ok(e) = a.cast::<crate::bindings::expression::Expression>() {
        return e.get().dialect_view(a.py());
    }
    let cls = a.get_type();
    if let Some(conv) = registered(&cls)? {
        if is_inline(&conv) {
            return number(a);
        }
        let _level = crate::nesting::Level::enter(a.py())?;
        return conv.call1((a,));
    }
    convert_other(a, &cls, opts)
}

/// The conversion registered for `cls`: the user's, else bela's own.
fn registered<'py>(cls: &Bound<'py, PyType>) -> PyResult<Option<Bound<'py, PyAny>>> {
    let py = cls.py();
    let user = converter(py);
    Ok(
        match (!user.is_empty())
            .then(|| user.get_item(cls))
            .transpose()?
            .flatten()
        {
            Some(c) => Some(c),
            None => sympy_converter(py).get_item(cls)?,
        },
    )
}

/// Whether `conv` is our converter of `int` and `float`, run inline.
fn is_inline(conv: &Bound<'_, PyAny>) -> bool {
    NUMBER_CONVERTER
        .get(conv.py())
        .is_some_and(|ours| conv.is(ours.bind(conv.py())))
}

/// An exact `int` or `float` as `_sympify` converts it, when the conversion
/// is our inline one (no user converter), without its Python wrapper.
pub(crate) fn inline_number(a: &Bound<'_, PyAny>) -> PyResult<Option<Expr>> {
    if !(a.is_exact_instance_of::<pyo3::types::PyFloat>()
        || a.is_exact_instance_of::<pyo3::types::PyInt>())
    {
        return Ok(None);
    }
    match registered(&a.get_type())? {
        Some(conv) if is_inline(&conv) => crate::convert(a),
        _ => Ok(None),
    }
}

/// The value of an exact `float` that [`inline_number`] would convert,
/// without building its `Float`.
pub(crate) fn inline_float(a: &Bound<'_, PyAny>) -> PyResult<Option<f64>> {
    let Ok(f) = a.cast_exact::<pyo3::types::PyFloat>() else {
        return Ok(None);
    };
    match registered(&a.get_type())? {
        Some(conv) if is_inline(&conv) => Ok(Some(f.value())),
        _ => Ok(None),
    }
}

/// `sympify(a)` as an expression, `crate::core::sympify::sympify_expr(a)`, without
/// first wrapping a number that `sympify` converts inline.
pub(crate) fn sympify_expr(a: &Bound<'_, PyAny>) -> PyResult<Expr> {
    if let Ok(e) = a.cast::<PyExpr>() {
        return Ok(crate::operand(e));
    }
    if let Some(conv) = registered(&a.get_type())?
        && is_inline(&conv)
        && let Some(e) = crate::convert(a)?
    {
        return Ok(e);
    }
    crate::require(&sympify_value(a)?)
}

/// `sympify` past the fast paths, in SymPy's order of checks.
pub(crate) fn convert_other<'py>(
    a: &Bound<'py, PyAny>,
    cls: &Bound<'py, PyType>,
    opts: &Options<'py>,
) -> PyResult<Bound<'py, PyAny>> {
    let py = a.py();
    let module = type_module(cls)?;
    if (module == "sympy" || module.starts_with("sympy."))
        && (crate::attr::getattr_opt(a, intern!(py, "__sympy__"))?
            .is_some_and(|v| v.is(PyBool::new(py, true)))
            || crate::attr::getattr_opt(a, intern!(py, "is_Matrix"))?
                .is_some_and(|v| v.is(PyBool::new(py, true)))
            || (crate::attr::hasattr(a, intern!(py, "numerator"))?
                && crate::attr::hasattr(a, intern!(py, "denominator"))?))
    {
        // A real SymPy expression/matrix or exact rational scalar, not an arbitrary object
        // defined in a sympy.* module (including upstream test fixtures).
        let a = py
            .import("sympy_bela._sympy")?
            .call_method1("from_sympy", (a,))?;
        let is_matrix = crate::attr::getattr_opt(&a, intern!(py, "is_Matrix"))?
            .map_or(Ok(false), |m| m.is_truthy())?;
        return if is_matrix {
            a.call_method0("as_immutable")
        } else {
            Ok(a)
        };
    }
    let is_sympy = crate::attr::getattr_opt(a, intern!(py, "__sympy__"))?;
    if let Some(flag) = &is_sympy
        && flag.is(PyBool::new(py, true))
    {
        return Ok(a.clone());
    }
    let is_expr_class = a
        .cast::<PyType>()
        .is_ok_and(|t| t.is_subclass_of::<PyExpr>().unwrap_or(false));
    if is_sympy.is_some_and(|f| !f.is_none()) || is_expr_class {
        // a class (sympify(sin)): allowed, but not when strict
        if opts.strict {
            return Err(sympify_error(py, a, None));
        }
        return Ok(a.clone());
    }
    static CANT: PyOnceLock<Py<PyAny>> = PyOnceLock::new();
    if a.is_instance(&core_attr(py, &CANT, "sympify", "CantSympify")?)? {
        return Err(sympify_error(py, a, None));
    }
    for _ in 0..2 {
        for superclass in cls.mro().iter() {
            let conv = match converter(py).get_item(&superclass)? {
                Some(c) => Some(c),
                None => sympy_converter(py).get_item(&superclass)?,
            };
            if let Some(conv) = conv {
                return conv.call1((a,));
            }
        }
        // mpmath, gmpy2 and python-flint numbers: their converters are
        // registered the first time one is seen
        if !register_lazy_converters(cls)? {
            break;
        }
    }
    if a.is_none() {
        return Err(sympify_error(py, a, None));
    }
    let evaluate = opts.evaluate.unwrap_or_else(evaluating);
    let opts = Options {
        evaluate: Some(evaluate),
        ..opts.clone()
    };
    let numpy = is_numpy_instance(a)?;
    if numpy
        && py
            .import("numpy")?
            .call_method1("isscalar", (a,))?
            .is_truthy()?
    {
        return convert_numpy_types(a, &opts);
    }
    if crate::attr::getattr_opt(a, intern!(py, "_sympy_"))?.is_some_and(|f| !f.is_none()) {
        return a.call_method0("_sympy_");
    }
    if !opts.strict {
        // NumPy arrays and the like, before the float/int fallbacks (which
        // would take a size-one array's element)
        if let Some(flat) =
            crate::attr::getattr_opt(a, intern!(py, "flat"))?.filter(|f| !f.is_none())
            && crate::attr::getattr_opt(a, intern!(py, "shape"))?.is_some_and(|s| !s.is_none())
        {
            let shape = a.getattr("shape")?;
            return missing(py, "ImmutableDenseNDimArray")?.call1((flat, shape));
        }
    }
    if !a.is_instance_of::<PyString>() {
        if numpy {
            let np = py.import("numpy")?;
            if a.is_instance(&np.getattr("ndarray")?)? && a.getattr("ndim")?.eq(0)? {
                // a zero-dimensional array: its element
                match convert_with(&a.call_method0("item")?, &opts) {
                    Ok(v) => return Ok(v),
                    Err(e) if is_sympify_error(py, &e)? => {}
                    Err(e) => return Err(e),
                }
            }
        } else if crate::attr::hasattr(a, intern!(py, "__float__"))? {
            return sympify_value(&py.get_type::<PyFloat>().call1((a,))?);
        } else if crate::attr::hasattr(a, intern!(py, "__int__"))? {
            return sympify_value(&py.get_type::<PyInt>().call1((a,))?);
        }
    }
    if opts.strict {
        return Err(sympify_error(py, a, None));
    }
    if iterable(a)? {
        let _level = crate::nesting::Level::enter(py)?;
        let elems = Options {
            strict: false,
            ..opts.clone()
        };
        let rebuilt = (|| {
            let items = PyList::empty(py);
            for x in a.try_iter()? {
                items.append(convert_with(&x?, &elems)?)?;
            }
            cls.call1((items,))
        })();
        match rebuilt {
            Ok(v) => return Ok(v),
            // not every iterable can be rebuilt from a list
            Err(e) if e.is_instance_of::<PyTypeError>(py) => {}
            Err(e) => return Err(e),
        }
    }
    let Ok(s) = a.cast::<PyString>() else {
        let msg = format!("cannot sympify object of type {}", cls.repr()?);
        return Err(sympify_error(py, msg, None));
    };
    parse(s, &opts)
}

pub(crate) fn is_sympify_error(py: Python<'_>, e: &PyErr) -> PyResult<bool> {
    static CLS: PyOnceLock<Py<PyAny>> = PyOnceLock::new();
    Ok(e.is_instance(py, &core_attr(py, &CLS, "sympify", "SympifyError")?))
}

/// The module defining a class (`""` if it has none): its `__module__`,
/// except for a bela class renamed after SymPy's, bela's own.
pub(crate) fn type_module(cls: &Bound<'_, PyType>) -> PyResult<String> {
    crate::naming::module_of(cls.as_any())
}

/// `other` made an expression for `expr == other`, as SymPy's
/// `Basic._do_eq_sympify`: by a user converter or a `_sympy_` method (not
/// bela's own, which converts to SymPy). None if neither applies.
#[pyfunction]
pub(crate) fn _do_eq_sympify<'py>(
    other: &Bound<'py, PyAny>,
) -> PyResult<Option<Bound<'py, PyAny>>> {
    let py = other.py();
    for superclass in other.get_type().mro().iter() {
        if let Some(conv) = converter(py).get_item(&superclass)? {
            return conv.call1((other,)).map(Some);
        }
    }
    if other.has_attr("_sympy_")?
        && !other.is_instance_of::<PyType>()
        && !type_module(&other.get_type())?.starts_with("sympy_bela")
    {
        return other.call_method0("_sympy_").map(Some);
    }
    Ok(None)
}

/// SymPy's `iterable`: `iter(i)` works and `i` isn't a `str` or `dict`.
#[pyfunction]
#[pyo3(name = "_iterable")]
pub(crate) fn iterable(i: &Bound<'_, PyAny>) -> PyResult<bool> {
    if i.is_instance_of::<PyString>() || i.is_instance_of::<PyDict>() {
        return Ok(false);
    }
    match i.try_iter() {
        Ok(_) => Ok(true),
        Err(e) if e.is_instance_of::<PyTypeError>(i.py()) => Ok(false),
        Err(e) => Err(e),
    }
}

/// The bela class `name`, or, if it isn't ported yet, a stand-in raising
/// `_NotSupported`.
#[pyfunction]
#[pyo3(name = "_missing")]
pub(crate) fn missing_py<'py>(py: Python<'py>, name: &str) -> PyResult<Bound<'py, PyAny>> {
    missing(py, name)
}

pub(crate) fn missing<'py>(py: Python<'py>, name: &str) -> PyResult<Bound<'py, PyAny>> {
    let core = py.import("sympy_bela.core")?;
    if let Some(cls) = core.dict().get_item(name)?.filter(|c| !c.is_none()) {
        return Ok(cls);
    }
    if let Some(cls) = py
        .import("sympy_bela.sympy")?
        .get_attr_opt(name)?
        .filter(|c| !c.is_none())
    {
        return Ok(cls);
    }
    let msg = format!("bela has no {name} yet");
    let unsupported = pyo3::types::PyCFunction::new_closure(
        py,
        None,
        None,
        move |args: &Bound<'_, PyTuple>, _kwargs: Option<&Bound<'_, PyDict>>| -> PyResult<()> {
            static CLS: PyOnceLock<Py<PyAny>> = PyOnceLock::new();
            let py = args.py();
            let cls = core_attr(py, &CLS, "sympify", "_NotSupported")?;
            Err(PyErr::from_value(cls.call1((msg.as_str(),))?))
        },
    )?;
    Ok(unsupported.into_any())
}

/// The expression of a native node, if `a` is one.
pub(crate) fn as_expr(a: &Bound<'_, PyAny>) -> Option<Expr> {
    if let Ok(e) = a.cast::<PyExpr>() {
        Some(crate::operand(e))
    } else {
        a.cast::<crate::bindings::expression::Expression>()
            .ok()
            .map(|e| e.get().node(a.py()).clone())
    }
}

/// `str(SympifyError(expr, base_exc))`.
#[pyfunction]
pub(crate) fn _sympify_error_str(e: &Bound<'_, PyAny>) -> PyResult<String> {
    let expr = e.getattr("expr")?;
    let base = e.getattr("base_exc")?;
    if base.is_none() {
        return Ok(format!("SympifyError: {}", expr.repr()?));
    }
    Ok(format!(
        "Sympify of expression '{}' failed, because of exception being raised:\n{}: {}",
        expr.str()?,
        base.get_type().name()?,
        base.str()?
    ))
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    let py = m.py();
    m.add("converter", converter(py))?;
    m.add("_external_converter", converter(py))?;
    m.add("_sympy_converter", sympy_converter(py))?;
    // `sympify` is the shared native operation (`bela_native::ops::core`).
    crate::native::add_functions(m, &["sympify"])?;
    m.add_function(wrap_pyfunction!(sympify_strict, m)?)?;
    m.add("_sympify_strict", m.getattr("_sympify")?)?;
    m.add_function(wrap_pyfunction!(_sympify_args, m)?)?;
    m.add_function(wrap_pyfunction!(_do_eq_sympify, m)?)?;
    m.add_function(wrap_pyfunction!(iterable, m)?)?;
    m.add_function(wrap_pyfunction!(missing_py, m)?)?;
    m.add_function(wrap_pyfunction!(is_numpy_instance, m)?)?;
    m.add_function(wrap_pyfunction!(_from_mpmath, m)?)?;
    crate::native::add_functions(m, &["kernS"])?;
    m.add_function(wrap_pyfunction!(_sympify_error_str, m)?)?;
    for f in [
        wrap_pyfunction!(_sympify_number, m)?,
        wrap_pyfunction!(_sympify_complex, m)?,
        wrap_pyfunction!(_sympify_bool, m)?,
        wrap_pyfunction!(_sympify_fraction, m)?,
        wrap_pyfunction!(_sympify_fmpq, m)?,
        wrap_pyfunction!(_sympify_int_like, m)?,
        wrap_pyfunction!(_sympify_decimal, m)?,
        wrap_pyfunction!(_sympify_tuple, m)?,
        wrap_pyfunction!(_sympify_dict, m)?,
        wrap_pyfunction!(_sympify_set, m)?,
        wrap_pyfunction!(_sympify_range, m)?,
        wrap_pyfunction!(_sympify_mpmath, m)?,
    ] {
        m.add_function(f)?;
    }
    let ours = sympy_converter(py);
    let builtins = py.import("builtins")?;
    let number = m.getattr("_sympify_number")?;
    let _ = NUMBER_CONVERTER.set(py, number.clone().unbind());
    ours.set_item(py.get_type::<PyInt>(), &number)?;
    ours.set_item(py.get_type::<PyFloat>(), &number)?;
    ours.set_item(py.get_type::<PyBool>(), m.getattr("_sympify_bool")?)?;
    ours.set_item(py.get_type::<PyComplex>(), m.getattr("_sympify_complex")?)?;
    ours.set_item(
        py.import("fractions")?.getattr("Fraction")?,
        m.getattr("_sympify_fraction")?,
    )?;
    ours.set_item(
        py.import("decimal")?.getattr("Decimal")?,
        m.getattr("_sympify_decimal")?,
    )?;
    ours.set_item(py.get_type::<PyTuple>(), m.getattr("_sympify_tuple")?)?;
    ours.set_item(py.get_type::<PyDict>(), m.getattr("_sympify_dict")?)?;
    ours.set_item(builtins.getattr("set")?, m.getattr("_sympify_set")?)?;
    ours.set_item(builtins.getattr("frozenset")?, m.getattr("_sympify_set")?)?;
    ours.set_item(builtins.getattr("range")?, m.getattr("_sympify_range")?)?;
    Ok(())
}
