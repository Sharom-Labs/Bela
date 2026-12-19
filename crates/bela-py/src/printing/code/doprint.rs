//! `CodePrinter.doprint(expr, assign_to)`.

use pyo3::exceptions::PyTypeError;
use pyo3::prelude::*;
use pyo3::types::PyDict;
use bela_code_printing::code::Class;
use bela_code_printing::code::Item;

use super::super::native::Raised;
use super::{error, printer_for, sync};

fn top_item(obj: &Bound<'_, PyAny>, assigned: bool) -> PyResult<Item> {
    let value = crate::native::convert::retained_value(obj);
    crate::native::with_ctx(obj.py(), |c| {
        bela_native::ops::slim_pr1_arguments::top_item(c, &value, assigned)
    })
}

pub(crate) fn as_dict<'py>(obj: &Bound<'py, PyAny>) -> PyResult<Option<Bound<'py, PyDict>>> {
    let value = crate::native::convert::retained_value(obj);
    let value = crate::native::with_ctx(obj.py(), |c| {
        bela_native::ops::slim_pr1_arguments::as_dict(c, &value)
    })?;
    value
        .map(|value| {
            crate::native::value_to_py(obj.py(), value, None)?
                .cast_into::<PyDict>()
                .map_err(Into::into)
        })
        .transpose()
}

fn assign_item(printer: &Bound<'_, PyAny>, obj: &Bound<'_, PyAny>) -> PyResult<Item> {
    let value = crate::native::convert::retained_value(obj);
    let printer_value = crate::native::convert::retained_value(printer);
    crate::native::with_ctx(printer.py(), |c| {
        bela_native::ops::slim_pr1_arguments::assign_item(c, &printer_value, &value)
    })
}

/// `CodePrinter.doprint(expr, assign_to)`.
#[pyfunction]
#[pyo3(signature = (printer, expr, assign_to=None))]
pub(crate) fn _code_doprint<'py>(
    printer: &Bound<'py, PyAny>,
    expr: &Bound<'py, PyAny>,
    assign_to: Option<&Bound<'py, PyAny>>,
) -> PyResult<Bound<'py, PyAny>> {
    let py = printer.py();
    let class = class_of_printer(printer)?;
    let assign_to = assign_to.filter(|a| !a.is_none());
    if class == Class::Rust {
        super::rust_init::refuse_sparse(printer, expr)?;
    }
    let item = top_item(expr, assign_to.is_some())?;
    let lhs = assign_to.map(|a| assign_item(printer, a)).transpose()?;
    let receiver = crate::native::convert::retained_value(printer);
    crate::native::with_ctx(py, |c| {
        bela_native::ops::slim_pr1_output::reset(c, &receiver)
    })?;
    let raised: Raised = Default::default();
    let roots = Item::Block(vec![
        item.clone(),
        lhs.clone().unwrap_or_else(|| Item::Str(String::new())),
    ]);
    let mut p = printer_for(printer, class, &roots, &raised)?;
    let body = p.print_body(&item, lhs.as_ref());
    sync(printer, p.take_state())?;
    let body = body.map_err(|e| error(printer, e, &raised))?;
    let result = crate::native::with_ctx(py, |c| {
        bela_native::ops::slim_pr1_output::finish(c, &receiver, &mut p, &body)
    })?
    .map_err(|failure| error(printer, failure, &raised))?;
    crate::native::value_to_py(py, result, None)
}

/// The code printer class of a printer instance.
pub(crate) fn class_of_printer(printer: &Bound<'_, PyAny>) -> PyResult<Class> {
    match super::super::native::kind_of(printer)? {
        Some(super::super::native::Kind::Code(c)) => Ok(c),
        _ => Err(PyTypeError::new_err("not a code printer")),
    }
}
