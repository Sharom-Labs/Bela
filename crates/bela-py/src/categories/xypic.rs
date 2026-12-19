//! `ArrowStringDescription` and `XypicDiagramDrawer`, as native classes.
//! The drawer calls back into Python for the LaTeX of objects and names,
//! and for the arrow formatters.

use pyo3::prelude::*;
use pyo3::types::{PyDict, PyString};
use bela_categories::xypic::ArrowString;
use bela_categories::xypic::Settings;

use super::super::err;

/// The description of one arrow, which arrow formatters may change.
#[pyclass(
    name = "ArrowStringDescription",
    module = "sympy_bela.categories.diagram_drawing",
    get_all,
    set_all,
    subclass
)]
pub(super) struct PyArrow {
    unit: Py<PyAny>,
    curving: Py<PyAny>,
    curving_amount: Py<PyAny>,
    looping_start: Py<PyAny>,
    looping_end: Py<PyAny>,
    horizontal_direction: Py<PyAny>,
    vertical_direction: Py<PyAny>,
    label_position: Py<PyAny>,
    label: Py<PyAny>,
    label_displacement: Py<PyAny>,
    arrow_style: Py<PyAny>,
    forced_label_position: Py<PyAny>,
}

/// A Python string.
fn pystr(py: Python<'_>, s: &str) -> Py<PyAny> {
    PyString::new(py, s).into_any().unbind()
}

/// A Python bool.
fn pybool(py: Python<'_>, b: bool) -> Py<PyAny> {
    pyo3::types::PyBool::new(py, b)
        .to_owned()
        .into_any()
        .unbind()
}

impl PyArrow {
    /// The description as `__str__` reads it: a falsy `curving`,
    /// `arrow_style` or loop end leaves that part out; the other
    /// attributes are formatted with `%s`.
    fn to_core(&self, py: Python<'_>) -> PyResult<ArrowString> {
        let raw = crate::native::convert::retained_value;
        let fields = [
            raw(self.unit.bind(py)),
            raw(self.curving.bind(py)),
            raw(self.curving_amount.bind(py)),
            raw(self.looping_start.bind(py)),
            raw(self.looping_end.bind(py)),
            raw(self.horizontal_direction.bind(py)),
            raw(self.vertical_direction.bind(py)),
            raw(self.label_position.bind(py)),
            raw(self.label.bind(py)),
            raw(self.label_displacement.bind(py)),
            raw(self.arrow_style.bind(py)),
            raw(self.forced_label_position.bind(py)),
        ];
        crate::native::with_ctx(py, |c| {
            bela_native::ops::slim_lv1_categories::arrow_fields(c, &fields, &|value| {
                let value = crate::native::value_to_py(py, value.clone(), None).map_err(|e| {
                    bela_native::NativeError::from(crate::foreign_errors::foreign(e))
                })?;
                Ok(value.extract::<f64>().is_ok())
            })
        })
    }
}

#[pymethods]
impl PyArrow {
    #[new]
    #[allow(clippy::too_many_arguments)]
    fn new(
        py: Python<'_>,
        unit: Py<PyAny>,
        curving: Py<PyAny>,
        curving_amount: Py<PyAny>,
        looping_start: Py<PyAny>,
        looping_end: Py<PyAny>,
        horizontal_direction: Py<PyAny>,
        vertical_direction: Py<PyAny>,
        label_position: Py<PyAny>,
        label: Py<PyAny>,
    ) -> PyArrow {
        PyArrow {
            unit,
            curving,
            curving_amount,
            looping_start,
            looping_end,
            horizontal_direction,
            vertical_direction,
            label_position,
            label,
            label_displacement: pystr(py, ""),
            arrow_style: pystr(py, ""),
            forced_label_position: pybool(py, false),
        }
    }

    fn __str__(&self, py: Python<'_>) -> PyResult<String> {
        self.to_core(py)?.render().map_err(err)
    }
}

/// Produces the Xy-pic picture of a diagram laid out in a `DiagramGrid`.
#[pyclass(
    name = "XypicDiagramDrawer",
    module = "sympy_bela.categories.diagram_drawing",
    get_all,
    set_all,
    dict,
    subclass
)]
pub(super) struct PyDrawer {
    unit: String,
    default_curving_amount: i64,
    default_curving_step: i64,
    /// Property names to the formatters of the arrows with the property.
    arrow_formatters: Py<PyAny>,
    /// The formatter applied to every arrow first, if any.
    default_arrow_formatter: Py<PyAny>,
}

#[pymethods]
impl PyDrawer {
    #[new]
    fn new(py: Python<'_>) -> PyDrawer {
        let s = Settings::default();
        PyDrawer {
            unit: s.unit,
            default_curving_amount: s.default_curving_amount,
            default_curving_step: s.default_curving_step,
            arrow_formatters: PyDict::new(py).into_any().unbind(),
            default_arrow_formatter: py.None(),
        }
    }
}

pub(super) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<PyArrow>()?;
    m.add_class::<PyDrawer>()?;
    Ok(())
}
