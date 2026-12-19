//! `get_color_array` of lines and surfaces (the values mapped through a
//! colormap when the colour is a number or a function) and the deprecated
//! `Line2DBaseSeries.get_segments`.
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyTuple};

use super::base::{B, np};
use super::line::{centers_of_faces, centers_of_segments};

/// `arity(c)` (SymPy's `sympy.core.function.arity`).
fn arity<'py>(c: &B<'py>) -> PyResult<B<'py>> {
    c.py()
        .import("sympy_bela.core.function")?
        .getattr("arity")?
        .call1((c,))
}

/// `f(*variables)` with the `nargs` dispatch of the sources: one argument,
/// two, or (`all`) every variable.
fn call_by_arity<'py>(
    f: &B<'py>,
    nargs: &B<'py>,
    vars: &[B<'py>],
    all: bool,
) -> PyResult<Option<B<'py>>> {
    let py = f.py();
    let pick = |n: usize| PyTuple::new(py, vars.iter().take(n));
    if nargs.eq(1)? {
        return f.call1(pick(1)?).map(Some);
    }
    if nargs.eq(2)? {
        return f.call1(pick(2)?).map(Some);
    }
    if all {
        return f.call1(pick(vars.len())?).map(Some);
    }
    Ok(None)
}

fn each<'py>(items: B<'py>, map: fn(&B<'py>) -> PyResult<B<'py>>) -> PyResult<Vec<B<'py>>> {
    items.try_iter()?.map(|v| map(&v?)).collect()
}

/// `Line2DBaseSeries.get_color_array(self)`.
#[pyfunction]
fn _line_color_array<'py>(s: &B<'py>) -> PyResult<B<'py>> {
    let py = s.py();
    let np = np(py)?;
    let c = s.getattr("line_color")?;
    if (crate::host().has_attr)(&c, "__call__")? {
        let f = np.getattr("vectorize")?.call1((&c,))?;
        let nargs = arity(&c)?;
        if nargs.eq(1)? && s.getattr("is_parametric")?.is_truthy()? {
            let x = s.call_method0("get_parameter_points")?;
            return f.call1((centers_of_segments(&x)?,));
        }
        let vars = each(s.call_method0("get_points")?, centers_of_segments)?;
        return Ok(call_by_arity(&f, &nargs, &vars, true)?.expect("all"));
    }
    c.mul(np.getattr("ones")?.call1((s.getattr("nb_of_points")?,))?)
}

/// `SurfaceBaseSeries.get_color_array(self)`.
#[pyfunction]
fn _surface_color_array<'py>(s: &B<'py>) -> PyResult<B<'py>> {
    let py = s.py();
    let np = np(py)?;
    let c = s.getattr("surface_color")?;
    let callable = py.import("collections.abc")?.getattr("Callable")?;
    if c.is_instance(&callable)? {
        let f = np.getattr("vectorize")?.call1((&c,))?;
        let nargs = arity(&c)?;
        if s.getattr("is_parametric")?.is_truthy()? {
            let vars = each(s.call_method0("get_parameter_meshes")?, centers_of_faces)?;
            if let Some(v) = call_by_arity(&f, &nargs, &vars, false)? {
                return Ok(v);
            }
        }
        let vars = each(s.call_method0("get_meshes")?, centers_of_faces)?;
        return Ok(call_by_arity(&f, &nargs, &vars, true)?.expect("all"));
    }
    let over_2d = py
        .import("sympy_bela.plotting.series")?
        .getattr("SurfaceOver2DRangeSeries")?;
    let (a, b) = if s.is_instance(&over_2d)? {
        ("nb_of_points_x", "nb_of_points_y")
    } else {
        ("nb_of_points_u", "nb_of_points_v")
    };
    let n = py
        .import("builtins")?
        .getattr("min")?
        .call1((s.getattr(a)?, s.getattr(b)?))?;
    c.mul(np.getattr("ones")?.call1((n,))?)
}

/// `Line2DBaseSeries.get_segments(self)` (deprecated).
#[pyfunction]
fn _line_get_segments<'py>(s: &B<'py>) -> PyResult<B<'py>> {
    let py = s.py();
    let kw = PyDict::new(py);
    kw.set_item("deprecated_since_version", "1.9")?;
    kw.set_item("active_deprecations_target", "deprecated-get-segments")?;
    py.import("sympy_bela.utilities.exceptions")?
        .getattr("sympy_deprecation_warning")?
        .call(
            ("\n            The Line2DBaseSeries.get_segments() method is deprecated.\n\n            Instead, use the MatplotlibBackend.get_segments() method, or use\n            The get_points() or get_data() methods.\n            ",),
            Some(&kw),
        )?;
    let ma = np(py)?.getattr("ma")?;
    let points = s.get_type().getattr("get_data")?.call1((s,))?;
    let points = ma
        .call_method1("array", (points,))?
        .getattr("T")?
        .call_method1("reshape", (-1, 1, s.getattr("_dim")?))?;
    let head = points.get_item(pyo3::types::PySlice::new(py, 0, -1, 1))?;
    let tail = points.get_item(pyo3::types::PySlice::new(py, 1, isize::MAX, 1))?;
    let kw = PyDict::new(py);
    kw.set_item("axis", 1)?;
    ma.call_method(
        "concatenate",
        (pyo3::types::PyList::new(py, [head, tail])?,),
        Some(&kw),
    )
}

pub(crate) fn fill(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(_line_color_array, m)?)?;
    m.add_function(wrap_pyfunction!(_surface_color_array, m)?)?;
    m.add_function(wrap_pyfunction!(_line_get_segments, m)?)?;
    Ok(())
}
