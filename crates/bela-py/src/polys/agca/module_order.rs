//! Mathematical-result factory for the public general ModuleOrder class.
use super::rings::order_out;
use pyo3::exceptions::PyTypeError;
use pyo3::prelude::*;
use bela_polys::agca::Order;

pub(crate) fn of<'py>(py: Python<'py>, order: &Order) -> PyResult<Bound<'py, PyAny>> {
    let Order::Product(parts) = order else {
        return Err(PyTypeError::new_err("not a module order"));
    };
    let top = parts[0].1 != vec![0];
    let (index, exponents) = if top {
        (&parts[1], &parts[0])
    } else {
        (&parts[0], &parts[1])
    };
    py.import("sympy_bela.polys.agca.modules")?
        .getattr("ModuleOrder")?
        .call1((order_out(py, &index.0)?, order_out(py, &exponents.0)?, top))
}
