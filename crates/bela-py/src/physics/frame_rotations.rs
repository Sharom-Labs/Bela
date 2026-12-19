//! Rotation argument transport to shared frame operations.
use pyo3::prelude::*;

#[pyfunction]
fn _frame_rot<'py>(
    axis: &Bound<'py, PyAny>,
    angle: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    let none = axis.py().None().into_bound(axis.py());
    super::frame::call("ReferenceFrame._rot", &none, &[axis, angle])
}

#[pyfunction]
fn _frame_parse<'py>(
    this: &Bound<'py, PyAny>,
    angles: &Bound<'py, PyAny>,
    order: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    super::frame::call(
        "ReferenceFrame._parse_consecutive_rotations",
        this,
        &[angles, order],
    )
}

#[pyfunction]
fn _frame_consecutive(
    this: &Bound<'_, PyAny>,
    parent: &Bound<'_, PyAny>,
    angles: &Bound<'_, PyAny>,
    order: &Bound<'_, PyAny>,
    space: bool,
) -> PyResult<()> {
    let name = if space {
        "ReferenceFrame.orient_space_fixed"
    } else {
        "ReferenceFrame.orient_body_fixed"
    };
    super::frame::call(name, this, &[parent, angles, order])?;
    Ok(())
}

#[pyfunction]
fn _frame_w_diff<'py>(
    this: &Bound<'py, PyAny>,
    other: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    super::frame::call("ReferenceFrame._w_diff_dcm", this, &[other])
}

#[pyfunction]
fn _frame_explicit(
    this: &Bound<'_, PyAny>,
    parent: &Bound<'_, PyAny>,
    dcm: &Bound<'_, PyAny>,
    transpose: bool,
) -> PyResult<()> {
    let name = if transpose {
        "ReferenceFrame.orient_explicit"
    } else {
        "ReferenceFrame.orient_dcm"
    };
    super::frame::call(name, this, &[parent, dcm])?;
    Ok(())
}

#[pyfunction]
fn _frame_quaternion(
    this: &Bound<'_, PyAny>,
    parent: &Bound<'_, PyAny>,
    numbers: &Bound<'_, PyAny>,
) -> PyResult<()> {
    super::frame::call("ReferenceFrame.orient_quaternion", this, &[parent, numbers])?;
    Ok(())
}

pub(super) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(_frame_rot, m)?)?;
    m.add_function(wrap_pyfunction!(_frame_parse, m)?)?;
    m.add_function(wrap_pyfunction!(_frame_consecutive, m)?)?;
    m.add_function(wrap_pyfunction!(_frame_w_diff, m)?)?;
    m.add_function(wrap_pyfunction!(_frame_explicit, m)?)?;
    m.add_function(wrap_pyfunction!(_frame_quaternion, m)?)?;
    Ok(())
}
