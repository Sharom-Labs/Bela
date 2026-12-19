//! Surface series: a surface over a 2D range, its contour variant, and a
//! parametric surface; each evaluated on a uniform mesh.
use pyo3::exceptions::PyTypeError;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyFloat, PyList, PySlice, PyTuple};

use super::base::{_post_init, B, kget, kget_bool, kget2, np, root};

/// The default surface color function, `lambda x, y, z: z`.
#[pyfunction]
fn _color_z<'py>(x: B<'py>, y: B<'py>, z: B<'py>) -> B<'py> {
    let _ = (x, y);
    z
}

/// The default parametric-surface color function, `lambda x, y, z, u, v: z`.
#[pyfunction]
fn _color_z_uv<'py>(x: B<'py>, y: B<'py>, z: B<'py>, u: B<'py>, v: B<'py>) -> B<'py> {
    let _ = (x, y, u, v);
    z
}

/// `SurfaceBaseSeries.__init__` after the base init.
#[pyfunction]
pub(crate) fn _surface_init<'py>(s: &B<'py>, kw: &Bound<'py, PyDict>) -> PyResult<()> {
    let py = s.py();
    s.setattr("use_cm", kget_bool(kw, "use_cm", false)?)?;
    s.setattr("is_polar", kget2(kw, "is_polar", "polar", false)?)?;
    s.setattr(
        "surface_color",
        kget(kw, "surface_color", py.None().into_bound(py))?,
    )?;
    let m = py.import("sympy_bela._sympy_bela.plotting.series")?;
    s.setattr(
        "color_func",
        kget(kw, "color_func", m.getattr("_color_z")?)?,
    )?;
    let sc = s.getattr("surface_color")?;
    if sc.is_callable() {
        s.setattr("color_func", sc)?;
        s.setattr("surface_color", py.None())?;
    }
    Ok(())
}

/// `_set_surface_label(self, label)`.
#[pyfunction]
pub(crate) fn _set_surface_label(s: &B<'_>, label: &B<'_>) -> PyResult<()> {
    let exprs = s.getattr("expr")?;
    let none = label.is_none();
    s.setattr(
        "_label",
        if none {
            exprs.str()?.into_any()
        } else {
            label.clone()
        },
    )?;
    s.setattr(
        "_latex_label",
        if none {
            root(s.py())?.getattr("latex")?.call1((&exprs,))?
        } else {
            label.clone()
        },
    )?;
    let is_lambda = if (crate::host().has_attr)(&exprs, "__iter__")? {
        let mut any = false;
        for e in exprs.try_iter()? {
            any |= e?.is_callable();
        }
        any
    } else {
        exprs.is_callable()
    };
    if is_lambda && s.getattr("_label")?.eq(exprs.str()?)? {
        s.setattr("_label", "")?;
        s.setattr("_latex_label", "")?;
    }
    Ok(())
}

/// A range endpoint as a float, or as given when it is symbolic.
#[pyfunction]
pub(crate) fn _range_float<'py>(s: &B<'py>, i: usize, j: usize) -> PyResult<B<'py>> {
    let py = s.py();
    let v = s.getattr("ranges")?.get_item(i)?.get_item(j)?;
    match py.get_type::<PyFloat>().call1((&v,)) {
        Ok(f) => Ok(f),
        Err(e) if e.is_instance_of::<PyTypeError>(py) => Ok(v),
        Err(e) => Err(e),
    }
}

/// `SurfaceOver2DRangeSeries.__init__` after `SurfaceBaseSeries.__init__`.
#[pyfunction]
pub(crate) fn _surface2d_init<'py>(
    s: &B<'py>,
    expr: &B<'py>,
    rx: &B<'py>,
    ry: &B<'py>,
    label: &B<'py>,
) -> PyResult<()> {
    let py = s.py();
    let e = if expr.is_callable() {
        expr.clone()
    } else {
        root(py)?.getattr("sympify")?.call1((expr,))?
    };
    s.setattr("expr", e)?;
    s.setattr("ranges", PyList::new(py, [rx, ry])?)?;
    _set_surface_label(s, label)?;
    _post_init(s)?;
    s.setattr(
        "_xlim",
        PyTuple::new(py, [_range_float(s, 0, 1)?, _range_float(s, 0, 2)?])?,
    )?;
    s.setattr(
        "_ylim",
        PyTuple::new(py, [_range_float(s, 1, 1)?, _range_float(s, 1, 2)?])?,
    )?;
    Ok(())
}

/// The `nb_of_points_x`/`_u` setter (the source nests the rest of `n` as a
/// list).
#[pyfunction]
pub(crate) fn _set_n_first(s: &B<'_>, v: &B<'_>) -> PyResult<()> {
    let n = s.getattr("n")?;
    let rest = n.get_item(PySlice::new(s.py(), 1, isize::MAX, 1))?;
    s.setattr("n", PyList::new(s.py(), [v.clone(), rest])?)
}

/// The `nb_of_points_y`/`_v` setter.
#[pyfunction]
pub(crate) fn _set_n_second(s: &B<'_>, v: &B<'_>) -> PyResult<()> {
    let n = s.getattr("n")?;
    s.setattr(
        "n",
        PyList::new(s.py(), [n.get_item(0)?, v.clone(), n.get_item(2)?])?,
    )
}

fn pair<'py>(py: Python<'py>, a: B<'py>, b: B<'py>) -> PyResult<String> {
    Ok(PyTuple::new(py, [a, b])?.str()?.to_string())
}

/// `SurfaceOver2DRangeSeries.__str__`.
#[pyfunction]
pub(crate) fn _surface2d_str(s: &B<'_>) -> PyResult<String> {
    let py = s.py();
    let kind = if s.getattr("is_3Dsurface")?.is_truthy()? {
        "cartesian surface"
    } else {
        "contour"
    };
    let text = format!(
        "{kind}: {} for {} over {} and {} over {}",
        s.getattr("expr")?.str()?,
        s.getattr("var_x")?.str()?,
        pair(py, _range_float(s, 0, 1)?, _range_float(s, 0, 2)?)?,
        s.getattr("var_y")?.str()?,
        pair(py, _range_float(s, 1, 1)?, _range_float(s, 1, 2)?)?,
    );
    super::base::_str_helper(s, &text)
}

/// The evaluated results with NaN wherever they are complex.
fn real_results<'py>(s: &B<'py>) -> PyResult<Vec<B<'py>>> {
    let np = np(s.py())?;
    let mut out = Vec::new();
    for r in s.call_method0("_evaluate")?.try_iter()? {
        let r = r?;
        let re = np.getattr("real")?.call1((&r,))?;
        let im = np.getattr("imag")?.call1((&r,))?;
        let close = np
            .getattr("isclose")?
            .call1((&im, np.getattr("zeros_like")?.call1((&im,))?))?;
        re.set_item(np.getattr("invert")?.call1((close,))?, np.getattr("nan")?)?;
        out.push(re);
    }
    Ok(out)
}

fn lim<'py>(np: &Bound<'py, PyModule>, a: &B<'py>) -> PyResult<Bound<'py, PyTuple>> {
    PyTuple::new(
        a.py(),
        [
            np.getattr("amin")?.call1((a,))?,
            np.getattr("amax")?.call1((a,))?,
        ],
    )
}

/// `SurfaceOver2DRangeSeries.get_data(self)`.
#[pyfunction]
pub(crate) fn _surface2d_data<'py>(s: &B<'py>) -> PyResult<B<'py>> {
    let py = s.py();
    let np = np(py)?;
    let r = real_results(s)?;
    let (mut x, mut y, z) = (r[0].clone(), r[1].clone(), r[2].clone());
    if s.getattr("is_polar")?.is_truthy()? && s.getattr("is_3Dsurface")?.is_truthy()? {
        let rr = x.call_method0("copy")?;
        x = rr.mul(np.getattr("cos")?.call1((&y,))?)?;
        y = rr.mul(np.getattr("sin")?.call1((&y,))?)?;
    }
    s.setattr("_zlim", lim(&np, &z)?)?;
    s.call_method1("_apply_transform", (x, y, z))
}

/// `ParametricSurfaceSeries.__init__` after `SurfaceBaseSeries.__init__`.
#[pyfunction]
pub(crate) fn _psurface_init<'py>(
    s: &B<'py>,
    exprs: &Bound<'py, PyTuple>,
    ru: &B<'py>,
    rv: &B<'py>,
    label: &B<'py>,
    kw: &Bound<'py, PyDict>,
) -> PyResult<()> {
    let py = s.py();
    let sympify = root(py)?.getattr("sympify")?;
    let mut es = Vec::new();
    for (name, e) in ["expr_x", "expr_y", "expr_z"].iter().zip(exprs.iter()) {
        let c = if e.is_callable() {
            e
        } else {
            sympify.call1((e,))?
        };
        s.setattr(*name, &c)?;
        es.push(c);
    }
    s.setattr("expr", PyTuple::new(py, es)?)?;
    s.setattr("ranges", PyList::new(py, [ru, rv])?)?;
    let m = py.import("sympy_bela._sympy_bela.plotting.series")?;
    s.setattr(
        "color_func",
        kget(kw, "color_func", m.getattr("_color_z_uv")?)?,
    )?;
    _set_surface_label(s, label)?;
    _post_init(s)
}

/// `ParametricSurfaceSeries.__str__`.
#[pyfunction]
pub(crate) fn _psurface_str(s: &B<'_>) -> PyResult<String> {
    let py = s.py();
    let text = format!(
        "parametric cartesian surface: ({}, {}, {}) for {} over {} and {} over {}",
        s.getattr("expr_x")?.str()?,
        s.getattr("expr_y")?.str()?,
        s.getattr("expr_z")?.str()?,
        s.getattr("var_u")?.str()?,
        pair(py, _range_float(s, 0, 1)?, _range_float(s, 0, 2)?)?,
        s.getattr("var_v")?.str()?,
        pair(py, _range_float(s, 1, 1)?, _range_float(s, 1, 2)?)?,
    );
    super::base::_str_helper(s, &text)
}

/// `ParametricSurfaceSeries.get_data(self)`: x, y, z, then the u, v meshes.
#[pyfunction]
pub(crate) fn _psurface_data<'py>(s: &B<'py>) -> PyResult<B<'py>> {
    let py = s.py();
    let np = np(py)?;
    let r = real_results(s)?;
    s.setattr("_xlim", lim(&np, &r[2])?)?;
    s.setattr("_ylim", lim(&np, &r[3])?)?;
    s.setattr("_zlim", lim(&np, &r[4])?)?;
    s.call_method1(
        "_apply_transform",
        PyTuple::new(
            py,
            [
                r[2].clone(),
                r[3].clone(),
                r[4].clone(),
                r[0].clone(),
                r[1].clone(),
            ],
        )?,
    )
}

/// `ContourSeries.__init__` after `SurfaceOver2DRangeSeries.__init__`.
#[pyfunction]
pub(crate) fn _contour_init<'py>(s: &B<'py>, kw: &Bound<'py, PyDict>) -> PyResult<()> {
    let py = s.py();
    s.setattr("is_filled", kget2(kw, "is_filled", "fill", true)?)?;
    s.setattr("show_clabels", kget_bool(kw, "clabels", true)?)?;
    let inner = kget(kw, "rendering_kw", PyDict::new(py).into_any())?;
    s.setattr("rendering_kw", kget(kw, "contour_kw", inner)?)
}

pub(crate) fn fill(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(_color_z, m)?)?;
    m.add_function(wrap_pyfunction!(_color_z_uv, m)?)?;
    m.add_function(wrap_pyfunction!(_surface_init, m)?)?;
    m.add_function(wrap_pyfunction!(_set_surface_label, m)?)?;
    m.add_function(wrap_pyfunction!(_range_float, m)?)?;
    m.add_function(wrap_pyfunction!(_surface2d_init, m)?)?;
    m.add_function(wrap_pyfunction!(_set_n_first, m)?)?;
    m.add_function(wrap_pyfunction!(_set_n_second, m)?)?;
    m.add_function(wrap_pyfunction!(_surface2d_str, m)?)?;
    m.add_function(wrap_pyfunction!(_surface2d_data, m)?)?;
    m.add_function(wrap_pyfunction!(_psurface_init, m)?)?;
    m.add_function(wrap_pyfunction!(_psurface_str, m)?)?;
    m.add_function(wrap_pyfunction!(_psurface_data, m)?)?;
    m.add_function(wrap_pyfunction!(_contour_init, m)?)?;
    Ok(())
}
