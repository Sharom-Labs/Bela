//! The matplotlib backend's drawing: `MatplotlibBackend._create_figure`,
//! `get_segments`, `_process_series` and `PlotGrid._create_figure`. These
//! are matplotlib calls made exactly as SymPy makes them; the plotted data
//! itself comes from the (native) series.
use pyo3::exceptions::PyNotImplementedError;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyFloat, PyInt, PyList, PyTuple};

type B<'py> = Bound<'py, PyAny>;

fn kw<'py>(py: Python<'py>) -> Bound<'py, PyDict> {
    PyDict::new(py)
}

/// `_str_or_latex(label)`: LaTeX (inline) for SymPy objects, else `str`.
#[pyfunction]
pub(crate) fn _str_or_latex<'py>(label: &B<'py>) -> PyResult<B<'py>> {
    let py = label.py();
    let root = py.import("sympy_bela.sympy")?;
    if label.is_instance(&root.getattr("Basic")?)? {
        let k = kw(py);
        k.set_item("mode", "inline")?;
        return root.getattr("latex")?.call((label,), Some(&k));
    }
    Ok(label.str()?.into_any())
}

/// `set_spines(ax)` of `_create_figure`.
fn set_spines(ax: &B<'_>) -> PyResult<()> {
    let spines = ax.getattr("spines")?;
    spines
        .get_item("left")?
        .call_method1("set_position", ("zero",))?;
    spines
        .get_item("right")?
        .call_method1("set_color", ("none",))?;
    spines
        .get_item("bottom")?
        .call_method1("set_position", ("zero",))?;
    spines
        .get_item("top")?
        .call_method1("set_color", ("none",))?;
    ax.getattr("xaxis")?
        .call_method1("set_ticks_position", ("bottom",))?;
    ax.getattr("yaxis")?
        .call_method1("set_ticks_position", ("left",))?;
    Ok(())
}

fn any_3d(series: &B<'_>) -> PyResult<bool> {
    for s in series.try_iter()? {
        if s?.getattr("is_3D")?.is_truthy()? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// `MatplotlibBackend._create_figure(self)`.
#[pyfunction]
fn _mpl_create_figure(s: &B<'_>) -> PyResult<()> {
    let py = s.py();
    let series = s.getattr("_series")?;
    let grid_fig = s.getattr("_plotgrid_fig")?;
    if !grid_fig.is_none() {
        s.setattr("fig", grid_fig)?;
        let ax = s.getattr("_plotgrid_ax")?;
        s.setattr("ax", &ax)?;
        if !any_3d(&series)? {
            set_spines(&ax)?;
        }
        return Ok(());
    }
    let k = kw(py);
    k.set_item("figsize", s.getattr("size")?)?;
    let fig = s.getattr("plt")?.call_method("figure", (), Some(&k))?;
    s.setattr("fig", &fig)?;
    if any_3d(&series)? {
        let k = kw(py);
        k.set_item("projection", "3d")?;
        s.setattr("ax", fig.call_method("add_subplot", (1, 1, 1), Some(&k))?)?;
    } else {
        let ax = fig.call_method1("add_subplot", (1, 1, 1))?;
        s.setattr("ax", &ax)?;
        set_spines(&ax)?;
    }
    Ok(())
}

/// `MatplotlibBackend.get_segments(x, y, z=None)`: the segments of a
/// `LineCollection`.
#[pyfunction]
#[pyo3(signature = (x, y, z=None))]
fn _mpl_get_segments<'py>(x: &B<'py>, y: &B<'py>, z: Option<&B<'py>>) -> PyResult<B<'py>> {
    let py = x.py();
    let ma = py.import("numpy")?.getattr("ma")?;
    let (dim, points) = match z {
        Some(z) if !z.is_none() => (3, PyTuple::new(py, [x, y, z])?),
        _ => (2, PyTuple::new(py, [x, y])?),
    };
    let points = ma
        .call_method1("array", (points,))?
        .getattr("T")?
        .call_method1("reshape", (-1, 1, dim))?;
    let head = points.get_item(pyo3::types::PySlice::new(py, 0, -1, 1))?;
    let tail = points.get_item(pyo3::types::PySlice::new(py, 1, isize::MAX, 1))?;
    let k = kw(py);
    k.set_item("axis", 1)?;
    ma.call_method("concatenate", (PyList::new(py, [head, tail])?,), Some(&k))
}

/// `isinstance(c, (int, float)) or callable(c)`: a colour mapped through
/// the colormap rather than a fixed colour.
fn mapped_color(c: &B<'_>) -> bool {
    c.is_instance_of::<PyInt>() || c.is_instance_of::<PyFloat>() || c.is_callable()
}

/// `(min(lims[:, 0]), max(lims[:, 1]))` of the 3-D limits workaround.
fn bounds(lims: &[(f64, f64)]) -> (f64, f64) {
    let nan_min = |a: f64, b: f64| {
        if a.is_nan() || b.is_nan() {
            f64::NAN
        } else {
            a.min(b)
        }
    };
    let nan_max = |a: f64, b: f64| {
        if a.is_nan() || b.is_nan() {
            f64::NAN
        } else {
            a.max(b)
        }
    };
    let lo = lims.iter().map(|l| l.0).fold(f64::INFINITY, nan_min);
    let hi = lims.iter().map(|l| l.1).fold(f64::NEG_INFINITY, nan_max);
    (lo, hi)
}

fn lim_of(s: &B<'_>, name: &str) -> PyResult<(f64, f64)> {
    let l = s.getattr(name)?;
    Ok((l.get_item(0)?.extract()?, l.get_item(1)?.extract()?))
}

/// One series' artists.
fn draw_series<'py>(
    me: &B<'py>,
    s: &B<'py>,
    ax: &B<'py>,
    lims: &mut [Vec<(f64, f64)>; 3],
) -> PyResult<()> {
    let py = s.py();
    let flag = |n: &str| -> PyResult<bool> { s.getattr(n)?.is_truthy() };
    let collection_of = |segments: B<'py>, class: B<'py>| -> PyResult<()> {
        let collection = class.call1((segments,))?;
        collection.call_method1("set_array", (s.call_method0("get_color_array")?,))?;
        ax.call_method1("add_collection", (collection,))?;
        Ok(())
    };
    let labelled = |args: Bound<'py, PyTuple>| -> PyResult<()> {
        let k = kw(py);
        k.set_item("label", _str_or_latex(&s.getattr("label")?)?)?;
        k.set_item("color", s.getattr("line_color")?)?;
        ax.call_method("plot", args, Some(&k))?;
        Ok(())
    };
    let mut push_lims = || -> PyResult<()> {
        lims[0].push(lim_of(s, "_xlim")?);
        lims[1].push(lim_of(s, "_ylim")?);
        lims[2].push(lim_of(s, "_zlim")?);
        Ok(())
    };
    if flag("is_2Dline")? {
        let data = s.call_method0("get_data")?;
        let (x, y) = (data.get_item(0)?, data.get_item(1)?);
        if mapped_color(&s.getattr("line_color")?) {
            let segments = _mpl_get_segments(&x, &y, None)?;
            collection_of(segments, me.getattr("LineCollection")?)?;
        } else {
            labelled(PyTuple::new(py, [x, y])?)?;
        }
    } else if flag("is_contour")? {
        let data = s.call_method0("get_data")?;
        ax.call_method1(
            "contour",
            PyTuple::new(py, data.try_iter()?.collect::<PyResult<Vec<_>>>()?)?,
        )?;
    } else if flag("is_3Dline")? {
        let data = s.call_method0("get_data")?;
        let (x, y, z) = (data.get_item(0)?, data.get_item(1)?, data.get_item(2)?);
        if mapped_color(&s.getattr("line_color")?) {
            let art3d = py.import("mpl_toolkits.mplot3d.art3d")?;
            let segments = _mpl_get_segments(&x, &y, Some(&z))?;
            collection_of(segments, art3d.getattr("Line3DCollection")?)?;
        } else {
            labelled(PyTuple::new(py, [x, y, z])?)?;
        }
        push_lims()?;
    } else if flag("is_3Dsurface")? {
        let data = s.call_method0("get_data")?;
        let (x, y, z) = (data.get_item(0)?, data.get_item(1)?, data.get_item(2)?);
        let cm = me.getattr("cm")?;
        let jet = cm.getattr("jet")?;
        let cmap = cm.getattr("viridis").unwrap_or(jet);
        let k = kw(py);
        k.set_item("cmap", cmap)?;
        k.set_item("rstride", 1)?;
        k.set_item("cstride", 1)?;
        k.set_item("linewidth", 0.1)?;
        let collection = ax.call_method("plot_surface", (x, y, z), Some(&k))?;
        let color = s.getattr("surface_color")?;
        if mapped_color(&color) {
            let arr = s.call_method0("get_color_array")?;
            let arr = arr.call_method1("reshape", (arr.getattr("size")?,))?;
            collection.call_method1("set_array", (arr,))?;
        } else {
            collection.call_method1("set_color", (color,))?;
        }
        push_lims()?;
    } else if flag("is_implicit")? {
        let points = s.call_method0("get_data")?;
        if points.len()? == 2 {
            let xy = super::backend::_matplotlib_list(&points.get_item(0)?)?;
            let k = kw(py);
            k.set_item("facecolor", s.getattr("line_color")?)?;
            k.set_item("edgecolor", "None")?;
            ax.call_method("fill", (xy.get_item(0)?, xy.get_item(1)?), Some(&k))?;
        } else {
            let colormap = me
                .getattr("matplotlib")?
                .getattr("colors")?
                .getattr("ListedColormap")?
                .call1((PyList::new(
                    py,
                    [
                        "white".into_pyobject(py)?.into_any(),
                        s.getattr("line_color")?,
                    ],
                )?,))?;
            let (xa, ya, za, kind) = (
                points.get_item(0)?,
                points.get_item(1)?,
                points.get_item(2)?,
                points.get_item(3)?,
            );
            let k = kw(py);
            k.set_item("cmap", colormap)?;
            let method = if kind.eq("contour")? {
                "contour"
            } else {
                "contourf"
            };
            ax.call_method(method, (xa, ya, za), Some(&k))?;
        }
    } else if flag("is_generic")? {
        let kind = s.getattr("type")?;
        let args = PyTuple::new(
            py,
            s.getattr("args")?
                .try_iter()?
                .collect::<PyResult<Vec<_>>>()?,
        )?;
        let rkw = PyDict::new(py);
        rkw.call_method1("update", (s.getattr("rendering_kw")?,))?;
        if kind.eq("markers")? {
            ax.call_method("plot", args, Some(&rkw))?;
        } else if kind.eq("annotations")? {
            ax.call_method("annotate", args, Some(&rkw))?;
        } else if kind.eq("fill")? {
            ax.call_method("fill_between", args, Some(&rkw))?;
        } else if kind.eq("rectangles")? {
            let rect = me
                .getattr("matplotlib")?
                .getattr("patches")?
                .getattr("Rectangle")?
                .call(args, Some(&rkw))?;
            ax.call_method1("add_patch", (rect,))?;
        }
    } else {
        return Err(PyNotImplementedError::new_err(format!(
            "{} is not supported in the SymPy plotting module with matplotlib backend. Please report this issue.",
            ax.str()?
        )));
    }
    Ok(())
}

/// `MatplotlibBackend._process_series(self, series, ax)`.
#[pyfunction]
fn _mpl_process_series<'py>(me: &B<'py>, series: &B<'py>, ax: &B<'py>) -> PyResult<()> {
    let py = me.py();
    let mut lims: [Vec<(f64, f64)>; 3] = [vec![], vec![], vec![]];
    for s in series.try_iter()? {
        draw_series(me, &s?, ax, &mut lims)?;
    }
    let axes3d = py.import("mpl_toolkits.mplot3d")?.getattr("Axes3D")?;
    let is3d = ax.is_instance(&axes3d)?;
    if !is3d {
        let k = kw(py);
        k.set_item("scalex", ax.call_method0("get_autoscalex_on")?)?;
        k.set_item("scaley", ax.call_method0("get_autoscaley_on")?)?;
        ax.call_method("autoscale_view", (), Some(&k))?;
    } else {
        for (l, setter) in lims.iter().zip(["set_xlim", "set_ylim", "set_zlim"]) {
            if l.is_empty() {
                ax.call_method1(setter, (PyList::new(py, [0, 1])?,))?;
            } else {
                ax.call_method1(setter, (bounds(l),))?;
            }
        }
    }
    let opt = |n: &str| me.getattr(n);
    // The order of these is important.
    let xscale = opt("xscale")?;
    if xscale.is_truthy()? && !is3d {
        ax.call_method1("set_xscale", (xscale,))?;
    }
    let yscale = opt("yscale")?;
    if yscale.is_truthy()? && !is3d {
        ax.call_method1("set_yscale", (yscale,))?;
    }
    let version = opt("matplotlib")?.getattr("__version__")?;
    if !is3d || version.ge("1.2.0")? {
        ax.call_method1("set_autoscale_on", (opt("autoscale")?,))?;
    }
    let center = opt("axis_center")?;
    if center.is_truthy()? {
        let spines = ax.getattr("spines")?;
        let place = |side: &str, pos: B<'py>| -> PyResult<()> {
            spines
                .get_item(side)?
                .call_method1("set_position", (pos,))?;
            Ok(())
        };
        let data = |v: B<'py>| -> PyResult<B<'py>> {
            Ok(PyTuple::new(py, ["data".into_pyobject(py)?.into_any(), v])?.into_any())
        };
        if is3d {
        } else if center.eq("center")? {
            place("left", "center".into_pyobject(py)?.into_any())?;
            place("bottom", "center".into_pyobject(py)?.into_any())?;
        } else if center.eq("auto")? {
            let pos = |lim: B<'py>| -> PyResult<B<'py>> {
                let (lo, hi) = (lim.get_item(0)?, lim.get_item(1)?);
                if lo.mul(hi)?.le(0)? {
                    data(PyInt::new(py, 0).into_any())
                } else {
                    Ok("center".into_pyobject(py)?.into_any())
                }
            };
            let left = pos(ax.call_method0("get_xlim")?)?;
            let bottom = pos(ax.call_method0("get_ylim")?)?;
            place("left", left)?;
            place("bottom", bottom)?;
        } else {
            place("left", data(center.get_item(0)?)?)?;
            place("bottom", data(center.get_item(1)?)?)?;
        }
    }
    if !opt("axis")?.is_truthy()? {
        ax.call_method0("set_axis_off")?;
    }
    let legend = opt("legend")?;
    if legend.is_truthy()? && ax.call_method0("legend")?.is_truthy()? {
        ax.getattr("legend_")?
            .call_method1("set_visible", (legend,))?;
    }
    let margin = opt("margin")?;
    if margin.is_truthy()? {
        ax.call_method1("set_xmargin", (&margin,))?;
        ax.call_method1("set_ymargin", (&margin,))?;
    }
    let title = opt("title")?;
    if title.is_truthy()? {
        ax.call_method1("set_title", (title,))?;
    }
    let label = |name: &str, setter: &str, position: (i32, i32)| -> PyResult<()> {
        let l = opt(name)?;
        if l.is_truthy()? {
            let k = kw(py);
            k.set_item("position", position)?;
            ax.call_method(setter, (_str_or_latex(&l)?,), Some(&k))?;
        }
        Ok(())
    };
    label("xlabel", "set_xlabel", (1, 0))?;
    label("ylabel", "set_ylabel", (0, 1))?;
    if is3d {
        label("zlabel", "set_zlabel", (0, 1))?;
    }
    // xlim and ylim are set last so that the limits aren't altered later.
    let xlim = opt("xlim")?;
    if xlim.is_truthy()? {
        ax.call_method1("set_xlim", (xlim,))?;
    }
    let ylim = opt("ylim")?;
    if ylim.is_truthy()? {
        ax.call_method1("set_ylim", (ylim,))?;
    }
    opt("ax")?.call_method1("set_aspect", (opt("aspect")?,))?;
    Ok(())
}

/// `PlotGrid._create_figure(self)`.
#[pyfunction]
fn _grid_create_figure(s: &B<'_>) -> PyResult<()> {
    let py = s.py();
    let mpl = s.getattr("matplotlib")?;
    let gs = mpl
        .getattr("gridspec")?
        .getattr("GridSpec")?
        .call1((s.getattr("nrows")?, s.getattr("ncolumns")?))?;
    let args = s.getattr("args")?;
    let nargs = args.len()?;
    let range = py.import("builtins")?.getattr("range")?;
    let mut mapping = Vec::new();
    let mut c = 0;
    for i in range.call1((s.getattr("nrows")?,))?.try_iter()? {
        let i = i?;
        for j in range.call1((s.getattr("ncolumns")?,))?.try_iter()? {
            if c < nargs {
                mapping.push((gs.get_item((&i, j?))?, args.get_item(c)?));
            }
            c += 1;
        }
    }
    let k = kw(py);
    let size = s.getattr("size")?;
    if size.is_truthy()? {
        k.set_item("figsize", size)?;
    }
    let fig = mpl.getattr("pyplot")?.call_method("figure", (), Some(&k))?;
    s.setattr("_fig", &fig)?;
    for (spec, p) in mapping {
        let k = kw(py);
        let series = p.getattr("_series")?;
        if series.len()? > 0 && series.get_item(0)?.getattr("is_3D")?.is_truthy()? {
            k.set_item("projection", "3d")?;
        }
        let cur = fig.call_method("add_subplot", (spec,), Some(&k))?;
        p.setattr("_plotgrid_fig", &fig)?;
        p.setattr("_plotgrid_ax", cur)?;
        p.call_method0("process_series")?;
    }
    Ok(())
}

pub(crate) fn fill(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(_str_or_latex, m)?)?;
    m.add_function(wrap_pyfunction!(_mpl_create_figure, m)?)?;
    m.add_function(wrap_pyfunction!(_mpl_get_segments, m)?)?;
    m.add_function(wrap_pyfunction!(_mpl_process_series, m)?)?;
    m.add_function(wrap_pyfunction!(_grid_create_figure, m)?)?;
    Ok(())
}
