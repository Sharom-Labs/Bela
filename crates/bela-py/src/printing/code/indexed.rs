//! Boundary conversion only: Python layout attributes and public helper args.
use crate::attr::AttrExt as _;
use crate::{Out, require};
use pyo3::prelude::*;
use pyo3::types::PyList;
use bela_code_printing::code::CodeSettings;
use bela_code_printing::code::Item;

pub(super) fn load_layouts(
    py: Python<'_>,
    item: &Item,
    settings: &mut CodeSettings,
    class: bela_code_printing::code::Class,
) -> PyResult<()> {
    crate::native::with_ctx(py, |c| {
        bela_native::ops::slim_pr1_indexed::load_layouts(c, item, settings, class)
    })
}

pub(super) fn helper<'py>(
    printer: &Bound<'py, PyAny>,
    method: &str,
    arg: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    let py = printer.py();
    let args = crate::native::convert::retained_value(arg);
    let roots =
        crate::native::with_ctx(py, |c| bela_native::ops::slim_pr1_indexed::roots(c, &args))?;
    let raised = Default::default();
    let class = super::doprint::class_of_printer(printer)?;
    let mut engine = super::printer_for(printer, class, &roots, &raised)?;
    let result = crate::native::with_ctx(py, |c| {
        bela_native::ops::slim_pr1_indexed::helper(c, &mut engine, method, &args)
    })?
    .map_err(|error| super::error(printer, error, &raised))?;
    // The original did not sync when argument conversion or printing failed.
    let out = crate::native::value_to_py(py, result, None)?;
    super::sync(printer, engine.take_state())?;
    Ok(out)
}

pub(super) fn hook<'a>(
    printer: Bound<'a, PyAny>,
    raised: super::Raised,
) -> bela_code_printing::code::indexed::Hook<'a> {
    use bela_code_printing::code::PrintError;
    use bela_code_printing::code::indexed::Reply;
    use bela_code_printing::code::indexed::Request;
    Box::new(move |method, request| {
        if raised.borrow().is_some() {
            return Err(PrintError::Hook);
        }
        let r = (|| -> PyResult<Option<Reply>> {
            let py = printer.py();
            if let Request::SetOrder(xs) = request {
                return Ok(Some(Reply::Indices(crate::tensor::set_order(
                    py,
                    xs.to_vec(),
                )?)));
            }
            if let Request::TermOrder(xs) = request {
                return Ok(Some(Reply::Indices(term_order(py, xs)?)));
            }
            let name = method.name();
            let bound = printer.getattr(name)?;
            let original = py
                .import("sympy_bela.printing.codeprinter")?
                .getattr("CodePrinter")?
                .getattr(name)?;
            if bound
                .get_attr_opt("__func__")?
                .is_some_and(|f| f.is(&original))
            {
                return Ok(None);
            }
            let list = |xs: &[bela_core::Expr]| PyList::new(py, xs.iter().cloned().map(Out));
            let indices = |v: Bound<'_, PyAny>| -> PyResult<Vec<bela_core::Expr>> {
                v.try_iter()?.map(|x| require(&x?)).collect()
            };
            Ok(Some(match request {
                Request::SetOrder(_) | Request::TermOrder(_) => unreachable!(),
                Request::Rate(pos) => Reply::Rate(bound.call1((pos,))?.extract()?),
                Request::Sort(xs, e) => {
                    Reply::Indices(indices(bound.call1((list(xs)?, Out(e.clone())))?)?)
                }
                Request::Indices(e, lhs) => Reply::Indices(indices(
                    bound.call1((Out(e.clone()), lhs.cloned().map(Out)))?,
                )?),
                Request::Loops(xs) => {
                    let (a, b) = bound.call1((list(xs)?,))?.extract()?;
                    Reply::Loops(a, b)
                }
                Request::Print(e, lhs) => Reply::Text(
                    bound
                        .call1((Out(e.clone()), lhs.cloned().map(Out)))?
                        .extract()?,
                ),
            }))
        })();
        r.map_err(|err| {
            *raised.borrow_mut() = Some(err);
            PrintError::Hook
        })
    })
}

fn term_order(py: Python<'_>, terms: &[bela_core::Expr]) -> PyResult<Vec<bela_core::Expr>> {
    crate::native::with_ctx(py, |c| {
        bela_native::ops::slim_pr1_indexed::term_order(c, terms)
    })
}
