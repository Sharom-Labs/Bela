//! Install private descriptors on the extension module only.
use pyo3::{
    prelude::*,
    types::{PyCFunction, PyDict, PyTuple},
};

pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    for (name, op) in bela_native::regression_internal::INTERNAL_OPS {
        let function = PyCFunction::new_closure(
            module.py(),
            Some(name),
            None,
            move |args: &Bound<'_, PyTuple>,
                  kwargs: Option<&Bound<'_, PyDict>>|
                  -> PyResult<Py<PyAny>> {
                let py = args.py();
                let get = |i| {
                    super::convert::argument(op, &args.get_item(i).map_err(super::carry)?)
                        .map_err(super::carry)
                };
                let mut keywords = Vec::new();
                if let Some(kwargs) = kwargs {
                    for (name, value) in kwargs {
                        keywords.push((
                            name.extract::<String>()?,
                            super::convert::argument(op, &value)?,
                        ));
                    }
                }
                let args = bela_native::bind_with(op, args.len(), get, keywords)
                    .map_err(|e| super::error(py, e))?;
                super::run_bound(py, op, &args, None)
            },
        )?;
        module.add(name.to_str().expect("internal descriptor name"), function)?;
    }
    Ok(())
}
