//! Function classes (`f = Function('f')`, `cos`) as arguments: SymPy's
//! non-strict `sympify` leaves a class as it is, so a `Tuple` or a `Subs`
//! holds it (`bela_core::raw::function_class`).

use pyo3::prelude::*;
use bela_core::Expr;
use bela_core::raw::FunctionRef;

use crate::core::classes;

/// The function `o` makes, if it is a function class bela has one for.
pub(crate) fn function_ref(o: &Bound<'_, PyAny>) -> PyResult<Option<FunctionRef>> {
    if !o.is_instance(&classes::function_class(o.py())?)? {
        return Ok(None);
    }
    if let Ok(h) = o.getattr(pyo3::intern!(o.py(), "_head"))
        && let Ok(h) = h.cast::<crate::PyHead>()
    {
        return Ok(Some(FunctionRef::Head(h.get().inner.clone())));
    }
    let name: String = o.getattr(pyo3::intern!(o.py(), "__name__"))?.extract()?;
    Ok(bela_core::Func::from_name(&name).map(FunctionRef::Builtin))
}

/// `sympify(a)` as an argument: a function class is kept as itself.
pub(crate) fn sympify_arg(a: &Bound<'_, PyAny>) -> PyResult<Expr> {
    match function_ref(a)? {
        Some(f) => Ok(bela_core::raw::function_class(crate::ctx(), &f)),
        None => super::sympify_expr(a),
    }
}
