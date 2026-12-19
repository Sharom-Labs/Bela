//! Python scalar coercion/priority protocol. Array expression algorithms and
//! constructor/method policy are shared native operations.
use crate::{Out, err, require};
use pyo3::prelude::*;
use pyo3::types::PyTuple;
use bela_core::Expr;
use bela_tensor::array_expr as ae;

pub(crate) fn sym(obj: &Bound<'_, PyAny>) -> PyResult<Expr> {
    if let Ok(e) = require(obj) {
        return Ok(e);
    }
    let s = obj
        .py()
        .import("sympy_bela.core.sympify")?
        .getattr("_sympify")?
        .call1((obj,))?;
    require(&s)
}

// Python binary arithmetic's coercion, reflected priority, NotImplemented and
// postprocessing are adapter protocols, not array-expression mathematics.
#[pyfunction]
#[pyo3(signature=(name,*args))]
fn _arrexpr_fn<'py>(
    py: Python<'py>,
    name: &str,
    args: &Bound<'py, PyTuple>,
) -> PyResult<Bound<'py, PyAny>> {
    let a: Vec<_> = args.iter().collect();
    let lhs = sym(&a[0])?;
    let rhs = match crate::convert(&a[1])? {
        Some(rhs) => rhs,
        None => match crate::sympify_operand(&a[1])? {
            Some(rhs) => rhs,
            None => return Ok(py.NotImplemented().into_bound(py)),
        },
    };
    let reflected = name == "_scalar_radd";
    if let Some(result) = crate::defer_to_priority(&lhs, &a[1], reflected, "add")? {
        return Ok(result);
    }
    if (crate::is_native_non_expr(&rhs)
        || matches!(rhs.node(),bela_core::Node::Opaque(c,_) if !c.is_expr()))
        && !ae::is_codegen(&rhs)
        || bela_core::set_node::is_set(&rhs)
    {
        return Ok(py.NotImplemented().into_bound(py));
    }
    let (left, right) = if reflected {
        (&rhs, &lhs)
    } else {
        (&lhs, &rhs)
    };
    let result = ae::add::scalar_add(left, right, crate::evaluating());
    crate::take_callback_error()?;
    match result.map_err(err)? {
        Some(result) => crate::core::basic::postprocess_deep(Out(result).into_pyobject(py)?),
        None => Ok(py.NotImplemented().into_bound(py)),
    }
}
pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(_arrexpr_fn, m)?)?;
    Ok(())
}
