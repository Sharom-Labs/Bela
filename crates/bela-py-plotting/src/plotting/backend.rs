//! `sympy.plotting.backends`: the `Plot` base (series container, axis
//! options, generic data), the text backend, the matplotlib backend's
//! set-up, and `PlotGrid`.
use pyo3::exceptions::{PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyFloat, PyList, PyTuple};

type B<'py> = Bound<'py, PyAny>;

fn base_module(py: Python<'_>) -> PyResult<Bound<'_, PyModule>> {
    py.import("sympy_bela.plotting.backends.base_backend")
}

/// Whether plots are shown (`unset_show()` turns this off for tests).
fn showing(py: Python<'_>) -> PyResult<bool> {
    base_module(py)?.getattr("_show")?.is_truthy()
}

// `unset_show()`.
// Python docstring: SymPy's (see the bela-docs crate).
#[doc = bela_docs::sympy__plotting__backends__base_backend__unset_show!()]
#[pyfunction]
fn unset_show(py: Python<'_>) -> PyResult<()> {
    base_module(py)?.setattr("_show", false)
}

fn deprecation(py: Python<'_>, attr: &str) -> PyResult<()> {
    let kw = PyDict::new(py);
    kw.set_item("deprecated_since_version", "1.13")?;
    kw.set_item(
        "active_deprecations_target",
        "deprecated-markers-annotations-fill-rectangles",
    )?;
    kw.set_item("stacklevel", 3)?;
    py.import("sympy_bela.utilities.exceptions")?.getattr("sympy_deprecation_warning")?.call(
        (format!(
            "The `{attr}` property is deprecated. The `{attr}` keyword argument should be passed to a plotting function, which generates the appropriate data series. If needed, index the plot object to retrieve a specific data series."
        ),),
        Some(&kw),
    )?;
    Ok(())
}

/// `_create_generic_data_series(**kwargs)`.
#[pyfunction]
#[pyo3(signature = (**kwargs))]
fn _create_generic_data_series<'py>(
    py: Python<'py>,
    kwargs: Option<&Bound<'py, PyDict>>,
) -> PyResult<Bound<'py, PyList>> {
    let gds = py
        .import("sympy_bela.plotting.series")?
        .getattr("GenericDataSeries")?;
    let series = PyList::empty(py);
    for kw in ["annotations", "markers", "fill", "rectangles"] {
        let mut dicts = match kwargs {
            Some(k) => k.call_method1("pop", (kw, PyList::empty(py)))?,
            None => PyList::empty(py).into_any(),
        };
        if dicts.is_none() {
            dicts = PyList::empty(py).into_any();
        }
        if dicts.is_instance_of::<PyDict>() {
            dicts = PyList::new(py, [dicts])?.into_any();
        }
        for d in dicts.try_iter()? {
            let d = d?.cast_into::<PyDict>()?;
            let args = d.call_method1("pop", ("args", PyList::empty(py)))?;
            let mut all = vec![pyo3::types::PyString::new(py, kw).into_any()];
            all.extend(args.try_iter()?.collect::<PyResult<Vec<_>>>()?);
            series.append(gds.call(PyTuple::new(py, all)?, Some(&d))?)?;
        }
    }
    Ok(series)
}

/// `Plot.__init__(self, *args, title=None, ...)`; `opts` holds the keyword
/// options with their defaults filled in.
#[pyfunction]
fn _plot_init<'py>(
    s: &B<'py>,
    args: &Bound<'py, PyTuple>,
    opts: &Bound<'py, PyDict>,
) -> PyResult<()> {
    let py = s.py();
    let get = |k: &str| -> PyResult<B<'py>> {
        Ok(opts
            .get_item(k)?
            .unwrap_or_else(|| py.None().into_bound(py)))
    };
    for k in [
        "title",
        "xlabel",
        "ylabel",
        "zlabel",
        "aspect_ratio",
        "axis_center",
        "axis",
        "xscale",
        "yscale",
        "legend",
        "autoscale",
        "margin",
    ] {
        s.setattr(k, get(k)?)?;
    }
    for k in ["annotations", "markers", "rectangles", "fill"] {
        s.setattr(format!("_{k}").as_str(), get(k)?)?;
    }
    let series = PyList::new(py, args.iter())?;
    let kw = PyDict::new(py);
    for k in ["annotations", "markers", "rectangles", "fill"] {
        kw.set_item(k, get(k)?)?;
    }
    for g in _create_generic_data_series(py, Some(&kw))?.iter() {
        series.append(g)?;
    }
    s.setattr("_series", series)?;
    let check = |name: &str| -> PyResult<()> {
        s.setattr(name, py.None())?;
        let t = get(name)?;
        if !t.is_truthy()? {
            return Ok(());
        }
        let items: Vec<B<'py>> = t.try_iter()?.collect::<PyResult<_>>()?;
        let attr = |i: &B<'py>, a: &str| -> PyResult<bool> {
            match i.getattr(a) {
                Ok(v) => v.is_truthy(),
                Err(_) => Ok(true),
            }
        };
        let mut real = true;
        for i in &items {
            real &= attr(i, "is_real")?;
        }
        if !real {
            return Err(PyValueError::new_err(format!(
                "All numbers from {name}={} must be real",
                t.str()?
            )));
        }
        let mut finite = true;
        for i in &items {
            finite &= attr(i, "is_finite")?;
        }
        if !finite {
            return Err(PyValueError::new_err(format!(
                "All numbers from {name}={} must be finite",
                t.str()?
            )));
        }
        let float = py.get_type::<PyFloat>();
        s.setattr(
            name,
            PyTuple::new(
                py,
                [
                    float.call1((t.get_item(0)?,))?,
                    float.call1((t.get_item(1)?,))?,
                ],
            )?,
        )
    };
    check("xlim")?;
    check("ylim")?;
    check("size")
}

/// `Plot.__str__`.
#[pyfunction]
fn _plot_str(s: &B<'_>) -> PyResult<String> {
    let mut lines = vec!["Plot object containing:".to_owned()];
    let parts: Vec<String> = s
        .getattr("_series")?
        .try_iter()?
        .enumerate()
        .map(|(i, x)| Ok(format!("[{i}]: {}", x?.str()?)))
        .collect::<PyResult<_>>()?;
    lines.push(parts.join("\n"));
    Ok(lines.join("\n"))
}

/// `Plot.__setitem__(self, index, *args)` (the source stores the args tuple).
#[pyfunction]
#[pyo3(signature = (s, index, *args))]
fn _plot_setitem(s: &B<'_>, index: &B<'_>, args: &Bound<'_, PyTuple>) -> PyResult<()> {
    let base = s
        .py()
        .import("sympy_bela.plotting.series")?
        .getattr("BaseSeries")?;
    if args.len() == 1 && args.get_item(0)?.is_instance(&base)? {
        s.getattr("_series")?.set_item(index, args)?;
    }
    Ok(())
}

/// `Plot.append(self, arg)`.
#[pyfunction]
fn _plot_append(s: &B<'_>, arg: &B<'_>) -> PyResult<()> {
    let base = s
        .py()
        .import("sympy_bela.plotting.series")?
        .getattr("BaseSeries")?;
    if !arg.is_instance(&base)? {
        return Err(PyTypeError::new_err(
            "Must specify element of plot to append.",
        ));
    }
    s.getattr("_series")?.call_method1("append", (arg,))?;
    Ok(())
}

/// `Plot.extend(self, arg)`.
#[pyfunction]
fn _plot_extend(s: &B<'_>, arg: &B<'_>) -> PyResult<()> {
    let py = s.py();
    let plot = base_module(py)?.getattr("Plot")?;
    let series = s.getattr("_series")?;
    if arg.is_instance(&plot)? {
        series.call_method1("extend", (arg.getattr("_series")?,))?;
    } else if py
        .import("sympy_bela.utilities.iterables")?
        .getattr("is_sequence")?
        .call1((arg,))?
        .is_truthy()?
    {
        series.call_method1("extend", (arg,))?;
    } else {
        return Err(PyTypeError::new_err(
            "Expecting Plot or sequence of BaseSeries",
        ));
    }
    Ok(())
}

/// The deprecated `markers`/`annotations`/`rectangles`/`fill` getter.
#[pyfunction]
fn _plot_generic_get<'py>(s: &B<'py>, name: &str) -> PyResult<B<'py>> {
    deprecation(s.py(), name)?;
    s.getattr(format!("_{name}").as_str())
}

/// The deprecated `markers`/`annotations`/`rectangles`/`fill` setter.
#[pyfunction]
fn _plot_generic_set(s: &B<'_>, name: &str, v: &B<'_>) -> PyResult<()> {
    let py = s.py();
    deprecation(py, name)?;
    let kw = PyDict::new(py);
    kw.set_item(name, v)?;
    s.getattr("_series")?
        .call_method1("extend", (_create_generic_data_series(py, Some(&kw))?,))?;
    s.setattr(format!("_{name}").as_str(), v)
}

/// `TextBackend.show(self)`.
#[pyfunction]
fn _text_show(s: &B<'_>) -> PyResult<()> {
    let py = s.py();
    if !showing(py)? {
        return Ok(());
    }
    let series = s.getattr("_series")?;
    if series.len()? != 1 {
        return Err(PyValueError::new_err(
            "The TextBackend supports only one graph per Plot.",
        ));
    }
    let ser = series.get_item(0)?;
    if !ser.is_instance(
        &py.import("sympy_bela.plotting.series")?
            .getattr("LineOver1DRangeSeries")?,
    )? {
        return Err(PyValueError::new_err(
            "The TextBackend supports only expressions over a 1D range",
        ));
    }
    py.import("sympy_bela.plotting.textplot")?
        .getattr("textplot")?
        .call1((
            ser.getattr("expr")?,
            ser.getattr("start")?,
            ser.getattr("end")?,
        ))?;
    Ok(())
}

/// matplotlib with its `pyplot`, `cm` and `collections` submodules, or
/// None when it is missing, older than 1.1.0 or fails to load (SymPy's
/// optional `import_module` of it).
pub(crate) fn matplotlib<'py>(py: Python<'py>) -> PyResult<B<'py>> {
    let none = py.None().into_bound(py);
    let soft = |e: &PyErr| {
        e.is_instance_of::<pyo3::exceptions::PyImportError>(py)
            || e.is_instance_of::<pyo3::exceptions::PyRuntimeError>(py)
    };
    let m = match py.import("matplotlib") {
        Ok(m) => m,
        Err(e) if soft(&e) => return Ok(none),
        Err(e) => return Err(e),
    };
    for sub in ["pyplot", "cm", "collections"] {
        match py.import(format!("matplotlib.{sub}").as_str()) {
            Ok(_) => {}
            Err(e) if soft(&e) => return Ok(none),
            Err(e) => return Err(e),
        }
    }
    if let Ok(parse) = py
        .import("packaging.version")
        .and_then(|v| v.getattr("parse"))
        && parse
            .call1((m.getattr("__version__")?,))?
            .lt(parse.call1(("1.1.0",))?)?
    {
        return Ok(none);
    }
    Ok(m.into_any())
}

/// `MatplotlibBackend.__init__` after `Plot.__init__`.
#[pyfunction]
fn _mpl_init<'py>(s: &B<'py>, kwargs: &Bound<'py, PyDict>) -> PyResult<()> {
    let py = s.py();
    let mpl = matplotlib(py)?;
    s.setattr("matplotlib", &mpl)?;
    s.setattr("plt", mpl.getattr("pyplot")?)?;
    s.setattr("cm", mpl.getattr("cm")?)?;
    s.setattr(
        "LineCollection",
        mpl.getattr("collections")?.getattr("LineCollection")?,
    )?;
    let aspect = kwargs
        .get_item("aspect_ratio")?
        .unwrap_or_else(|| pyo3::types::PyString::new(py, "auto").into_any());
    let aspect = if aspect.ne("auto")? {
        let f = py.get_type::<PyFloat>();
        f.call1((aspect.get_item(1)?,))?.div(aspect.get_item(0)?)?
    } else {
        aspect
    };
    s.setattr("aspect", aspect)?;
    s.setattr(
        "_plotgrid_fig",
        kwargs.call_method1("pop", ("fig", py.None()))?,
    )?;
    s.setattr(
        "_plotgrid_ax",
        kwargs.call_method1("pop", ("ax", py.None()))?,
    )?;
    Ok(())
}

/// `MatplotlibBackend.show(self)`.
#[pyfunction]
fn _mpl_show(s: &B<'_>) -> PyResult<()> {
    s.call_method0("process_series")?;
    if showing(s.py())? {
        s.getattr("fig")?.call_method0("tight_layout")?;
        s.getattr("plt")?.call_method0("show")?;
    } else {
        s.call_method0("close")?;
    }
    Ok(())
}

// `_matplotlib_list(interval_list)`: the `fill` outlines of rectangles.
// Python docstring: SymPy's (see the bela-docs crate).
#[doc = bela_docs::sympy__plotting__backends__matplotlibbackend__matplotlib___matplotlib_list!()]
#[pyfunction]
pub(crate) fn _matplotlib_list<'py>(interval_list: &B<'py>) -> PyResult<Bound<'py, PyTuple>> {
    let py = interval_list.py();
    let (xs, ys) = (PyList::empty(py), PyList::empty(py));
    if interval_list.len()? > 0 {
        for iv in interval_list.try_iter()? {
            let iv = iv?;
            let (x, y) = (iv.get_item(0)?, iv.get_item(1)?);
            let (xs0, xe) = (x.getattr("start")?, x.getattr("end")?);
            let (ys0, ye) = (y.getattr("start")?, y.getattr("end")?);
            for v in [&xs0, &xs0, &xe, &xe] {
                xs.append(v)?;
            }
            xs.append(py.None())?;
            for v in [&ys0, &ye, &ye, &ys0] {
                ys.append(v)?;
            }
            ys.append(py.None())?;
        }
    } else {
        for _ in 0..4 {
            xs.append(py.None())?;
            ys.append(py.None())?;
        }
    }
    PyTuple::new(py, [xs, ys])
}

/// `PlotGrid.__init__(self, nrows, ncolumns, *args, show=True, size=None)`.
#[pyfunction]
fn _grid_init<'py>(
    s: &B<'py>,
    nrows: &B<'py>,
    ncolumns: &B<'py>,
    args: &Bound<'py, PyTuple>,
    show: bool,
    size: &B<'py>,
) -> PyResult<()> {
    let py = s.py();
    let mpl = matplotlib(py)?;
    s.setattr("matplotlib", &mpl)?;
    s.setattr("nrows", nrows)?;
    s.setattr("ncolumns", ncolumns)?;
    let series = PyList::empty(py);
    for a in args.iter() {
        series.append(a.getattr("_series")?)?;
    }
    s.setattr("_series", series)?;
    s.setattr("_fig", py.None())?;
    s.setattr("args", args)?;
    s.setattr("size", size)?;
    if show && mpl.is_truthy()? {
        s.call_method0("show")?;
    }
    Ok(())
}

/// `PlotGrid.__str__`.
#[pyfunction]
fn _grid_str(s: &B<'_>) -> PyResult<String> {
    let parts: Vec<String> = s
        .getattr("args")?
        .try_iter()?
        .enumerate()
        .map(|(i, p)| Ok(format!("Plot[{i}]:{}", p?.str()?)))
        .collect::<PyResult<_>>()?;
    Ok(format!("PlotGrid object containing:\n{}", parts.join("\n")))
}

/// `PlotGrid.show(self)`.
#[pyfunction]
fn _grid_show(s: &B<'_>) -> PyResult<()> {
    if showing(s.py())? {
        s.getattr("fig")?.call_method0("tight_layout")?;
        s.getattr("matplotlib")?
            .getattr("pyplot")?
            .call_method0("show")?;
    } else {
        s.call_method0("close")?;
    }
    Ok(())
}

pub(crate) fn fill(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(unset_show, m)?)?;
    m.add_function(wrap_pyfunction!(_create_generic_data_series, m)?)?;
    m.add_function(wrap_pyfunction!(_plot_init, m)?)?;
    m.add_function(wrap_pyfunction!(_plot_str, m)?)?;
    m.add_function(wrap_pyfunction!(_plot_setitem, m)?)?;
    m.add_function(wrap_pyfunction!(_plot_append, m)?)?;
    m.add_function(wrap_pyfunction!(_plot_extend, m)?)?;
    m.add_function(wrap_pyfunction!(_plot_generic_get, m)?)?;
    m.add_function(wrap_pyfunction!(_plot_generic_set, m)?)?;
    m.add_function(wrap_pyfunction!(_text_show, m)?)?;
    m.add_function(wrap_pyfunction!(_mpl_init, m)?)?;
    super::mpl::fill(m)?;
    m.add_function(wrap_pyfunction!(_mpl_show, m)?)?;
    m.add_function(wrap_pyfunction!(_matplotlib_list, m)?)?;
    m.add_function(wrap_pyfunction!(_grid_init, m)?)?;
    m.add_function(wrap_pyfunction!(_grid_str, m)?)?;
    m.add_function(wrap_pyfunction!(_grid_show, m)?)?;
    Ok(())
}
