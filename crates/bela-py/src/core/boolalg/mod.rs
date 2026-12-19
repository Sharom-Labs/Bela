//! `sympy.logic.boolalg`'s classes, which are core in bela: the
//! operators of `Boolean` (`&`, `|`, `~`, `^`, `>>`, `<<`), the
//! constructors of `And`, `Or`, `Not`, `Xor`, `Implies`, `ITE` and
//! `Equivalent`, and the module functions (normal forms, `SOPform`,
//! `truth_table`, ...).
//!
//! Each function takes the class or the instance first, as the method it
//! implements; `python/sympy_bela/core/_boolalg.py` binds them to the classes.

use pyo3::exceptions::{PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyTuple, PyType};

use super::classes;
use super::relational::{BOOLEAN_RELATIONAL, logic};
use super::sympify::{is_sympify_error, sympify_strict, sympify_value};

mod binary;

/// `other` as the operand of a Boolean operator: `sympify(other,
/// strict=True)` if that is a Boolean, else None (`NotImplemented`).
fn operand<'py>(other: &Bound<'py, PyAny>) -> PyResult<Option<Bound<'py, PyAny>>> {
    let py = other.py();
    let o = match sympify_strict(other) {
        Ok(o) => o,
        Err(e) if is_sympify_error(py, &e)? => return Ok(None),
        Err(e) => return Err(e),
    };
    Ok(o.is_instance(&classes::boolean(py)?)?.then_some(o))
}

/// A binary Boolean operator: `name(a, b)` (with `swap`, `name(b, a)`),
/// or `NotImplemented` for an operand that isn't a Boolean.
fn binary<'py>(
    e: &Bound<'py, PyAny>,
    other: &Bound<'py, PyAny>,
    name: &str,
    swap: bool,
) -> PyResult<Bound<'py, PyAny>> {
    let py = e.py();
    let Some(o) = operand(other)? else {
        return Ok(py.NotImplemented().into_bound(py));
    };
    let args = if swap {
        vec![o, e.clone()]
    } else {
        vec![e.clone(), o]
    };
    logic(py, name, args, true)
}

/// `a & b`.
#[pyfunction]
fn boolean_and<'py>(
    e: &Bound<'py, PyAny>,
    other: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    binary(e, other, "And", false)
}

/// `a | b`.
#[pyfunction]
fn boolean_or<'py>(
    e: &Bound<'py, PyAny>,
    other: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    binary(e, other, "Or", false)
}

/// `a ^ b`.
#[pyfunction]
fn boolean_xor<'py>(
    e: &Bound<'py, PyAny>,
    other: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    binary(e, other, "Xor", false)
}

/// `a >> b`: `Implies(a, b)`.
#[pyfunction]
fn boolean_rshift<'py>(
    e: &Bound<'py, PyAny>,
    other: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    binary(e, other, "Implies", false)
}

/// `a << b`: `Implies(b, a)`.
#[pyfunction]
fn boolean_lshift<'py>(
    e: &Bound<'py, PyAny>,
    other: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    binary(e, other, "Implies", true)
}

/// `~a`: `Not(a)`.
#[pyfunction]
fn boolean_invert<'py>(e: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    logic(e.py(), "Not", vec![e.clone()], true)
}

/// Arithmetic on `true` or `false`.
#[pyfunction]
#[pyo3(signature = (*_args))]
fn atom_noop(_args: &Bound<'_, PyTuple>) -> PyResult<()> {
    Err(PyTypeError::new_err(
        "BooleanAtom not allowed in this context.",
    ))
}

/// `true < x` and the other orderings.
#[pyfunction]
#[pyo3(signature = (*_args))]
fn atom_compare(_args: &Bound<'_, PyTuple>) -> PyResult<()> {
    Err(PyTypeError::new_err(BOOLEAN_RELATIONAL))
}

/// Match an inherited lattice by registered class identity, not spelling.
pub(crate) fn lattice_kind(cls: &Bound<'_, PyType>) -> Option<(bela_core::Compound, bool)> {
    for base in cls.mro().iter() {
        for (name, kind) in [
            ("And", bela_core::Compound::And),
            ("Or", bela_core::Compound::Or),
        ] {
            if crate::wrappers::registered_class(cls.py(), name).is_some_and(|ty| ty.is(&base)) {
                return Some((kind, base.is(cls)));
            }
        }
    }
    None
}

/// `BooleanFunction.__new__(cls, *args, evaluate=None)`: forward the
/// explicit flag or global evaluation setting to the native constructor.
#[pyfunction]
#[pyo3(signature = (cls, *args, evaluate=None, **_options))]
fn function_new<'py>(
    cls: &Bound<'py, PyType>,
    args: &Bound<'py, PyTuple>,
    evaluate: Option<&Bound<'py, PyAny>>,
    _options: Option<&Bound<'py, PyDict>>,
) -> PyResult<Bound<'py, PyAny>> {
    let py = cls.py();
    // A class bela doesn't build natively (`BooleanFunction` itself, a
    // user's subclass): SymPy's `Application.__new__`.
    let lattice = lattice_kind(cls);
    let name = cls.name()?;
    let name = match lattice {
        Some((bela_core::Compound::And, _)) => "And".into(),
        Some((bela_core::Compound::Or, _)) => "Or".into(),
        _ => name.to_cow()?,
    };
    if !crate::is_logic_class(&name) {
        return crate::core::function::application_new(cls, args, evaluate, None, _options);
    }
    match &*name {
        "Implies" if args.len() != 2 => {
            let shown = PyTuple::new(
                py,
                args.iter()
                    .map(|a| sympify_value(&a))
                    .collect::<PyResult<Vec<_>>>()?,
            )?;
            return Err(PyValueError::new_err(format!(
                "{} operand(s) used for an Implies (pairs are required): {}",
                args.len(),
                shown.str()?
            )));
        }
        "ITE" if args.len() != 3 => {
            return Err(PyValueError::new_err("expecting exactly 3 args"));
        }
        _ => {}
    }
    let items = args
        .iter()
        .map(|a| sympify_value(&a))
        .collect::<PyResult<Vec<_>>>()?;
    let always = cls
        .getattr(pyo3::intern!(py, "_always_evaluate"))?
        .is_truthy()?;
    let evaluate = always || super::evaluate_arg(evaluate)?;
    let result = logic(py, &name, items, evaluate)?;
    if let Some((_, false)) = lattice
        && crate::wrappers::registered_class(py, &name)
            .is_some_and(|base| result.get_type().is(&base))
    {
        let args = result.getattr("args")?;
        return super::basic::basic_new_from(cls, args.cast::<PyTuple>()?);
    }
    Ok(result)
}

/// `Xor.__new__(cls, *args, remove_true=True)`: evaluation opt-out precedes
/// even the specialized `remove_true=False` constructor.
#[pyfunction]
#[pyo3(signature = (_cls, *args, evaluate=None, remove_true=true, **_options))]
fn xor_new<'py>(
    _cls: &Bound<'py, PyType>,
    args: &Bound<'py, PyTuple>,
    evaluate: Option<&Bound<'py, PyAny>>,
    remove_true: bool,
    _options: Option<&Bound<'py, PyDict>>,
) -> PyResult<Bound<'py, PyAny>> {
    let py = args.py();
    let items = args
        .iter()
        .map(|a| sympify_value(&a))
        .collect::<PyResult<Vec<_>>>()?;
    if !super::evaluate_arg(evaluate)? {
        return logic(py, "Xor", items, false);
    }
    if !remove_true {
        let items = pyo3::types::PyList::new(py, items)?;
        return crate::boolalg::_xor(&items, false)?.into_pyobject(py);
    }
    logic(py, "Xor", items, true)
}

/// `And(...).rewrite(Nor)` (`nand=False`) or `Or(...).rewrite(Nand)`:
/// the function of the negated arguments.
#[pyfunction]
fn rewrite_negated<'py>(e: &Bound<'py, PyAny>, to: &str) -> PyResult<Bound<'py, PyAny>> {
    let py = e.py();
    let negated = e
        .getattr(pyo3::intern!(py, "args"))?
        .try_iter()?
        .map(|a| logic(py, "Not", vec![a?], true))
        .collect::<PyResult<Vec<_>>>()?;
    py.import("sympy_bela.logic.boolalg")?
        .getattr(to)?
        .call1(PyTuple::new(py, negated)?)
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(boolean_and, m)?)?;
    m.add_function(wrap_pyfunction!(boolean_or, m)?)?;
    m.add_function(wrap_pyfunction!(boolean_xor, m)?)?;
    m.add_function(wrap_pyfunction!(boolean_rshift, m)?)?;
    m.add_function(wrap_pyfunction!(boolean_lshift, m)?)?;
    m.add_function(wrap_pyfunction!(boolean_invert, m)?)?;
    m.add_function(wrap_pyfunction!(atom_noop, m)?)?;
    m.add_function(wrap_pyfunction!(atom_compare, m)?)?;
    m.add_function(wrap_pyfunction!(function_new, m)?)?;
    m.add_function(wrap_pyfunction!(xor_new, m)?)?;
    m.add_function(wrap_pyfunction!(rewrite_negated, m)?)?;
    binary::register(m)
}
