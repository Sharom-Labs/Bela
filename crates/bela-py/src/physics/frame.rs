//! ReferenceFrame and coordinate metadata transport to shared operations.
use pyo3::prelude::*;
use pyo3::types::{PyTuple, PyType};
#[pyfunction]
fn _coordinate_reduce<'py>(
    this: &Bound<'py, PyAny>,
    protocol: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    if protocol.lt(2)? {
        return Err(pyo3::exceptions::PyNotImplementedError::new_err(
            "Only pickle protocol 2 or higher is supported by SymPy",
        ));
    }
    let py = this.py();
    let cls = PyModule::import(py, "sympy_bela.physics.vector")?.getattr("CoordinateSym")?;
    let subtype = if this.get_type().is(&cls) {
        py.None().into_bound(py)
    } else {
        this.get_type().into_any()
    };
    let args = (
        this.getattr("name")?,
        this.getattr("_id")?.get_item(0)?,
        this.getattr("_id")?.get_item(1)?,
        subtype,
    );
    // Native class display modules intentionally use SymPy names. Rebuild through
    // our native module instead of serializing that display-only global name.
    Ok((
        PyModule::import(py, "sympy_bela._sympy_bela")?.getattr("_coordinate_restore")?,
        args,
    )
        .into_pyobject(py)?
        .into_any())
}
#[pyfunction]
fn _coordinate_restore<'py>(
    name: &Bound<'py, PyAny>,
    frame: &Bound<'py, PyAny>,
    index: &Bound<'py, PyAny>,
    cls: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    let cls = if cls.is_none() {
        PyModule::import(name.py(), "sympy_bela.physics.vector")?.getattr("CoordinateSym")?
    } else {
        cls.clone()
    };
    cls.call1((name, frame, index))
}
#[pyfunction]
fn _pv_type_error(other: &Bound<'_, PyAny>, want: &Bound<'_, PyAny>) -> PyResult<String> {
    let kind = if want.is_instance(&module(other.py())?.getattr("ReferenceFrame")?)? {
        "<class 'sympy.physics.vector.frame.ReferenceFrame'>".to_string()
    } else {
        want.get_type().repr()?.to_string()
    };
    let text = format!(
        "Expected an instance of {kind}, but received object '{}' of {}.",
        other.str()?,
        other.get_type().repr()?
    );
    PyModule::import(other.py(), "sympy_bela.utilities.misc")?
        .getattr("filldedent")?
        .call1((text,))?
        .extract()
}
pub(super) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(_coordinate_new, m)?)?;
    m.add_function(wrap_pyfunction!(_coordinate_hash, m)?)?;
    m.add_function(wrap_pyfunction!(_coordinate_reduce, m)?)?;
    m.add_function(wrap_pyfunction!(_coordinate_restore, m)?)?;
    m.add_function(wrap_pyfunction!(_frame_init, m)?)?;
    m.add_function(wrap_pyfunction!(_frame_item, m)?)?;
    m.add_function(wrap_pyfunction!(_frame_check, m)?)?;
    m.add_function(wrap_pyfunction!(_pv_type_error, m)?)?;
    Ok(())
}

fn module<'py>(py: Python<'py>) -> PyResult<Bound<'py, PyModule>> {
    PyModule::import(py, "sympy_bela.physics.vector.frame")
}

pub(super) fn call<'py>(
    name: &str,
    this: &Bound<'py, PyAny>,
    rest: &[&Bound<'py, PyAny>],
) -> PyResult<Bound<'py, PyAny>> {
    let args = std::iter::once(this.clone()).chain(rest.iter().map(|value| (*value).clone()));
    Ok(crate::native::call(
        this.py(),
        name,
        &PyTuple::new(this.py(), args.collect::<Vec<_>>())?,
        None,
    )?
    .into_bound(this.py()))
}

pub(super) fn check(frame: &Bound<'_, PyAny>) -> PyResult<()> {
    call("_slim_ph4_frame_check", frame, &[])?;
    Ok(())
}

#[pyfunction]
fn _coordinate_new<'py>(
    cls: &Bound<'py, PyType>,
    name: &Bound<'py, PyAny>,
    frame: &Bound<'py, PyAny>,
    index: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    let identity = (frame.as_ptr() as usize as i64)
        .into_pyobject(cls.py())?
        .into_any();
    call(
        "_slim_ph4_coordinate_new",
        cls.as_any(),
        &[name, frame, index, &identity],
    )
}

#[pyfunction]
fn _coordinate_hash(value: &Bound<'_, PyAny>) -> PyResult<isize> {
    call("CoordinateSym.__hash__", value, &[])?.extract()
}

#[pyfunction]
fn _frame_init(
    this: &Bound<'_, PyAny>,
    name: &Bound<'_, PyAny>,
    indices: &Bound<'_, PyAny>,
    latexs: &Bound<'_, PyAny>,
    variables: &Bound<'_, PyAny>,
) -> PyResult<()> {
    call(
        "ReferenceFrame.__init__",
        this,
        &[name, indices, latexs, variables],
    )?;
    Ok(())
}

#[pyfunction]
fn _frame_item<'py>(
    this: &Bound<'py, PyAny>,
    index: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    call("ReferenceFrame.__getitem__", this, &[index])
}

#[pyfunction]
fn _frame_check(value: &Bound<'_, PyAny>) -> PyResult<()> {
    check(value)
}
