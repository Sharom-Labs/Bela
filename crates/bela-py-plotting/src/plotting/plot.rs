//! `sympy.plotting.plot` and `plot_implicit`: the plotting functions turn
//! their arguments into data series and hand them to a backend.
use pyo3::exceptions::{PyNotImplementedError, PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList, PySet, PyString, PyTuple, PyType};

use super::utils::{_check_arguments, _plot_sympify};

type B<'py> = Bound<'py, PyAny>;

fn root(py: Python<'_>) -> PyResult<Bound<'_, PyModule>> {
    py.import("sympy_bela.sympy")
}

fn series_cls<'py>(py: Python<'py>, name: &str) -> PyResult<B<'py>> {
    py.import("sympy_bela.plotting.series")?.getattr(name)
}

/// `_process_summations(sum_bound, *args)`: infinite summation bounds
/// replaced by `±sum_bound`.
#[pyfunction]
#[pyo3(signature = (sum_bound, *args))]
fn _process_summations<'py>(
    sum_bound: i64,
    args: &Bound<'py, PyTuple>,
) -> PyResult<Bound<'py, PyList>> {
    let py = args.py();
    let r = root(py)?;
    let sum = r.getattr("Sum")?;
    let args = PyList::new(py, args.iter())?;
    let mut expr = args.get_item(0)?;
    let new_bound = |t: B<'py>| -> PyResult<B<'py>> {
        if !t.getattr("is_number")?.is_truthy()? || t.getattr("is_finite")?.is_truthy()? {
            return Ok(t);
        }
        let positive = r.getattr("sign")?.call1((&t,))?.ge(0)?;
        Ok(if positive { sum_bound } else { -sum_bound }
            .into_pyobject(py)?
            .into_any())
    };
    let found = expr.call_method1("atoms", (&sum,))?;
    let mut targets = Vec::new();
    for t in found.try_iter()? {
        let t = t?;
        let targs: Vec<B<'py>> = t.getattr("args")?.try_iter()?.collect::<PyResult<_>>()?;
        let mut infinite = false;
        for a in &targs[1..] {
            infinite |= !a.get_item(1)?.getattr("is_finite")?.is_truthy()?
                || !a.get_item(2)?.getattr("is_finite")?.is_truthy()?;
        }
        if infinite {
            targets.push((t, targs));
        }
    }
    for (t, targs) in targets {
        let mut new_args = vec![targs[0].clone()];
        for a in &targs[1..] {
            new_args.push(
                PyTuple::new(
                    py,
                    [
                        a.get_item(0)?,
                        new_bound(a.get_item(1)?)?,
                        new_bound(a.get_item(2)?)?,
                    ],
                )?
                .into_any(),
            );
        }
        let s = sum.call1(PyTuple::new(py, new_args)?)?;
        expr = expr.call_method1("subs", (t, s))?;
    }
    args.set_item(0, expr)?;
    Ok(args)
}

/// `_build_line_series(*args, **kwargs)`.
fn build_line_series<'py>(
    py: Python<'py>,
    plot_expr: &Bound<'py, PyList>,
    kwargs: &Bound<'py, PyDict>,
) -> PyResult<Vec<B<'py>>> {
    let int = py.import("builtins")?.getattr("int")?;
    let bound: i64 = int
        .call1((kwargs
            .get_item("sum_bound")?
            .unwrap_or_else(|| 1000i64.into_pyobject(py).expect("int").into_any()),))?
        .extract()?;
    let cls = series_cls(py, "LineOver1DRangeSeries")?;
    let mut out = Vec::new();
    for arg in plot_expr.iter() {
        let kw = kwargs.copy()?;
        let rkw = arg.get_item(3)?;
        if !rkw.is_none() {
            kw.set_item("rendering_kw", rkw)?;
        }
        let mut items: Vec<B<'py>> = arg.try_iter()?.collect::<PyResult<_>>()?;
        if !items[0].is_callable() {
            items = _process_summations(bound, &PyTuple::new(py, &items)?)?
                .iter()
                .collect();
        }
        items.pop();
        out.push(cls.call(PyTuple::new(py, items)?, Some(&kw))?);
    }
    Ok(out)
}

/// `_create_series(series_type, plot_expr, **kwargs)`.
fn create_series<'py>(
    cls: &B<'py>,
    plot_expr: &Bound<'py, PyList>,
    kwargs: &Bound<'py, PyDict>,
) -> PyResult<Vec<B<'py>>> {
    let py = cls.py();
    let mut out = Vec::new();
    for args in plot_expr.iter() {
        let kw = kwargs.copy()?;
        let mut items: Vec<B<'py>> = args.try_iter()?.collect::<PyResult<_>>()?;
        let last = items.pop().expect("rendering keywords");
        if !last.is_none() {
            kw.set_item("rendering_kw", last)?;
        }
        out.push(cls.call(PyTuple::new(py, items)?, Some(&kw))?);
    }
    Ok(out)
}

/// `_set_labels(series, labels, rendering_kw)`.
fn set_labels<'py>(series: &[B<'py>], labels: &B<'py>, rendering_kw: &B<'py>) -> PyResult<()> {
    let py = labels.py();
    let mut labels: Vec<B<'py>> =
        if labels.is_instance_of::<PyList>() || labels.is_instance_of::<PyTuple>() {
            labels.try_iter()?.collect::<PyResult<_>>()?
        } else {
            vec![labels.clone()]
        };
    if !labels.is_empty() {
        if labels.len() == 1 && series.len() > 1 {
            labels = vec![labels[0].clone(); series.len()];
        }
        if series.len() != labels.len() {
            return Err(PyValueError::new_err(format!(
                "The number of labels must be equal to the number of expressions being plotted.\nReceived {} expressions and {} labels",
                series.len(),
                labels.len()
            )));
        }
        for (s, l) in series.iter().zip(&labels) {
            s.setattr("label", l)?;
        }
    }
    if rendering_kw.is_truthy()? {
        let mut rk: Vec<B<'py>> = if rendering_kw.is_instance_of::<PyDict>() {
            vec![rendering_kw.clone()]
        } else {
            rendering_kw.try_iter()?.collect::<PyResult<_>>()?
        };
        if rk.len() == 1 {
            rk = vec![rk[0].clone(); series.len()];
        } else if series.len() != rk.len() {
            return Err(PyValueError::new_err(format!(
                "The number of rendering dictionaries must be equal to the number of expressions being plotted.\nReceived {} expressions and {} labels",
                series.len(),
                labels.len()
            )));
        }
        for (s, r) in series.iter().zip(&rk) {
            s.setattr("rendering_kw", r)?;
        }
    }
    let _ = py;
    Ok(())
}

// `plot_factory(*args, **kwargs)`: the backend instance for the series.
#[doc = ""]
#[pyfunction]
#[pyo3(signature = (*args, **kwargs))]
fn plot_factory<'py>(
    args: &Bound<'py, PyTuple>,
    kwargs: Option<&Bound<'py, PyDict>>,
) -> PyResult<B<'py>> {
    let py = args.py();
    let kwargs = match kwargs {
        Some(k) => k.clone(),
        None => PyDict::new(py),
    };
    let backend = kwargs.call_method1("pop", ("backend", "default"))?;
    let plot_mod = py.import("sympy_bela.plotting.plot")?;
    if backend.is_instance_of::<PyString>() {
        if backend.eq("default")? {
            let mpl = super::backend::matplotlib(py)?;
            let name = if mpl.is_truthy()? {
                "MatplotlibBackend"
            } else {
                "TextBackend"
            };
            return plot_mod.getattr(name)?.call(args, Some(&kwargs));
        }
        return plot_mod
            .getattr("plot_backends")?
            .get_item(&backend)?
            .call(args, Some(&kwargs));
    }
    let plot = plot_mod.getattr("Plot")?;
    if backend.get_type().is(py.get_type::<PyType>().as_any())
        && backend.cast::<PyType>()?.is_subclass(&plot)?
    {
        return backend.call(args, Some(&kwargs));
    }
    Err(PyTypeError::new_err(
        "backend must be either a string or a subclass of ``Plot``.",
    ))
}

fn finish<'py>(series: Vec<B<'py>>, kwargs: &Bound<'py, PyDict>, show: bool) -> PyResult<B<'py>> {
    let py = kwargs.py();
    let plots = plot_factory(&PyTuple::new(py, series)?, Some(kwargs))?;
    if show {
        plots.call_method0("show")?;
    }
    Ok(plots)
}

fn pop_labels<'py>(kwargs: &Bound<'py, PyDict>) -> PyResult<(B<'py>, B<'py>)> {
    let py = kwargs.py();
    Ok((
        kwargs.call_method1("pop", ("label", PyList::empty(py)))?,
        kwargs.call_method1("pop", ("rendering_kw", py.None()))?,
    ))
}

fn kwargs_or_new<'py>(py: Python<'py>, kwargs: Option<&Bound<'py, PyDict>>) -> Bound<'py, PyDict> {
    kwargs.cloned().unwrap_or_else(|| PyDict::new(py))
}

fn check<'py>(
    args: &Bound<'py, PyTuple>,
    nexpr: usize,
    npar: usize,
    kwargs: &Bound<'py, PyDict>,
) -> PyResult<Bound<'py, PyList>> {
    let a = _plot_sympify(args.as_any())?;
    _check_arguments(&a, nexpr, npar, Some(kwargs))
}

// `plot(*args, show=True, **kwargs)`.
// Python docstring: SymPy's (see the bela-docs crate).
#[doc = bela_docs::sympy__plotting__plot__plot!()]
#[pyfunction]
#[pyo3(signature = (*args, show=true, **kwargs))]
fn plot<'py>(
    args: &Bound<'py, PyTuple>,
    show: bool,
    kwargs: Option<&Bound<'py, PyDict>>,
) -> PyResult<B<'py>> {
    let py = args.py();
    let kwargs = kwargs_or_new(py, kwargs);
    let plot_expr = check(args, 1, 1, &kwargs)?;
    let r = root(py)?;
    let symbol = r.getattr("Symbol")?;
    let free = PySet::empty(py)?;
    for p in plot_expr.iter() {
        let v = p.get_item(1)?.get_item(0)?;
        free.add(if v.is_instance_of::<PyString>() {
            symbol.call1((v,))?
        } else {
            v
        })?;
    }
    let mut free = free.into_any();
    if let Some(params) = kwargs.get_item("params")?
        && params.is_truthy()?
    {
        free = free.call_method1("difference", (params.call_method0("keys")?,))?;
    }
    let x = if free.len()? > 0 {
        free.call_method0("pop")?
    } else {
        symbol.call1(("x",))?
    };
    kwargs.call_method1("setdefault", ("xlabel", &x))?;
    kwargs.call_method1(
        "setdefault",
        (
            "ylabel",
            r.getattr("Function")?.call1(("f",))?.call1((&x,))?,
        ),
    )?;
    let (labels, rkw) = pop_labels(&kwargs)?;
    let series = build_line_series(py, &plot_expr, &kwargs)?;
    set_labels(&series, &labels, &rkw)?;
    finish(series, &kwargs, show)
}

fn simple<'py>(
    args: &Bound<'py, PyTuple>,
    show: bool,
    kwargs: Option<&Bound<'py, PyDict>>,
    nexpr: usize,
    npar: usize,
    cls: &str,
    xyz: bool,
) -> PyResult<B<'py>> {
    let py = args.py();
    let kwargs = kwargs_or_new(py, kwargs);
    let plot_expr = check(args, nexpr, npar, &kwargs)?;
    if xyz {
        for k in ["xlabel", "ylabel", "zlabel"] {
            kwargs.call_method1("setdefault", (k, &k[..1]))?;
        }
    }
    let (labels, rkw) = pop_labels(&kwargs)?;
    let series = create_series(&series_cls(py, cls)?, &plot_expr, &kwargs)?;
    set_labels(&series, &labels, &rkw)?;
    finish(series, &kwargs, show)
}

// `plot_parametric(*args, show=True, **kwargs)`.
// Python docstring: SymPy's (see the bela-docs crate).
#[doc = bela_docs::sympy__plotting__plot__plot_parametric!()]
#[pyfunction]
#[pyo3(signature = (*args, show=true, **kwargs))]
fn plot_parametric<'py>(
    args: &Bound<'py, PyTuple>,
    show: bool,
    kwargs: Option<&Bound<'py, PyDict>>,
) -> PyResult<B<'py>> {
    simple(args, show, kwargs, 2, 1, "Parametric2DLineSeries", false)
}

// `plot3d_parametric_line(*args, show=True, **kwargs)`.
// Python docstring: SymPy's (see the bela-docs crate).
#[doc = bela_docs::sympy__plotting__plot__plot3d_parametric_line!()]
#[pyfunction]
#[pyo3(signature = (*args, show=true, **kwargs))]
fn plot3d_parametric_line<'py>(
    args: &Bound<'py, PyTuple>,
    show: bool,
    kwargs: Option<&Bound<'py, PyDict>>,
) -> PyResult<B<'py>> {
    simple(args, show, kwargs, 3, 1, "Parametric3DLineSeries", true)
}

// `plot3d_parametric_surface(*args, show=True, **kwargs)`.
// Python docstring: SymPy's (see the bela-docs crate).
#[doc = bela_docs::sympy__plotting__plot__plot3d_parametric_surface!()]
#[pyfunction]
#[pyo3(signature = (*args, show=true, **kwargs))]
fn plot3d_parametric_surface<'py>(
    args: &Bound<'py, PyTuple>,
    show: bool,
    kwargs: Option<&Bound<'py, PyDict>>,
) -> PyResult<B<'py>> {
    simple(args, show, kwargs, 3, 2, "ParametricSurfaceSeries", true)
}

/// `_plot3d_plot_contour_helper(Series, *args, **kwargs)`.
fn surface_helper<'py>(
    cls: &str,
    args: &Bound<'py, PyTuple>,
    show: bool,
    kwargs: Option<&Bound<'py, PyDict>>,
) -> PyResult<B<'py>> {
    let py = args.py();
    let kwargs = kwargs_or_new(py, kwargs);
    kwargs.call_method1("setdefault", ("show", show))?;
    let plot_expr = check(args, 1, 2, &kwargs)?;
    let r = root(py)?;
    let symbol = r.getattr("Symbol")?;
    let types = PyTuple::new(
        py,
        [
            symbol.clone(),
            py.import("sympy_bela.vector")?.getattr("BaseScalar")?,
            r.getattr("Indexed")?,
            py.import("sympy_bela.core.function")?
                .getattr("AppliedUndef")?,
        ],
    )?;
    let (fx, fy) = (PySet::empty(py)?, PySet::empty(py)?);
    for p in plot_expr.iter() {
        for (i, set) in [(1, &fx), (2, &fy)] {
            let v = p.get_item(i)?.get_item(0)?;
            set.add(if v.is_instance(types.as_any())? {
                v
            } else {
                symbol.call1((v,))?
            })?;
        }
    }
    let x = if fx.len() > 0 {
        fx.pop().expect("symbol")
    } else {
        symbol.call1(("x",))?
    };
    let y = if fy.len() > 0 {
        fy.pop().expect("symbol")
    } else {
        symbol.call1(("y",))?
    };
    kwargs.call_method1("setdefault", ("xlabel", &x))?;
    kwargs.call_method1("setdefault", ("ylabel", &y))?;
    kwargs.call_method1(
        "setdefault",
        (
            "zlabel",
            r.getattr("Function")?.call1(("f",))?.call1((&x, &y))?,
        ),
    )?;
    if kwargs
        .get_item("is_polar")?
        .is_some_and(|v| v.is_truthy().unwrap_or(false))
    {
        for k in ["xlabel", "ylabel"] {
            if kwargs.get_item(k)?.is_some_and(|v| v.is_callable()) {
                kwargs.set_item(k, "")?;
            }
        }
    }
    let (labels, rkw) = pop_labels(&kwargs)?;
    let series = create_series(&series_cls(py, cls)?, &plot_expr, &kwargs)?;
    set_labels(&series, &labels, &rkw)?;
    let show = kwargs
        .get_item("show")?
        .map_or(Ok(true), |v| v.is_truthy())?;
    let plots = plot_factory(&PyTuple::new(py, series)?, Some(&kwargs))?;
    if show {
        plots.call_method0("show")?;
    }
    Ok(plots)
}

// `plot3d(*args, show=True, **kwargs)`.
// Python docstring: SymPy's (see the bela-docs crate).
#[doc = bela_docs::sympy__plotting__plot__plot3d!()]
#[pyfunction]
#[pyo3(signature = (*args, show=true, **kwargs))]
fn plot3d<'py>(
    args: &Bound<'py, PyTuple>,
    show: bool,
    kwargs: Option<&Bound<'py, PyDict>>,
) -> PyResult<B<'py>> {
    surface_helper("SurfaceOver2DRangeSeries", args, show, kwargs)
}

// `plot_contour(*args, show=True, **kwargs)`.
// Python docstring: SymPy's (see the bela-docs crate).
#[doc = bela_docs::sympy__plotting__plot__plot_contour!()]
#[pyfunction]
#[pyo3(signature = (*args, show=true, **kwargs))]
fn plot_contour<'py>(
    args: &Bound<'py, PyTuple>,
    show: bool,
    kwargs: Option<&Bound<'py, PyDict>>,
) -> PyResult<B<'py>> {
    surface_helper("ContourSeries", args, show, kwargs)
}

// `plot_implicit(expr, x_var=None, y_var=None, adaptive=True, depth=0,
// n=300, line_color="blue", show=True, **kwargs)`.
// Python docstring: SymPy's (see the bela-docs crate).
#[doc = bela_docs::sympy__plotting__plot_implicit__plot_implicit!()]
#[pyfunction]
#[pyo3(signature = (expr, x_var=None, y_var=None, adaptive=true, depth=None, n=None, line_color=None, show=true, **kwargs), text_signature = "(expr, x_var=None, y_var=None, adaptive=True, depth=0, n=300, line_color='blue', show=True, **kwargs)")]
#[allow(clippy::too_many_arguments)]
fn plot_implicit<'py>(
    expr: &B<'py>,
    x_var: Option<&B<'py>>,
    y_var: Option<&B<'py>>,
    adaptive: bool,
    depth: Option<&B<'py>>,
    n: Option<&B<'py>>,
    line_color: Option<&B<'py>>,
    show: bool,
    kwargs: Option<&Bound<'py, PyDict>>,
) -> PyResult<B<'py>> {
    let py = expr.py();
    let r = root(py)?;
    let tuple = r.getattr("Tuple")?;
    let mut xyvar: Vec<B<'py>> = [x_var, y_var]
        .into_iter()
        .flatten()
        .filter(|v| !v.is_none())
        .cloned()
        .collect();
    let free = expr.getattr("free_symbols")?;
    let flat = py
        .import("sympy_bela.utilities.iterables")?
        .getattr("flatten")?
        .call1((PyList::new(py, &xyvar)?,))?;
    let range_symbols = tuple
        .call1(PyTuple::new(
            py,
            flat.try_iter()?.collect::<PyResult<Vec<_>>>()?,
        )?)?
        .getattr("free_symbols")?;
    let undeclared = free.sub(&range_symbols)?;
    if free.bitand(&range_symbols)?.len()? > 2 {
        return Err(PyNotImplementedError::new_err(
            "Implicit plotting is not implemented for more than 2 variables",
        ));
    }
    let default = tuple.call1((-5, 5))?;
    let range_tuple = |s: &B<'py>| -> PyResult<B<'py>> {
        if s.is_instance(&r.getattr("Symbol")?)? {
            return tuple.call1((s,))?.add(&default);
        }
        if s.len()? == 3 {
            return tuple.call1(PyTuple::new(
                py,
                s.try_iter()?.collect::<PyResult<Vec<_>>>()?,
            )?);
        }
        Err(PyValueError::new_err(format!(
            "symbol or `(symbol, min, max)` expected but got {}",
            s.str()?
        )))
    };
    if xyvar.is_empty() {
        let gens = py
            .import("sympy_bela.polys.polyutils")?
            .getattr("_sort_gens")?
            .call1((&free,))?;
        xyvar = gens.try_iter()?.collect::<PyResult<_>>()?;
    }
    let rx = range_tuple(&xyvar[0])?;
    let x = rx.get_item(0)?;
    if xyvar.len() != 2 {
        if undeclared.contains(&x)? || undeclared.len()? == 0 {
            xyvar.push(
                r.getattr("Dummy")?
                    .call1((format!("f({})", x.getattr("name")?.str()?),))?,
            );
        } else {
            xyvar.push(undeclared.call_method0("pop")?);
        }
    }
    let ry = range_tuple(&xyvar[1])?;
    let kwargs = kwargs_or_new(py, kwargs);
    let implicit = series_cls(py, "ImplicitSeries")?;
    let kwargs = super::series::set_discretization_points(&kwargs, &implicit)?;
    let skw = PyDict::new(py);
    skw.set_item("adaptive", adaptive)?;
    skw.set_item(
        "depth",
        depth
            .cloned()
            .unwrap_or_else(|| 0i64.into_pyobject(py).expect("int").into_any()),
    )?;
    skw.set_item(
        "n",
        n.cloned()
            .unwrap_or_else(|| 300i64.into_pyobject(py).expect("int").into_any()),
    )?;
    skw.set_item(
        "line_color",
        line_color
            .cloned()
            .unwrap_or_else(|| PyString::new(py, "blue").into_any()),
    )?;
    let series = implicit.call((expr, &rx, &ry), Some(&skw))?;
    let float = py.get_type::<pyo3::types::PyFloat>();
    let lim = |t: &B<'py>| -> PyResult<Bound<'py, PyTuple>> {
        PyTuple::new(
            py,
            [
                float.call1((t.get_item(1)?,))?,
                float.call1((t.get_item(2)?,))?,
            ],
        )
    };
    kwargs.set_item("xlim", lim(&rx)?)?;
    kwargs.set_item("ylim", lim(&ry)?)?;
    kwargs.call_method1("setdefault", ("xlabel", rx.get_item(0)?))?;
    kwargs.call_method1("setdefault", ("ylabel", ry.get_item(0)?))?;
    finish(vec![series], &kwargs, show)
}

// `check_arguments(args, expr_len, nb_of_free_symbols)` (the legacy
// argument checker kept by `sympy.plotting.plot`).
// Python docstring: SymPy's (see the bela-docs crate).
#[doc = bela_docs::sympy__plotting__plot__check_arguments!()]
#[pyfunction]
fn check_arguments<'py>(
    args: &B<'py>,
    expr_len: usize,
    nb_of_free_symbols: usize,
) -> PyResult<B<'py>> {
    let py = args.py();
    let r = root(py)?;
    let (expr_cls, tuple) = (r.getattr("Expr")?, r.getattr("Tuple")?);
    let out = PyList::empty(py);
    if !args.is_truthy()? {
        return Ok(out.into_any());
    }
    let n = args.len()?;
    let default = tuple.call1((-10, 10))?;
    let free_of = |exprs: &[B<'py>]| -> PyResult<Vec<B<'py>>> {
        let set = PySet::empty(py)?;
        for e in exprs {
            for f in e.getattr("free_symbols")?.try_iter()? {
                set.add(f?)?;
            }
        }
        Ok(set.iter().collect())
    };
    let first = args.get_item(0)?;
    if expr_len > 1 && first.is_instance(&expr_cls)? {
        if n < expr_len {
            return Err(PyValueError::new_err(
                "len(args) should not be less than expr_len",
            ));
        }
        let mut i = n + 1;
        for k in 0..n {
            if args.get_item(k)?.is_instance(&tuple)? {
                i = k;
                break;
            }
        }
        let head: Vec<B<'py>> = (0..i.min(n))
            .map(|k| args.get_item(k))
            .collect::<PyResult<_>>()?;
        let exprs = tuple.call1(PyTuple::new(py, &head)?)?;
        let free = free_of(&head)?;
        let rest = if n == expr_len + nb_of_free_symbols {
            tuple.call1(PyTuple::new(
                py,
                (expr_len..n)
                    .map(|k| args.get_item(k))
                    .collect::<PyResult<Vec<_>>>()?,
            )?)?
        } else {
            let mut ranges = Vec::new();
            for s in &free {
                ranges.push(tuple.call1((s,))?.add(&default)?);
            }
            for _ in 0..free.len().saturating_sub(nb_of_free_symbols) {
                ranges.push(
                    tuple
                        .call1((r.getattr("Dummy")?.call0()?,))?
                        .add(&default)?,
                );
            }
            tuple.call1(PyTuple::new(py, ranges)?)?
        };
        out.append(exprs.add(rest)?)?;
        return Ok(out.into_any());
    }
    let is_series = first.is_instance(&expr_cls)?
        || (first.is_instance(&tuple)? && first.len()? == expr_len && expr_len != 3);
    if is_series {
        let mut i = n + 1;
        for k in 0..n {
            let a = args.get_item(k)?;
            if a.is_instance(&tuple)? && a.len()? != expr_len {
                i = k;
                break;
            }
            if !a.is_instance(&tuple)? {
                args.set_item(k, tuple.call1((a,))?)?;
            }
        }
        let exprs: Vec<B<'py>> = (0..i.min(n))
            .map(|k| args.get_item(k))
            .collect::<PyResult<_>>()?;
        let mut flat = Vec::new();
        for e in &exprs {
            for x in e.try_iter()? {
                let x = x?;
                // The source asserts that every element is an expression.
                if !x.is_instance(&expr_cls)? {
                    return Err(pyo3::exceptions::PyAssertionError::new_err(()));
                }
                flat.push(x);
            }
        }
        let free = free_of(&flat)?;
        if free.len() > nb_of_free_symbols {
            return Err(PyValueError::new_err(format!(
                "The number of free_symbols in the expression is greater than {nb_of_free_symbols}"
            )));
        }
        if n == i + nb_of_free_symbols && args.get_item(i)?.is_instance(&tuple)? {
            let ranges = tuple.call1(PyTuple::new(
                py,
                (i..i + nb_of_free_symbols)
                    .map(|k| args.get_item(k))
                    .collect::<PyResult<Vec<_>>>()?,
            )?)?;
            for e in &exprs {
                out.append(e.add(&ranges)?)?;
            }
            return Ok(out.into_any());
        }
        let mut ranges = Vec::new();
        for s in &free {
            ranges.push(tuple.call1((s,))?.add(&default)?);
        }
        for _ in 0..nb_of_free_symbols.saturating_sub(free.len()) {
            ranges.push(
                tuple
                    .call1((r.getattr("Dummy")?.call0()?,))?
                    .add(&default)?,
            );
        }
        let ranges = tuple.call1(PyTuple::new(py, ranges)?)?;
        for e in &exprs {
            out.append(e.add(&ranges)?)?;
        }
        return Ok(out.into_any());
    }
    if first.is_instance(&tuple)? && first.len()? == expr_len + nb_of_free_symbols {
        for arg in args.try_iter()? {
            let arg = arg?;
            for i in 0..expr_len {
                let e = arg.get_item(i)?;
                if !e.is_instance(&expr_cls)? {
                    return Err(PyValueError::new_err(format!(
                        "Expected an expression, given {}",
                        e.str()?
                    )));
                }
            }
            for i in 0..nb_of_free_symbols {
                let r = arg.get_item(i + expr_len)?;
                if r.len()? != 3 {
                    return Err(PyValueError::new_err(format!(
                        "The ranges should be a tuple of length 3, got {}",
                        r.str()?
                    )));
                }
            }
        }
        return Ok(args.clone());
    }
    Ok(py.None().into_bound(py))
}

pub(crate) fn fill(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(_process_summations, m)?)?;
    m.add_function(wrap_pyfunction!(plot_factory, m)?)?;
    m.add_function(wrap_pyfunction!(plot, m)?)?;
    m.add_function(wrap_pyfunction!(plot_parametric, m)?)?;
    m.add_function(wrap_pyfunction!(plot3d_parametric_line, m)?)?;
    m.add_function(wrap_pyfunction!(plot3d_parametric_surface, m)?)?;
    m.add_function(wrap_pyfunction!(plot3d, m)?)?;
    m.add_function(wrap_pyfunction!(plot_contour, m)?)?;
    m.add_function(wrap_pyfunction!(plot_implicit, m)?)?;
    m.add_function(wrap_pyfunction!(check_arguments, m)?)?;
    Ok(())
}
