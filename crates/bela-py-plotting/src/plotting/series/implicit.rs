//! `ImplicitSeries` (regions and curves `f(x, y) = 0`, `f(x, y) < 0`, ...)
//! and `GenericDataSeries`. Adaptive meshing evaluates the expression over
//! intervals (Tupper's method): the expression tree is walked with interval
//! arithmetic, as the source's interval-math lambdified function computes.
use pyo3::exceptions::{PyNameError, PyNotImplementedError, PyTypeError};
use pyo3::prelude::*;
use pyo3::types::{PyBool, PyDict, PyFloat, PyList, PyTuple};

use super::base::{_post_init, B, kget, kget_bool, np, root, warn};
use super::interval_eval::IntervalEval;
use bela_plotting::intervalmath::Interval;

fn latex<'py>(x: &B<'py>) -> PyResult<B<'py>> {
    root(x.py())?.getattr("latex")?.call1((x,))
}

fn isa(x: &B<'_>, name: &str) -> PyResult<bool> {
    x.is_instance(&root(x.py())?.getattr(name)?)
}

fn boolean_function(x: &B<'_>) -> PyResult<bool> {
    x.is_instance(
        &x.py()
            .import("sympy_bela.logic.boolalg")?
            .getattr("BooleanFunction")?,
    )
}

/// `ImplicitSeries.__init__` after the base init.
#[pyfunction]
pub(crate) fn _implicit_init<'py>(
    s: &B<'py>,
    expr: &B<'py>,
    rx: &B<'py>,
    ry: &B<'py>,
    label: &B<'py>,
    kw: &Bound<'py, PyDict>,
) -> PyResult<()> {
    let py = s.py();
    s.setattr("adaptive", kget_bool(kw, "adaptive", false)?)?;
    s.setattr("expr", expr)?;
    s.setattr(
        "_label",
        if label.is_none() {
            expr.str()?.into_any()
        } else {
            label.clone()
        },
    )?;
    s.setattr(
        "_latex_label",
        if label.is_none() {
            latex(expr)?
        } else {
            label.clone()
        },
    )?;
    s.setattr("ranges", PyList::new(py, [rx, ry])?)?;
    let ranges = s.getattr("ranges")?;
    for (i, names) in [["var_x", "start_x", "end_x"], ["var_y", "start_y", "end_y"]]
        .iter()
        .enumerate()
    {
        let r = ranges.get_item(i)?;
        for (j, n) in names.iter().enumerate() {
            s.setattr(*n, r.get_item(j)?)?;
        }
    }
    let inner = kget(kw, "line_color", py.None().into_bound(py))?;
    s.setattr("_color", kget(kw, "color", inner)?)?;
    if s.getattr("is_interactive")?.is_truthy()? && s.getattr("adaptive")?.is_truthy()? {
        return Err(PyNotImplementedError::new_err(
            "Interactive plot with `adaptive=True` is not supported.",
        ));
    }
    let depth = kget(kw, "depth", 0i64.into_pyobject(py)?.into_any())?;
    let depth = if depth.gt(4)? {
        4i64.into_pyobject(py)?.into_any()
    } else if depth.lt(0)? {
        0i64.into_pyobject(py)?.into_any()
    } else {
        depth
    };
    s.setattr("depth", 4i64.into_pyobject(py)?.into_any().add(depth)?)?;
    _post_init(s)
}

/// `_has_equality(self, expr)`: the expression as a relational (a bare
/// expression becomes `Eq(expr, 0)`) and whether it admits equality.
#[pyfunction]
pub(crate) fn _has_equality<'py>(_s: &B<'py>, expr: &B<'py>) -> PyResult<Bound<'py, PyTuple>> {
    let py = expr.py();
    let r = root(py)?;
    let rel = r.getattr("Rel")?;
    let eqish =
        |e: &B<'py>| -> PyResult<bool> { Ok(isa(e, "Eq")? || isa(e, "Ge")? || isa(e, "Le")?) };
    let mut expr = expr.clone();
    let mut has = false;
    if boolean_function(&expr)? {
        let mut stack = vec![expr.clone()];
        let mut rels = Vec::new();
        while let Some(b) = stack.pop() {
            let args: Vec<B<'py>> = b.getattr("args")?.try_iter()?.collect::<PyResult<_>>()?;
            for a in args.into_iter().rev() {
                if boolean_function(&a)? {
                    stack.push(a);
                } else if a.is_instance(&rel)? {
                    rels.push(a);
                }
            }
        }
        for e in &rels {
            has |= eqish(e)?;
        }
    } else if !expr.is_instance(&rel)? {
        expr = r.getattr("Eq")?.call1((expr, 0))?;
        has = true;
    } else if eqish(&expr)? {
        has = true;
    }
    PyTuple::new(py, [expr, PyBool::new(py, has).to_owned().into_any()])
}

/// `_preprocess_meshgrid_expression(expr, adaptive)`.
#[pyfunction]
pub(crate) fn _preprocess_meshgrid_expression<'py>(
    expr: &B<'py>,
    adaptive: bool,
) -> PyResult<Bound<'py, PyTuple>> {
    let py = expr.py();
    let mut equality = false;
    let e = if isa(expr, "Eq")? {
        equality = true;
        expr.getattr("lhs")?.sub(expr.getattr("rhs")?)?
    } else if isa(expr, "Rel")? {
        expr.getattr("gts")?.sub(expr.getattr("lts")?)?
    } else if !adaptive {
        return Err(PyNotImplementedError::new_err(
            "The expression is not supported for plotting in uniform meshed plot.",
        ));
    } else {
        expr.clone()
    };
    PyTuple::new(py, [e, PyBool::new(py, equality).to_owned().into_any()])
}

/// The `expr` setter of `ImplicitSeries`.
#[pyfunction]
pub(crate) fn _implicit_set_expr(s: &B<'_>, expr: &B<'_>) -> PyResult<()> {
    let py = s.py();
    s.call_method1("_block_lambda_functions", (expr,))?;
    let r = _has_equality(s, &root(py)?.getattr("sympify")?.call1((expr,))?)?;
    let (expr, has) = (r.get_item(0)?, r.get_item(1)?);
    s.setattr("_adaptive_expr", &expr)?;
    s.setattr("has_equality", has)?;
    s.setattr("_label", expr.str()?)?;
    s.setattr("_latex_label", latex(&expr)?)?;
    let boolean = boolean_function(&expr)?;
    let ne = isa(&expr, "Ne")?;
    if (boolean || ne) && !s.getattr("adaptive")?.is_truthy()? {
        s.setattr("adaptive", true)?;
        let msg = if ne {
            "is an unequality. "
        } else {
            "contains Boolean functions. "
        };
        warn(
            py,
            &format!(
                "The provided expression {msg}In order to plot the expression, the algorithm automatically switched to an adaptive sampling."
            ),
        )?;
    }
    if boolean {
        s.setattr("_non_adaptive_expr", py.None())?;
        s.setattr("_is_equality", false)?;
    } else {
        let p = _preprocess_meshgrid_expression(&expr, s.getattr("adaptive")?.is_truthy()?)?;
        s.setattr("_non_adaptive_expr", p.get_item(0)?)?;
        s.setattr("_is_equality", p.get_item(1)?)?;
    }
    Ok(())
}

/// `ImplicitSeries.__str__`.
#[pyfunction]
pub(crate) fn _implicit_str(s: &B<'_>) -> PyResult<String> {
    let py = s.py();
    let f = |t: B<'_>| -> PyResult<Py<PyAny>> {
        Ok(if t.getattr("free_symbols")?.len()? == 0 {
            py.get_type::<PyFloat>().call1((t,))?.unbind()
        } else {
            t.unbind()
        })
    };
    let pair = |a: &str, b: &str| -> PyResult<String> {
        Ok(PyTuple::new(py, [f(s.getattr(a)?)?, f(s.getattr(b)?)?])?
            .str()?
            .to_string())
    };
    // The source formats after `_str_helper`.
    let template =
        super::base::_str_helper(s, "Implicit expression: %s for %s over %s and %s over %s")?;
    let values = [
        s.getattr("_adaptive_expr")?.str()?.to_string(),
        s.getattr("var_x")?.str()?.to_string(),
        pair("start_x", "end_x")?,
        s.getattr("var_y")?.str()?.to_string(),
        pair("start_y", "end_y")?,
    ];
    let mut out = String::new();
    let mut parts = template.split("%s");
    out += parts.next().unwrap_or("");
    for (v, p) in values.iter().zip(parts) {
        out += v;
        out += p;
    }
    Ok(out)
}

/// `ImplicitSeries.get_label(self, use_latex=False, wrapper="$%s$")`.
#[pyfunction]
#[pyo3(signature = (s, use_latex=None, wrapper=None))]
pub(crate) fn _implicit_get_label<'py>(
    s: &B<'py>,
    use_latex: Option<&B<'py>>,
    wrapper: Option<&B<'py>>,
) -> PyResult<B<'py>> {
    let py = s.py();
    let wrapper = match wrapper {
        Some(w) => w.clone(),
        None => pyo3::types::PyString::new(py, "$%s$").into_any(),
    };
    let label = s.getattr("_label")?;
    if use_latex.is_none_or(|u| u.is(PyBool::new(py, false).as_any())) {
        return Ok(label);
    }
    if label.eq(s.getattr("_adaptive_expr")?.str()?)? {
        return s.call_method1("_get_wrapped_label", (s.getattr("_latex_label")?, wrapper));
    }
    s.getattr("_latex_label")
}

/// `_get_meshes_grid(self)`: the uniform mesh for `contour`/`contourf`.
#[pyfunction]
pub(crate) fn _get_meshes_grid<'py>(s: &B<'py>) -> PyResult<Bound<'py, PyTuple>> {
    let py = s.py();
    let np = np(py)?;
    let r = s.call_method0("_evaluate")?;
    let (x, y, z) = (r.get_item(0)?, r.get_item(1)?, r.get_item(2)?);
    let re = np.getattr("real")?.call1((&z,))?;
    let im = np.getattr("imag")?.call1((&z,))?;
    let close = np
        .getattr("isclose")?
        .call1((&im, np.getattr("zeros_like")?.call1((&im,))?))?;
    re.set_item(np.getattr("invert")?.call1((close,))?, np.getattr("nan")?)?;
    let kind = if s.getattr("_is_equality")?.is_truthy()? {
        "contour"
    } else {
        "contourf"
    };
    PyTuple::new(
        py,
        [x, y, re, pyo3::types::PyString::new(py, kind).into_any()],
    )
}

/// `_get_raster_interval`: refine the cells of a jittered 32x32 grid where
/// the interval evaluation is undecided, keeping those where it holds.
fn raster<'py>(s: &B<'py>, ev: &IntervalEval<'py>) -> PyResult<Bound<'py, PyTuple>> {
    let py = s.py();
    let np = np(py)?;
    let mut k: i64 = s.getattr("depth")?.extract()?;
    let float =
        |n: &str| -> PyResult<f64> { py.get_type::<PyFloat>().call1((s.getattr(n)?,))?.extract() };
    let (sx, sy, ex, ey) = (
        float("start_x")?,
        float("start_y")?,
        float("end_x")?,
        float("end_y")?,
    );
    let samples = |a: f64, b: f64| -> PyResult<Vec<f64>> {
        let lin = np.getattr("linspace")?.call1((a, b, 33))?;
        let rand = np.getattr("random")?.getattr("rand")?.call1((33,))?;
        let jitter = rand.mul(2)?.sub(1)?.mul(b - a)?.div(2f64.powi(20))?;
        lin.add(jitter)?.call_method0("tolist")?.extract()
    };
    let (xs, ys) = (samples(sx, ex)?, samples(sy, ey)?);
    let iv = |a, b| Interval::new2(a, b, Some(true));
    let wrap = crate::host().wrap_interval;
    let xi: Vec<Interval> = xs.windows(2).map(|w| iv(w[0], w[1])).collect();
    let yi: Vec<Interval> = ys.windows(2).map(|w| iv(w[0], w[1])).collect();
    let mut cells: Vec<(Interval, Interval)> = xi
        .iter()
        .flat_map(|x| yi.iter().map(move |y| (x.clone(), y.clone())))
        .collect();
    let mut plot: Vec<(Interval, Interval)> = Vec::new();
    let call = |x: &Interval, y: &Interval| -> PyResult<(B<'py>, B<'py>)> {
        let r = ev.eval(&wrap(py, x.clone())?, &wrap(py, y.clone())?)?;
        Ok((r.get_item(0)?, r.get_item(1)?))
    };
    let is = |v: &B<'py>, b: bool| v.is(PyBool::new(py, b).as_any());
    while k >= 0 && !cells.is_empty() {
        let mut next = Vec::new();
        for (x, y) in &cells {
            let (a, b) = call(x, y)?;
            if is(&b, false) || is(&a, false) {
            } else if a.eq(true)? && b.eq(true)? {
                plot.push((x.clone(), y.clone()));
            } else if b.is_none() || a.is_none() {
                let (mx, my) = ((x.start + x.end) / 2.0, (y.start + y.end) / 2.0);
                let (l, r) = (iv(x.start, mx), iv(mx, x.end));
                let (d, u) = (iv(y.start, my), iv(my, y.end));
                next.push((l.clone(), d.clone()));
                next.push((l, u.clone()));
                next.push((r.clone(), d));
                next.push((r, u));
            }
        }
        cells = next;
        k -= 1;
    }
    if s.getattr("has_equality")?.is_truthy()? {
        for (x, y) in &cells {
            let (a, b) = call(x, y)?;
            if b.is_truthy()? && !is(&a, false) {
                plot.push((x.clone(), y.clone()));
            }
        }
    }
    let out = PyList::empty(py);
    for (x, y) in plot {
        out.append(PyList::new(py, [wrap(py, x)?, wrap(py, y)?])?)?;
    }
    PyTuple::new(
        py,
        [
            out.into_any(),
            pyo3::types::PyString::new(py, "fill").into_any(),
        ],
    )
}

/// `ImplicitSeries._adaptive_eval(self)`: the interval raster, or None
/// (switching to uniform meshing) when the expression can't be evaluated
/// over intervals.
#[pyfunction]
pub(crate) fn _implicit_adaptive_eval<'py>(s: &B<'py>) -> PyResult<B<'py>> {
    let py = s.py();
    let none = || py.None().into_bound(py);
    let vars = [s.getattr("var_x")?, s.getattr("var_y")?];
    let expr = s.getattr("expr")?;
    match IntervalEval::new(&expr, vars).and_then(|ev| raster(s, &ev)) {
        Ok(t) => Ok(t.into_any()),
        Err(e) if e.is_instance_of::<PyNameError>(py) => {
            warn(
                py,
                &format!(
                    "Adaptive meshing could not be applied to the expression, as some functions are not yet implemented in the interval math module:\n\nNameError: {}\n\nProceeding with uniform meshing.",
                    e.value(py).str()?
                ),
            )?;
            s.setattr("adaptive", false)?;
            Ok(none())
        }
        Err(e) if e.is_instance_of::<PyTypeError>(py) => {
            warn(
                py,
                "Adaptive meshing could not be applied to the expression. Using uniform meshing.",
            )?;
            s.setattr("adaptive", false)?;
            Ok(none())
        }
        Err(e) => Err(e),
    }
}

/// `ImplicitSeries.get_data(self)`.
#[pyfunction]
pub(crate) fn _implicit_data<'py>(s: &B<'py>) -> PyResult<B<'py>> {
    if s.getattr("adaptive")?.is_truthy()? {
        let d = s.call_method0("_adaptive_eval")?;
        if !d.is_none() {
            return Ok(d);
        }
    }
    s.call_method0("_get_meshes_grid")
}

pub(crate) fn fill(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(_implicit_init, m)?)?;
    m.add_function(wrap_pyfunction!(_has_equality, m)?)?;
    m.add_function(wrap_pyfunction!(_preprocess_meshgrid_expression, m)?)?;
    m.add_function(wrap_pyfunction!(_implicit_set_expr, m)?)?;
    m.add_function(wrap_pyfunction!(_implicit_str, m)?)?;
    m.add_function(wrap_pyfunction!(_implicit_get_label, m)?)?;
    m.add_function(wrap_pyfunction!(_get_meshes_grid, m)?)?;
    m.add_function(wrap_pyfunction!(_implicit_adaptive_eval, m)?)?;
    m.add_function(wrap_pyfunction!(_implicit_data, m)?)?;
    Ok(())
}
