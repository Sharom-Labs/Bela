//! `Expr`'s Python operators that SymPy defines in Python: the
//! comparisons (which build relationals), `%`, `//`, `divmod`, `pow(b, e,
//! m)`, `math.trunc` and `format`.

use pyo3::prelude::*;

use crate::core::classes;
use crate::core::numbers::is_sympify_error;
use crate::core::sympify::sympify_strict;

/// `other` as the other operand of an operator: a sympified expression,
/// or None (the operator then returns NotImplemented).
fn operand<'py>(other: &Bound<'py, PyAny>) -> PyResult<Option<Bound<'py, PyAny>>> {
    let py = other.py();
    let o = match sympify_strict(other) {
        Ok(o) => o,
        Err(e) if is_sympify_error(py, &e)? => return Ok(None),
        Err(e) => Err(e)?,
    };
    Ok(o.is_instance(&classes::expr(py)?)?.then_some(o))
}

/// `e <op> other` for a comparison (`op` is `<`, `<=`, `>` or `>=`): the
/// relational, or NotImplemented.
#[pyfunction]
fn compare<'py>(
    e: &Bound<'py, PyAny>,
    other: &Bound<'py, PyAny>,
    op: &str,
) -> PyResult<Bound<'py, PyAny>> {
    let py = e.py();
    let number = e
        .cast::<crate::PyExpr>()
        .is_ok_and(|p| p.get().inner.as_number().is_some());
    // A number against a Python float (`abs(err) < 1e-10`): compared by
    // value, without building the float's `Float` node.
    if number
        && let Some(b) = crate::core::sympify::inline_float(other)?
        && let Some(a) = crate::convert(e)?
        && let Some(result) =
            bela_native::ops::slim_co2_expr_ops::number_compare_f64(crate::ctx(), &a, b, op)
                .map_err(crate::err)?
    {
        return crate::core::numbers::obj(py, result);
    }
    // A number against a Python int or float (`abs(err) < 1e-10`): compared
    // without first wrapping the sympified float in a Python object.
    if number
        && let Some(b) = crate::core::sympify::inline_number(other)?
        && let Some(a) = crate::convert(e)?
        && let Some(result) =
            bela_native::ops::slim_co2_expr_ops::number_compare(crate::ctx(), &a, &b, op)
                .map_err(crate::err)?
    {
        return crate::core::numbers::obj(py, result);
    }
    let Some(other) = operand(other)? else {
        return Ok(py.NotImplemented().into_bound(py));
    };
    if number
        && let Some(a) = crate::convert(e)?
        && let Some(b) = crate::convert(&other)?
    {
        if let Some(result) =
            bela_native::ops::slim_co2_expr_ops::number_compare(crate::ctx(), &a, &b, op)
                .map_err(crate::err)?
        {
            return crate::core::numbers::obj(py, result);
        }
    }
    // `StrictLessThan(e, other)` (or its kin), as the class's `__new__`
    // (`inequality_new`) builds it, while the module's class is bela's.
    if let Some(name) = native_inequality(py, op)? {
        return crate::core::relational::logic(
            py,
            name,
            vec![e.clone(), other],
            crate::evaluating(),
        );
    }
    let (value, other) = (
        crate::native::convert::retained_value(e),
        crate::native::convert::retained_value(&other),
    );
    let result = crate::native::with_ctx(py, |c| {
        bela_native::ops::slim_co2_expr_ops::compare_value(c, &value, other, op)
    })?;
    crate::native::value_to_py(py, result, None)
}

/// The relational class `compare_value` constructs for `op` (`<`, `<=`,
/// `>` or `>=`), when `sympy.core.relational` still binds it to bela's
/// own class (whose `__new__` is `inequality_new`): its name.
fn native_inequality(py: Python<'_>, op: &str) -> PyResult<Option<&'static str>> {
    use pyo3::types::{PyDict, PyString};
    const NAMES: [&str; 4] = ["StrictLessThan", "LessThan", "StrictGreaterThan", "GreaterThan"];
    let i = match op {
        "<" => 0,
        "<=" => 1,
        ">" => 2,
        ">=" => 3,
        _ => return Ok(None),
    };
    type Classes = (Py<PyDict>, [Py<PyString>; 4], [Option<Py<PyAny>>; 4]);
    static NATIVE: pyo3::sync::PyOnceLock<Classes> = pyo3::sync::PyOnceLock::new();
    let (dict, keys, classes) = NATIVE.get_or_try_init(py, || -> PyResult<Classes> {
        let module = py.import(&*crate::naming::sympy_module_path("sympy.core.relational"))?;
        let dict = module.dict();
        let new = py
            .import("sympy_bela._sympy_bela.core.relational")?
            .getattr("inequality_new")?;
        let keys = NAMES.map(|n| PyString::intern(py, n).unbind());
        let mut classes = Vec::with_capacity(4);
        for key in &keys {
            let cls = match dict.get_item(key.bind(py))? {
                Some(cls) if cls.getattr("__new__")?.is(&new) => Some(cls.unbind()),
                _ => None,
            };
            classes.push(cls);
        }
        let classes: [Option<Py<PyAny>>; 4] = classes.try_into().expect("four classes");
        Ok((dict.unbind(), keys, classes))
    })?;
    let Some(native) = &classes[i] else {
        return Ok(None);
    };
    let current = dict.bind(py).get_item(keys[i].bind(py))?;
    Ok(current
        .is_some_and(|cls| cls.is(native.bind(py)))
        .then_some(NAMES[i]))
}

/// `e % other`, `e // other` or `divmod(e, other)` (`op` is `%`, `//` or
/// `divmod`; with `reflected`, `other` is the left operand): `Mod` and
/// `floor` of the quotient, or NotImplemented.
#[pyfunction]
fn binary<'py>(
    e: &Bound<'py, PyAny>,
    other: &Bound<'py, PyAny>,
    op: &str,
    reflected: bool,
) -> PyResult<Bound<'py, PyAny>> {
    let py = e.py();
    call(
        py,
        "_core_expr_binary",
        [
            e.clone(),
            other.clone(),
            op.into_pyobject(py)?.into_any(),
            reflected.into_pyobject(py)?.to_owned().into_any(),
        ],
    )
}

/// `pow(e, other, m)`, as `Expr.__pow__(other, mod)`: modular
/// exponentiation for integers, else `e**other % m`.
#[pyfunction]
#[pyo3(name = "_pow_mod")]
pub(crate) fn pow_mod<'py>(
    e: &Bound<'py, PyAny>,
    other: &Bound<'py, PyAny>,
    m: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    call(
        e.py(),
        "_core_expr_pow_mod",
        [e.clone(), other.clone(), m.clone()],
    )
}

/// `math.trunc(e)`.
#[pyfunction]
fn trunc<'py>(e: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    call(e.py(), "_core_expr_trunc", [e.clone()])
}

/// `format(e, spec)`: a number with a fixed-point spec is rounded first.
#[pyfunction]
fn format<'py>(e: &Bound<'py, PyAny>, spec: &str) -> PyResult<Bound<'py, PyAny>> {
    call(
        e.py(),
        "_core_expr_format",
        [e.clone(), spec.into_pyobject(e.py())?.into_any()],
    )
}

/// `Expr.__lt__` (and `__le__`, `__gt__`, `__ge__`): [`compare`], then,
/// only in code that links comparisons into a chain (`0 < x < 1`), the
/// chain protocol of `sympy_bela.core.expr._chains`. Called by `Base`'s
/// native comparison slot, so an ordinary comparison runs no Python frame.
pub(crate) fn ordering<'py>(
    e: &Bound<'py, PyAny>,
    other: &Bound<'py, PyAny>,
    op: &'static str,
) -> PyResult<Bound<'py, PyAny>> {
    use pyo3::types::{PyDict, PyTuple};
    let py = e.py();
    let result = compare(e, other, op)?;
    // The comparing frame: what `sys._getframe(1)` is in a Python method.
    // SAFETY: attached; the frame is borrowed from the thread state.
    let frame = unsafe { pyo3::ffi::PyEval_GetFrame() };
    if frame.is_null() {
        return Ok(result);
    }
    // SAFETY: a live frame object; `PyFrame_GetCode` returns a new reference.
    let (frame, code) = unsafe {
        (
            Bound::from_borrowed_ptr(py, frame.cast()),
            Bound::from_owned_ptr(py, pyo3::ffi::PyFrame_GetCode(frame).cast()),
        )
    };
    static CHAINS: pyo3::sync::PyOnceLock<(Py<PyDict>, Py<PyAny>)> =
        pyo3::sync::PyOnceLock::new();
    let (steps, comparison) = CHAINS.get_or_try_init(py, || -> PyResult<_> {
        let chains = py.import("sympy_bela.core.expr._chains")?;
        Ok((
            chains.getattr("_STEPS")?.cast_into::<PyDict>()?.unbind(),
            chains.getattr("comparison")?.unbind(),
        ))
    })?;
    // `_STEPS.get(id(code))`: no comparison chain in this code object.
    if let Some(entry) = steps.bind(py).get_item(code.as_ptr() as usize)?
        && let Ok(entry) = entry.cast::<PyTuple>()
        && entry.len() == 2
        && entry.get_item(0)?.is(&code)
        && !entry.get_item(1)?.is_truthy()?
    {
        return Ok(result);
    }
    comparison.bind(py).call1((result, e, op, other, frame))
}

/// A method definition shared with CPython.
struct MethodDef(pyo3::ffi::PyMethodDef);

// SAFETY: only static strings and code pointers, never Python objects;
// CPython only reads the definitions.
unsafe impl Sync for MethodDef {}

/// `Expr.__abs__`: `Abs(self)` (see `apply`), as a FASTCALL method body.
///
/// # Safety
/// CPython's FASTCALL convention: `slf` is a live borrowed reference.
unsafe fn abs_body(
    py: Python<'_>,
    slf: *mut pyo3::ffi::PyObject,
    _args: *const *mut pyo3::ffi::PyObject,
    nargs: pyo3::ffi::Py_ssize_t,
    kwnames: *mut pyo3::ffi::PyObject,
) -> PyResult<*mut pyo3::ffi::PyObject> {
    if nargs != 0 || !kwnames.is_null() {
        return Err(pyo3::exceptions::PyTypeError::new_err(
            "__abs__() takes no arguments",
        ));
    }
    // SAFETY: the caller's contract.
    let e = unsafe { Bound::from_borrowed_ptr(py, slf) };
    super::apply("Abs", &e)?
        .into_pyobject(py)
        .map(Bound::into_ptr)
}

static ABS_DEF: MethodDef = MethodDef(pyo3::ffi::PyMethodDef {
    ml_name: c"__abs__".as_ptr(),
    ml_meth: pyo3::ffi::PyMethodDefPointer {
        PyCFunctionFastWithKeywords: pyo3::get_trampoline_function!(
            fastcall_cfunction_with_keywords,
            abs_body
        ),
    },
    ml_flags: pyo3::ffi::METH_FASTCALL | pyo3::ffi::METH_KEYWORDS,
    ml_doc: std::ptr::null(),
});

/// `Expr.__abs__`: a native method descriptor (see [`abs_body`]).
#[pyfunction]
fn _abs_method(py: Python<'_>) -> PyResult<Bound<'_, PyAny>> {
    // SAFETY: stable-ABI API; the definition is static, matching its
    // FASTCALL ABI, and `object` accepts every receiver.
    unsafe {
        Bound::from_owned_ptr_or_err(
            py,
            pyo3::ffi::PyDescr_NewMethod(
                py.get_type::<pyo3::types::PyAny>().as_ptr().cast(),
                std::ptr::addr_of!(ABS_DEF.0).cast_mut(),
            ),
        )
    }
}

pub(super) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(compare, m)?)?;
    m.add_function(wrap_pyfunction!(_abs_method, m)?)?;
    m.add_function(wrap_pyfunction!(binary, m)?)?;
    m.add_function(wrap_pyfunction!(pow_mod, m)?)?;
    m.add_function(wrap_pyfunction!(trunc, m)?)?;
    m.add_function(wrap_pyfunction!(format, m)?)?;
    Ok(())
}

fn call<'py>(
    py: Python<'py>,
    name: &str,
    args: impl IntoIterator<Item = Bound<'py, PyAny>>,
) -> PyResult<Bound<'py, PyAny>> {
    crate::native::slim_co2::operation(py, name, args, None)
}
