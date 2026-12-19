//! Mechanical Python views of portable engine report handles.

use pyo3::{exceptions::PyTypeError, prelude::*};
use bela_native::{Ctx, Value, payload, report_transport};

fn field<'py>(
    py: Python<'py>,
    record: &Value,
    name: &str,
    native: bool,
) -> PyResult<Bound<'py, PyAny>> {
    let context = report_transport::context(record).expect("native report context");
    let host = super::PyHost::new(py);
    let ctx = Ctx::new(&context, &host);
    let value = report_transport::field(&ctx, record, name).map_err(|e| super::error(py, e))?;
    encode(py, value, native)
}

fn encode(py: Python<'_>, value: Value, native: bool) -> PyResult<Bound<'_, PyAny>> {
    if native {
        super::convert::to_native_view(py, value)
    } else {
        super::convert::to_py(py, value, None)
    }
}

macro_rules! record {
    ($name:ident { $($field:ident),* $(,)? } $($methods:item)*) => {
        #[pyclass(module = "sympy_bela", frozen)]
        struct $name(Value, bool);

        #[pymethods]
        impl $name {
            $(#[getter]
            fn $field<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
                field(py, &self.0, stringify!($field), self.1)
            })*
            $($methods)*
        }
    };
}

record!(Report { result, steps, seconds, evidence, work_done }
    fn text<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> { field(py, &self.0, "text", self.1) }
    fn json<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> { field(py, &self.0, "json", self.1) }
);
record!(Step {
    method,
    rule,
    before,
    after,
    size_before,
    size_after,
    seconds,
    accepted,
    conditions,
    rewrites,
    evidence
}
    fn replay<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> { field(py, &self.0, "replay", self.1) }
);
record!(Rewrite {
    rule,
    position,
    bindings,
    before,
    after,
    conditions
});
record!(Evidence {
    level,
    scope,
    method,
    conditions,
    detail,
    certificate,
    seconds,
    is_complete
});

/// Implements the index protocol for the Python `Sequence` shell. The shell
/// handles slicing, iterators and the standard `Sequence` mixins.
#[pyclass(module = "sympy_bela._reports", frozen)]
struct NativeReportSequence(Value, bool);

#[pymethods]
impl NativeReportSequence {
    fn __len__(&self, py: Python<'_>) -> PyResult<usize> {
        let context = report_transport::context(&self.0).expect("native report context");
        let host = super::PyHost::new(py);
        let ctx = Ctx::new(&context, &host);
        payload::len(&ctx, &self.0)
            .expect("sequence supports length")
            .map_err(|e| super::error(py, e))
    }

    fn __getitem__<'py>(&self, py: Python<'py>, index: i64) -> PyResult<Bound<'py, PyAny>> {
        let context = report_transport::context(&self.0).expect("native report context");
        let host = super::PyHost::new(py);
        let ctx = Ctx::new(&context, &host);
        let value = payload::item(&ctx, &self.0, &Value::int(index))
            .expect("sequence supports item access")
            .map_err(|e| super::error(py, e))?;
        encode(py, value, self.1)
    }
}

pub(super) fn wrap(py: Python<'_>, value: Value, native: bool) -> PyResult<Bound<'_, PyAny>> {
    let wrapped = match report_transport::class(&value) {
        Some("Report") => Bound::new(py, Report(value, native))?.into_any(),
        Some("Step") => Bound::new(py, Step(value, native))?.into_any(),
        Some("Rewrite") => Bound::new(py, Rewrite(value, native))?.into_any(),
        Some("Evidence") => Bound::new(py, Evidence(value, native))?.into_any(),
        Some("ReportSteps" | "StepRewrites") => py
            .import("sympy_bela._reports")?
            .getattr("ReportSequence")?
            .call1((Bound::new(py, NativeReportSequence(value, native))?,))?,
        _ => return Err(PyTypeError::new_err("expected a native report handle")),
    };
    Ok(wrapped)
}
