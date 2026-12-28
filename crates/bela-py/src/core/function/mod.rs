//! `sympy.core.function`: the function classes' creation and
//! constructors, `nargs`, `Derivative` and `Subs`, `count_ops`, `diff`,
//! `rcall` and `expand`'s hint handling.
//!
//! Each function takes the class or the instance first, as the method it
//! implements; `python/sympy_bela/core/function.py` binds them to the classes.

use pyo3::prelude::*;

pub(crate) mod classes;
mod derivative;
mod expand;
mod ops;

pub(crate) use classes::{
    accepts, application_new, hook_eval, hook_eval_derivative, hook_evalf, hook_fact, hook_fdiff,
    undefined_class_of,
};

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    classes::register(m)?;
    m.add_function(wrap_pyfunction!(super::callables::arity, m)?)?;
    derivative::register(m)?;
    expand::register(m)?;
    ops::register(m)
}
