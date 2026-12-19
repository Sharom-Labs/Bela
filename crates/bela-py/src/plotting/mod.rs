//! Register the plotting submodules while keeping ownership of the native
//! operations and the shared interval class in the extension.
use pyo3::prelude::*;
use pyo3::types::PyTuple;
use bela_py_plotting::Host;

pub(crate) mod intervalmath;

fn call(py: Python<'_>, name: &str, args: &Bound<'_, PyTuple>) -> PyResult<Py<PyAny>> {
    crate::native::call(py, name, args, None)
}

fn wrap_interval(
    py: Python<'_>,
    interval: bela_plotting::intervalmath::Interval,
) -> PyResult<Bound<'_, PyAny>> {
    Ok(Py::new(py, intervalmath::Interval(interval))?
        .into_bound(py)
        .into_any())
}

fn has_attr(obj: &Bound<'_, PyAny>, name: &str) -> PyResult<bool> {
    use crate::attr::AttrExt as _;
    obj.has_attr(name)
}

fn source_str(obj: &Bound<'_, PyAny>) -> PyResult<String> {
    // The legacy lambda translator consumes strings as *code*, not as human
    // display. Its interval comparisons depend on the original operand order.
    // Keep foreign and custom-printer expressions on their normal path.
    if let Ok(native) = obj.cast::<crate::PyExpr>() {
        let e = &native.get().inner;
        if !e.has_impure_opaque()
            && bela_core::traverse::post_order(std::slice::from_ref(e))
                .iter()
                .any(|e| matches!(e.node(), bela_core::Node::Compound(k, _) if k.is_relational()))
        {
            let mut printer = bela_core::display::StrPrinter::new(Default::default());
            printer.preserve_source_relations();
            return printer.print_checked_at(e, 0, false).map_err(crate::err);
        }
    }
    Ok(obj.str()?.to_str()?.to_owned())
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    crate::submodule::add(m, "plotting", |p| {
        intervalmath::register(p)?;
        for (path, fill) in bela_py_plotting::submodules(Host {
            call,
            wrap_interval,
            has_attr,
            source_str,
        }) {
            crate::submodule::add(p, path, fill)?;
        }
        Ok(())
    })?;
    Ok(())
}
