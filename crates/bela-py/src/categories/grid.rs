//! `DiagramGrid` and `_GrowableGrid`, as native classes.

use std::sync::Arc;

use bela_categories::OrdMap;
use bela_categories::grid::Grid;
use bela_categories::grid::ObjGrid;
use bela_core::Expr;
use pyo3::exceptions::PyIndexError;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList};

use super::super::Out;

fn index_err(e: bela_core::Error) -> PyErr {
    PyIndexError::new_err(e.to_string())
}

/// Fixed-field PyDict projection: primitive codec only.
fn hint_fields(
    hints: Option<&Bound<'_, PyDict>>,
) -> PyResult<bela_native::ops::slim_lv1_categories::HintFields> {
    let get = |name| {
        hints
            .map(|h| h.get_item(name))
            .transpose()
            .map(Option::flatten)
    };
    let raw = crate::native::convert::retained_value;
    Ok((
        get("layout")?.as_ref().map(raw),
        get("transpose")?.as_ref().map(raw),
    ))
}

/// `DiagramGrid(diagram, groups=None, **hints)`: the objects of a diagram
/// laid out on a grid.
#[pyclass(
    name = "DiagramGrid",
    module = "sympy_bela.categories.diagram_drawing",
    subclass
)]
pub(super) struct PyDiagramGrid {
    pub(super) grid: ObjGrid,
    pub(super) morphisms: OrdMap<Expr, Expr>,
}

#[pymethods]
impl PyDiagramGrid {
    #[new]
    #[pyo3(signature = (diagram, groups=None, **hints))]
    fn new(
        py: Python<'_>,
        diagram: &Bound<'_, PyAny>,
        groups: Option<&Bound<'_, PyAny>>,
        hints: Option<&Bound<'_, PyDict>>,
    ) -> PyResult<Self> {
        let raw = crate::native::convert::retained_value;
        let (diagram, groups) = (raw(diagram), groups.map(raw));
        let fields = hint_fields(hints)?;
        let g = crate::native::with_ctx(py, |c| {
            bela_native::ops::slim_lv1_categories::layout(
                c,
                &diagram,
                groups.as_ref(),
                fields,
                &|value| {
                    let codec = || -> PyResult<_> {
                        let object = crate::native::value_to_py(py, value.clone(), None)?;
                        hint_fields(Some(object.cast::<PyDict>()?))
                    };
                    codec().map_err(|e| crate::foreign_errors::foreign(e).into())
                },
            )
        })?;
        Ok(PyDiagramGrid {
            grid: g.grid,
            morphisms: g.morphisms,
        })
    }

    /// The number of columns.
    #[getter]
    fn width(&self) -> usize {
        self.grid.width()
    }

    /// The number of rows.
    #[getter]
    fn height(&self) -> usize {
        self.grid.height()
    }

    fn __getitem__(&self, ij: (i64, i64)) -> PyResult<Option<Out>> {
        let c = self.grid.get(ij.0, ij.1).map_err(index_err)?;
        Ok(c.clone().map(Out))
    }

    /// The morphisms worth drawing, with their properties.
    #[getter]
    fn morphisms<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let d = PyDict::new(py);
        for (m, p) in self.morphisms.iter() {
            d.set_item(Out(m.clone()), Out(p.clone()))?;
        }
        Ok(d)
    }

    fn __str__(&self, py: Python<'_>) -> PyResult<String> {
        let rows = PyList::empty(py);
        for row in self.grid.rows() {
            let cells: Vec<Option<Out>> = row.iter().map(|c| c.clone().map(Out)).collect();
            rows.append(PyList::new(py, cells)?)?;
        }
        rows.repr()?.extract()
    }
}

/// `_GrowableGrid(width, height)`: a grid of Python objects that grows a
/// row or a column at a time.
#[pyclass(
    name = "_GrowableGrid",
    module = "sympy_bela.categories.diagram_drawing"
)]
struct PyGrowableGrid {
    grid: Grid<Option<Arc<Py<PyAny>>>>,
}

#[pymethods]
impl PyGrowableGrid {
    #[new]
    fn new(width: usize, height: usize) -> Self {
        PyGrowableGrid {
            grid: Grid::new(width, height),
        }
    }

    #[getter]
    fn width(&self) -> usize {
        self.grid.width()
    }

    #[getter]
    fn height(&self) -> usize {
        self.grid.height()
    }

    fn __getitem__(&self, py: Python<'_>, ij: (i64, i64)) -> PyResult<Py<PyAny>> {
        let c = self.grid.get(ij.0, ij.1).map_err(index_err)?;
        Ok(c.as_ref().map_or_else(|| py.None(), |o| o.clone_ref(py)))
    }

    fn __setitem__(&mut self, ij: (i64, i64), value: Py<PyAny>) -> PyResult<()> {
        self.grid
            .set(ij.0, ij.1, Some(Arc::new(value)))
            .map_err(index_err)
    }

    fn append_row(&mut self) {
        self.grid.append_row();
    }

    fn append_column(&mut self) {
        self.grid.append_column();
    }

    fn prepend_row(&mut self) {
        self.grid.prepend_row();
    }

    fn prepend_column(&mut self) {
        self.grid.prepend_column();
    }
}

pub(super) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<PyDiagramGrid>()?;
    m.add_class::<PyGrowableGrid>()?;
    Ok(())
}
