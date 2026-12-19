//! 2D line series: the shared post-processing of `Line2DBaseSeries`
//! (poles, unwrapping, steps, exclusions), `List2DSeries`, and
//! `LineOver1DRangeSeries` with its uniform and adaptive sampling.
use pyo3::exceptions::{PyException, PyTypeError, PyValueError};
use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{PyComplex, PyDict, PyFloat, PyList, PySlice, PyTuple};

use super::base::{_post_init, B, as_list, kget, kget_bool, kget2, np, root, warn};
use super::eval::{_plot_adaptive_eval, _plot_expr_wrapper};

/// `Line2DBaseSeries.__init__(self, **kwargs)` after the base init.
#[pyfunction]
pub(crate) fn _line2d_init<'py>(s: &B<'py>, kw: &Bound<'py, PyDict>) -> PyResult<()> {
    let py = s.py();
    let none = || py.None().into_bound(py);
    s.setattr(intern!(py, "steps"), kget_bool(kw, "steps", false)?)?;
    s.setattr(
        intern!(py, "is_point"),
        kget2(kw, "is_point", "point", false)?,
    )?;
    s.setattr(
        intern!(py, "is_filled"),
        kget2(kw, "is_filled", "fill", true)?,
    )?;
    s.setattr(intern!(py, "adaptive"), kget_bool(kw, "adaptive", false)?)?;
    s.setattr(
        intern!(py, "depth"),
        kget(kw, "depth", 12i64.into_pyobject(py)?.into_any())?,
    )?;
    s.setattr(intern!(py, "use_cm"), kget_bool(kw, "use_cm", false)?)?;
    s.setattr(intern!(py, "color_func"), kget(kw, "color_func", none())?)?;
    s.setattr(intern!(py, "line_color"), kget(kw, "line_color", none())?)?;
    s.setattr(
        intern!(py, "detect_poles"),
        kget_bool(kw, "detect_poles", false)?,
    )?;
    s.setattr(
        intern!(py, "eps"),
        kget(kw, "eps", PyFloat::new(py, 0.01).into_any())?,
    )?;
    s.setattr(
        intern!(py, "is_polar"),
        kget2(kw, "is_polar", "polar", false)?,
    )?;
    s.setattr(intern!(py, "unwrap"), kget_bool(kw, "unwrap", false)?)?;
    s.setattr(intern!(py, "poles_locations"), PyList::empty(py))?;
    let r = root(py)?;
    let mut exclude = kget(kw, "exclude", PyList::empty(py).into_any())?;
    if exclude.is_instance(&r.getattr("Set")?)? {
        let sol = crate::plotting::utils::extract_solution(&exclude, 100)?;
        exclude = PyList::new(py, sol.try_iter()?.collect::<PyResult<Vec<_>>>()?)?.into_any();
    }
    let items = as_list(&exclude)?;
    let float = py.import("builtins")?.getattr("float")?;
    let floats: Vec<B<'py>> = items
        .iter()
        .map(|e| float.call1((e,)))
        .collect::<PyResult<_>>()?;
    let sorted = py
        .import("builtins")?
        .getattr("sorted")?
        .call1((PyList::new(py, floats)?,))?;
    s.setattr(intern!(py, "exclude"), sorted)
}

fn slice<'py>(py: Python<'py>, a: isize, b: isize) -> Bound<'py, PySlice> {
    PySlice::new(py, a, b, 1)
}

/// `_detect_poles_numerical_helper(x, y, eps=0.01, ...)`: NaN after each
/// segment steeper than `pi/2 - eps`.
#[pyfunction]
#[pyo3(signature = (x, y, eps=0.01, expr=None, symb=None, symbolic=false))]
pub(crate) fn _detect_poles_numerical_helper<'py>(
    x: &B<'py>,
    y: &B<'py>,
    eps: f64,
    expr: Option<&B<'py>>,
    symb: Option<&B<'py>>,
    symbolic: bool,
) -> PyResult<Bound<'py, PyTuple>> {
    let _ = (expr, symb, symbolic);
    let py = x.py();
    let np = np(py)?;
    let yy = y.call_method0("copy")?;
    let threshold = std::f64::consts::PI / 2.0 - eps;
    let arctan = np.getattr("arctan")?;
    let n = x.len()?;
    for i in 0..n.saturating_sub(1) {
        let dx = x.get_item(i + 1)?.sub(x.get_item(i)?)?;
        let dy = y.get_item(i + 1)?.sub(y.get_item(i)?)?.abs()?;
        let angle: f64 = arctan.call1((dy.div(dx)?,))?.extract()?;
        if angle.abs() >= threshold {
            yy.set_item(i + 1, np.getattr("nan")?)?;
        }
    }
    PyTuple::new(py, [x.clone(), yy])
}

/// `_detect_poles_symbolic_helper(expr, symb, start, end)`: the open ends
/// of the expression's continuous domain over the range.
#[pyfunction]
pub(crate) fn _detect_poles_symbolic_helper<'py>(
    expr: &B<'py>,
    symb: &B<'py>,
    start: &B<'py>,
    end: &B<'py>,
) -> PyResult<Bound<'py, PyList>> {
    let py = expr.py();
    let r = root(py)?;
    let nsimplify = r.getattr("nsimplify")?;
    let interval = r
        .getattr("Interval")?
        .call1((nsimplify.call1((start,))?, nsimplify.call1((end,))?))?;
    let res = py
        .import("sympy_bela.calculus.util")?
        .getattr("continuous_domain")?
        .call1((expr, symb, &interval))?
        .call_method0("simplify")?;
    let poles = PyList::empty(py);
    if res.eq(&interval)? {
        return Ok(poles);
    }
    let iv = r.getattr("Interval")?;
    if res.is_instance(&r.getattr("Union")?)? {
        let args = res.getattr("args")?;
        let mut all = true;
        for a in args.try_iter()? {
            all &= a?.is_instance(&iv)?;
        }
        if all {
            let set = pyo3::types::PySet::empty(py)?;
            for a in args.try_iter()? {
                let a = a?;
                if a.getattr("left_open")?.is_truthy()? {
                    set.add(a.getattr("left")?)?;
                }
                if a.getattr("right_open")?.is_truthy()? {
                    set.add(a.getattr("right")?)?;
                }
            }
            return PyList::new(py, set.iter());
        }
    }
    Err(PyValueError::new_err(format!(
        "Could not parse the following object: {} .\nPlease, submit this as a bug. Consider also to set `detect_poles=True`.",
        res.str()?
    )))
}

/// `Line2DBaseSeries.get_data(self)`.
#[pyfunction]
pub(crate) fn _line2d_get_data<'py>(s: &B<'py>) -> PyResult<B<'py>> {
    let py = s.py();
    let np = np(py)?;
    let array = np.getattr("array")?;
    let mut points = s.call_method0("_get_data_helper")?;
    let series = py.import("sympy_bela.plotting.series")?;
    let detect = s.getattr("detect_poles")?;
    if s.is_instance(&series.getattr("LineOver1DRangeSeries")?)? && detect.eq("symbolic")? {
        let ranges = s.getattr("ranges")?;
        let r0 = ranges.get_item(0)?;
        let poles = _detect_poles_symbolic_helper(
            &s.getattr("expr")?
                .call_method1("subs", (s.getattr("params")?,))?,
            &r0.get_item(0)?,
            &r0.get_item(1)?,
            &r0.get_item(2)?,
        )?;
        let float = py.import("builtins")?.getattr("float")?;
        let fl: Vec<B<'py>> = poles
            .iter()
            .map(|t| float.call1((t,)))
            .collect::<PyResult<_>>()?;
        let mut arr = array.call1((array.call1((PyList::new(py, fl)?,))?,))?;
        let tx = s.getattr("_tx")?;
        if !tx.is_none() {
            arr = tx.call1((arr,))?;
        }
        s.setattr("poles_locations", arr)?;
    }
    points = s.call_method1(
        "_apply_transform",
        PyTuple::new(py, points.try_iter()?.collect::<PyResult<Vec<_>>>()?)?,
    )?;
    let is2d = s.getattr("is_2Dline")?.is_truthy()?;
    let mut pts: Vec<B<'py>> = points.try_iter()?.collect::<PyResult<_>>()?;
    if is2d && detect.is_truthy()? {
        let eps: f64 = s.getattr("eps")?.extract()?;
        let r = _detect_poles_numerical_helper(&pts[0], &pts[1], eps, None, None, false)?;
        pts[0] = r.get_item(0)?;
        pts[1] = r.get_item(1)?;
    }
    let unwrap = s.getattr("unwrap")?;
    if unwrap.is_truthy()? {
        let kw = if unwrap.is(pyo3::types::PyBool::new(py, true).as_any()) {
            PyDict::new(py)
        } else {
            unwrap.cast_into::<PyDict>()?
        };
        if is2d {
            pts[1] = np.getattr("unwrap")?.call((&pts[1],), Some(&kw))?;
        }
    }
    if s.getattr("steps")?
        .is(pyo3::types::PyBool::new(py, true).as_any())
    {
        if is2d {
            let flat = |a: &B<'py>, sl: Bound<'py, PySlice>| -> PyResult<B<'py>> {
                array
                    .call1((PyTuple::new(py, [a.clone(), a.clone()])?,))?
                    .getattr("T")?
                    .call_method0("flatten")?
                    .get_item(sl)
            };
            let x = flat(&pts[0], slice(py, 1, isize::MAX))?;
            let y = flat(&pts[1], slice(py, 0, -1))?;
            pts = if s.getattr("is_parametric")?.is_truthy()? {
                vec![x, y, pts[2].clone()]
            } else {
                vec![x, y]
            };
        } else if s.getattr("is_3Dline")?.is_truthy()? {
            let rep = |a: &B<'py>, sl: Bound<'py, PySlice>| -> PyResult<B<'py>> {
                np.getattr("repeat")?.call1((a, 3))?.get_item(sl)
            };
            let x = rep(&pts[0], slice(py, 2, isize::MAX))?;
            let y = rep(&pts[1], slice(py, 0, -2))?;
            let z = rep(&pts[2], slice(py, 1, -1))?;
            pts = if pts.len() > 3 {
                vec![x, y, z, pts[3].clone()]
            } else {
                vec![x, y, z]
            };
        }
    }
    let out = PyTuple::new(py, &pts)?.into_any();
    if s.getattr("exclude")?.len()? > 0 {
        return _insert_exclusions(s, &out);
    }
    Ok(out)
}

/// `_insert_exclusions(self, points)`: a NaN at each excluded point, between
/// two nearby evaluated points.
#[pyfunction]
pub(crate) fn _insert_exclusions<'py>(s: &B<'py>, points: &B<'py>) -> PyResult<B<'py>> {
    let py = s.py();
    let np = np(py)?;
    let mut pts: Vec<B<'py>> = points.try_iter()?.collect::<PyResult<_>>()?;
    let n = pts.len();
    let k = if n == 2 { 0 } else { n - 1 };
    let js: Vec<usize> = (0..n).filter(|j| *j != k).collect();
    let funcs: Vec<B<'py>> = s
        .getattr("_functions")?
        .try_iter()?
        .map(|f| f?.get_item(0))
        .collect::<PyResult<_>>()?;
    let nan = np.getattr("nan")?;
    let concat = np.getattr("concatenate")?;
    let any = py.import("builtins")?.getattr("any")?;
    for e in s.getattr("exclude")?.try_iter()? {
        let e = e?;
        let res = pts[k]
            .sub(&e)?
            .rich_compare(0, pyo3::basic::CompareOp::Ge)?;
        if !(any.call1((&res,))?.is_truthy()?
            && any.call1((res.call_method0("__invert__")?,))?.is_truthy()?)
        {
            continue;
        }
        let idx: isize = np
            .getattr("nanargmax")?
            .call1((&res,))?
            .extract::<isize>()?
            - 1;
        let len = pts[k].len()? as isize;
        if !(idx > 0 && idx < len - 1) {
            continue;
        }
        let ef: f64 = e.extract()?;
        let dp: f64 = pts[k].get_item(idx)?.extract()?;
        let dq: f64 = pts[k].get_item(idx + 1)?.extract()?;
        let (d1, d2) = ((ef - dp).abs(), (ef - dq).abs());
        let delta = if d2 < d1 { d2 } else { d1 } / 100.0;
        let (prev, post) = (ef - delta, ef + delta);
        let head = |a: &B<'py>| a.get_item(slice(py, 0, idx));
        let tail = |a: &B<'py>| a.get_item(slice(py, idx + 1, isize::MAX));
        pts[k] = concat.call1((PyTuple::new(
            py,
            [
                head(&pts[k])?,
                PyList::new(py, [prev, ef, post])?.into_any(),
                tail(&pts[k])?,
            ],
        )?,))?;
        for (c, j) in js.iter().enumerate() {
            let values = funcs[c].call1((np
                .getattr("array")?
                .call1((PyList::new(py, [prev, post])?,))?,))?;
            let mid = PyList::new(py, [values.get_item(0)?, nan.clone(), values.get_item(1)?])?;
            pts[*j] = concat.call1((PyTuple::new(
                py,
                [head(&pts[*j])?, mid.into_any(), tail(&pts[*j])?],
            )?,))?;
        }
    }
    Ok(PyList::new(py, pts)?.into_any())
}

/// The `start`/`end` properties: the range endpoint through `self._cast`.
#[pyfunction]
pub(crate) fn _range_end<'py>(s: &B<'py>, i: usize) -> PyResult<B<'py>> {
    let py = s.py();
    let ranges = s.getattr("ranges")?;
    if !ranges.is_truthy()? {
        return Ok(py.None().into_bound(py));
    }
    let v = ranges.get_item(0)?.get_item(i)?;
    match s.getattr("_cast")?.call1((&v,)) {
        Ok(c) => Ok(c),
        Err(e) if e.is_instance_of::<PyTypeError>(py) => Ok(v),
        Err(e) => Err(e),
    }
}

/// `List2DSeries.__init__` after `Line2DBaseSeries.__init__`.
#[pyfunction]
pub(crate) fn _list2d_init<'py>(
    s: &B<'py>,
    list_x: &B<'py>,
    list_y: &B<'py>,
    label: &B<'py>,
    kw: &Bound<'py, PyDict>,
) -> PyResult<()> {
    let py = s.py();
    let np = np(py)?;
    let (lx, ly) = (list_x.len()?, list_y.len()?);
    if lx != ly {
        return Err(PyValueError::new_err(format!(
            "The two lists of coordinates must have the same number of elements.\nReceived: len(list_x) = {lx} and len(list_y) = {ly}"
        )));
    }
    s.call_method1("_block_lambda_functions", (list_x, list_y))?;
    let r = root(py)?;
    let expr_cls = r.getattr(intern!(py, "Expr"))?;
    let ndarray = np.getattr(intern!(py, "ndarray"))?;
    let mut symbolic = false;
    for l in [list_x, list_y] {
        // A native NumPy array without object storage cannot contain Expr
        // instances. Avoid boxing every numeric scalar just to test its
        // Python type. Subclasses still run their potentially custom iterator.
        if l.get_type().is(&ndarray)
            && !l
                .getattr(intern!(py, "dtype"))?
                .getattr(intern!(py, "hasobject"))?
                .is_truthy()?
        {
            continue;
        }
        for t in l.try_iter()? {
            let t = t?;
            if t.is_instance(&expr_cls)? && !t.getattr("is_number")?.is_truthy()? {
                symbolic = true;
            }
        }
    }
    let params = s.getattr("params")?.is_truthy()?;
    if symbolic || params {
        if !params {
            return Err(PyValueError::new_err(
                "Some or all elements of the provided lists are symbolic expressions, but the ``params`` dictionary was not provided: those elements can't be evaluated.",
            ));
        }
        let tuple = r.getattr("Tuple")?;
        s.setattr(
            "list_x",
            tuple.call1(PyTuple::new(
                py,
                list_x.try_iter()?.collect::<PyResult<Vec<_>>>()?,
            )?)?,
        )?;
        s.setattr(
            "list_y",
            tuple.call1(PyTuple::new(
                py,
                list_y.try_iter()?.collect::<PyResult<Vec<_>>>()?,
            )?)?,
        )?;
    } else {
        let kwd = PyDict::new(py);
        kwd.set_item("dtype", np.getattr("float64")?)?;
        s.setattr("list_x", np.getattr("array")?.call((list_x,), Some(&kwd))?)?;
        s.setattr("list_y", np.getattr("array")?.call((list_y,), Some(&kwd))?)?;
    }
    let (x, y) = (s.getattr("list_x")?, s.getattr("list_y")?);
    s.setattr("_expr", PyTuple::new(py, [&x, &y])?)?;
    let nd = np.getattr("ndarray")?;
    if !(x.is_instance(&nd)? || y.is_instance(&nd)?) {
        s.call_method0("_check_fs")?;
    }
    s.setattr("is_polar", kget2(kw, "is_polar", "polar", false)?)?;
    s.setattr("label", label)?;
    s.setattr(
        "rendering_kw",
        kget(kw, "rendering_kw", PyDict::new(py).into_any())?,
    )?;
    let cf = s.getattr("color_func")?;
    if s.getattr("use_cm")?.is_truthy()? && cf.is_truthy()? {
        s.setattr("is_parametric", true)?;
        if cf.is_instance(&expr_cls)? {
            return Err(PyTypeError::new_err(format!(
                "{} don't support symbolic expression for `color_func`.",
                s.get_type().name()?
            )));
        }
    }
    Ok(())
}

/// `List2DSeries._get_data_helper(self)`.
#[pyfunction]
pub(crate) fn _list2d_data<'py>(s: &B<'py>) -> PyResult<B<'py>> {
    let py = s.py();
    let (mut lx, mut ly) = (s.getattr("list_x")?, s.getattr("list_y")?);
    if s.getattr("is_interactive")?.is_truthy()? {
        let np = np(py)?;
        let params = s.getattr("params")?;
        let ev = |l: &B<'py>| -> PyResult<B<'py>> {
            let kw = PyDict::new(py);
            kw.set_item("subs", &params)?;
            let vals: Vec<B<'py>> = l
                .try_iter()?
                .map(|t| t?.call_method("evalf", (), Some(&kw)))
                .collect::<PyResult<_>>()?;
            let kd = PyDict::new(py);
            kd.set_item("dtype", py.import("builtins")?.getattr("float")?)?;
            np.getattr("array")?
                .call((PyList::new(py, vals)?,), Some(&kd))
        };
        lx = ev(&lx)?;
        ly = ev(&ly)?;
    }
    s.call_method1("_eval_color_func_and_return", (lx, ly))
}

/// `List2DSeries._eval_color_func_and_return(self, *data)`.
#[pyfunction]
#[pyo3(signature = (s, *data))]
pub(crate) fn _eval_color_func_and_return<'py>(
    s: &B<'py>,
    data: &Bound<'py, PyTuple>,
) -> PyResult<B<'py>> {
    let py = s.py();
    if s.getattr("use_cm")?.is_truthy()? && s.getattr("color_func")?.is_callable() {
        let l = PyList::new(py, data.iter())?;
        l.append(s.call_method1("eval_color_func", data.clone())?)?;
        return Ok(l.into_any());
    }
    Ok(data.clone().into_any())
}

/// `LineOver1DRangeSeries.__init__` after `Line2DBaseSeries.__init__`.
#[pyfunction]
pub(crate) fn _line1d_init<'py>(
    s: &B<'py>,
    expr: &B<'py>,
    var_start_end: &B<'py>,
    label: &B<'py>,
    kw: &Bound<'py, PyDict>,
) -> PyResult<()> {
    let py = s.py();
    let r = root(py)?;
    let e = if expr.is_callable() {
        expr.clone()
    } else {
        r.getattr("sympify")?.call1((expr,))?
    };
    s.setattr("expr", e)?;
    let ex = s.getattr("expr")?;
    s.setattr(
        "_label",
        if label.is_none() {
            ex.str()?.into_any()
        } else {
            label.clone()
        },
    )?;
    s.setattr(
        "_latex_label",
        if label.is_none() {
            r.getattr("latex")?.call1((&ex,))?
        } else {
            label.clone()
        },
    )?;
    s.setattr("ranges", PyList::new(py, [var_start_end])?)?;
    s.setattr("_cast", py.get_type::<PyComplex>())?;
    s.setattr("_return", kget(kw, "return", py.None().into_bound(py))?)?;
    _post_init(s)?;
    if !s.getattr("_interactive_ranges")?.is_truthy()? {
        let r0 = s.getattr("ranges")?.get_item(0)?;
        let complex = py.get_type::<PyComplex>();
        let a = complex.call1((r0.get_item(1)?,))?;
        let b = complex.call1((r0.get_item(2)?,))?;
        if !a.getattr("imag")?.eq(b.getattr("imag")?)? {
            return Err(PyValueError::new_err(format!(
                "{} requires the imaginary part of the start and end values of the range to be the same.",
                s.get_type().name()?
            )));
        }
    }
    if s.getattr("adaptive")?.is_truthy()? && s.getattr("_return")?.is_truthy()? {
        warn(
            py,
            "The adaptive algorithm is unable to deal with complex numbers. Automatically switching to uniform meshing.",
        )?;
        s.setattr("adaptive", false)?;
    }
    Ok(())
}

/// `LineOver1DRangeSeries.__str__`.
#[pyfunction]
pub(crate) fn _line1d_str(s: &B<'_>) -> PyResult<String> {
    let py = s.py();
    let f = |t: B<'_>| -> PyResult<Py<PyAny>> {
        if t.is_instance_of::<PyComplex>() && t.getattr("imag")?.eq(0)? {
            return Ok(t.getattr("real")?.unbind());
        }
        Ok(t.unbind())
    };
    let interactive = s.getattr("is_interactive")?.is_truthy()?;
    let pre = if interactive { "interactive " } else { "" };
    let post = if interactive {
        let keys = PyTuple::new(
            py,
            s.getattr("params")?
                .call_method0("keys")?
                .try_iter()?
                .collect::<PyResult<Vec<_>>>()?,
        )?;
        format!(" and parameters {}", keys.str()?)
    } else {
        String::new()
    };
    let wrapper = _plot_expr_wrapper(&s.getattr("_return")?)?;
    let expr = wrapper.replacen("%s", s.getattr("expr")?.str()?.to_str()?, 1);
    let bounds = PyTuple::new(py, [f(s.getattr("start")?)?, f(s.getattr("end")?)?])?;
    Ok(format!(
        "{pre}cartesian line: {expr} for {} over {}{post}",
        s.getattr("var")?.str()?,
        bounds.str()?
    ))
}

/// `LineOver1DRangeSeries._adaptive_sampling(self)`.
#[pyfunction]
pub(crate) fn _line1d_adaptive<'py>(s: &B<'py>) -> PyResult<B<'py>> {
    let py = s.py();
    let lambdify = root(py)?.getattr("lambdify")?;
    let var = s.getattr("var")?;
    let expr = s.getattr("expr")?;
    let attempt = || -> PyResult<B<'py>> {
        let f = if expr.is_callable() {
            expr.clone()
        } else {
            lambdify.call1((PyList::new(py, [&var])?, &expr, s.getattr("modules")?))?
        };
        s.call_method1("_adaptive_sampling_helper", (f,))
    };
    match attempt() {
        Ok(v) => Ok(v),
        Err(err) if err.is_instance_of::<PyException>(py) => {
            let modules = s.getattr("modules")?;
            let m = if modules.is_truthy()? {
                modules.str()?.to_string()
            } else {
                "NumPy/SciPy".into()
            };
            warn(
                py,
                &format!(
                    "The evaluation with {m} failed.\n{}: {}\nTrying to evaluate the expression with Sympy, but it might be a slow operation.",
                    err.get_type(py).name()?,
                    err.value(py).str()?
                ),
            )?;
            let f = lambdify.call1((PyList::new(py, [&var])?, &expr, "sympy"))?;
            s.call_method1("_adaptive_sampling_helper", (f,))
        }
        Err(e) => Err(e),
    }
}

// `flat(x, y, z, eps=1e-3)`: whether three points are almost collinear.
// Python docstring: SymPy's (see the bela-docs crate).
#[doc = bela_docs::sympy__plotting__series__flat!()]
#[pyfunction]
#[pyo3(signature = (x, y, z, eps=1e-3))]
pub(crate) fn flat(x: &B<'_>, y: &B<'_>, z: &B<'_>, eps: f64) -> PyResult<bool> {
    let py = x.py();
    let np = np(py)?;
    let float = py.import("builtins")?.getattr("float")?;
    let a = x.sub(y)?.call_method1("astype", (&float,))?;
    let b = z.sub(y)?.call_method1("astype", (&float,))?;
    let dot = np.getattr("dot")?.call1((&a, &b))?;
    let norm = np.getattr("linalg")?.getattr("norm")?;
    let cos = dot.div(norm.call1((&a,))?.mul(norm.call1((&b,))?)?)?;
    cos.add(1)?.abs()?.lt(eps)
}

struct Sampler<'a, 'py> {
    py: Python<'py>,
    np: Bound<'py, PyModule>,
    f: &'a B<'py>,
    log: bool,
    depth: i64,
    xs: Vec<B<'py>>,
    ys: Vec<B<'py>>,
}

impl<'py> Sampler<'_, 'py> {
    fn point(&self, x: B<'py>, y: B<'py>) -> PyResult<B<'py>> {
        self.np
            .getattr("array")?
            .call1((PyList::new(self.py, [x, y])?,))
    }

    fn sample(&mut self, p: B<'py>, q: B<'py>, depth: i64) -> PyResult<()> {
        let np = self.np.clone();
        let rand: f64 = np.getattr("random")?.getattr("rand")?.call0()?.extract()?;
        let random = 0.45 + rand * 0.1;
        let (p0, q0) = (p.get_item(0)?, q.get_item(0)?);
        let xnew = if self.log {
            let l = np.getattr("log10")?;
            let lp = l.call1((&p0,))?;
            let lq = l.call1((&q0,))?;
            10i64
                .into_pyobject(self.py)?
                .into_any()
                .pow(lp.add(lq.sub(&lp)?.mul(random)?)?, self.py.None())?
        } else {
            p0.add(q0.sub(&p0)?.mul(random)?)?
        };
        let ynew = _plot_adaptive_eval(self.f, &xnew)?;
        let new_point = self.point(xnew, ynew)?;
        if depth > self.depth {
            self.xs.push(q.get_item(0)?);
            self.ys.push(q.get_item(1)?);
        } else if depth < 6 {
            self.sample(p, new_point.clone(), depth + 1)?;
            self.sample(new_point, q, depth + 1)?;
        } else if p.get_item(1)?.is_none() && q.get_item(1)?.is_none() {
            let xarray = np
                .getattr(if self.log { "logspace" } else { "linspace" })?
                .call1((&p0, &q0, 10))?;
            let yarray: Vec<B<'py>> = xarray
                .try_iter()?
                .map(|x| self.f.call1((x?,)))
                .collect::<PyResult<_>>()?;
            if !yarray.iter().all(|y| y.is_none()) {
                for i in 0..yarray.len() - 1 {
                    if !(yarray[i].is_none() && yarray[i + 1].is_none()) {
                        let a = PyList::new(self.py, [xarray.get_item(i)?, yarray[i].clone()])?
                            .into_any();
                        let b =
                            PyList::new(self.py, [xarray.get_item(i + 1)?, yarray[i + 1].clone()])?
                                .into_any();
                        self.sample(a, b, depth + 1)?;
                    }
                }
            }
        } else if p.get_item(1)?.is_none()
            || q.get_item(1)?.is_none()
            || new_point.get_item(1)?.is_none()
            || !flat(&p, &new_point, &q, 1e-3)?
        {
            self.sample(p, new_point.clone(), depth + 1)?;
            self.sample(new_point, q, depth + 1)?;
        } else {
            self.xs.push(q.get_item(0)?);
            self.ys.push(q.get_item(1)?);
        }
        Ok(())
    }
}

/// `LineOver1DRangeSeries._adaptive_sampling_helper(self, f)`: recursive
/// subdivision until consecutive points are almost collinear.
#[pyfunction]
pub(crate) fn _line1d_adaptive_helper<'py>(
    s: &B<'py>,
    f: &B<'py>,
) -> PyResult<Bound<'py, PyTuple>> {
    let py = s.py();
    let np = np(py)?;
    let log = s.getattr("xscale")?.eq("log")?;
    let depth: i64 = s.getattr("depth")?.extract()?;
    let start = s.getattr("start")?.getattr("real")?;
    let end = s.getattr("end")?.getattr("real")?;
    let f_start = _plot_adaptive_eval(f, &start)?;
    let f_end = _plot_adaptive_eval(f, &end)?;
    let mut sm = Sampler {
        py,
        np: np.clone(),
        f,
        log,
        depth,
        xs: vec![start.clone()],
        ys: vec![f_start.clone()],
    };
    let p = sm.point(start, f_start)?;
    let q = sm.point(end, f_end)?;
    sm.sample(p, q, 0)?;
    PyTuple::new(
        py,
        [
            PyList::new(py, sm.xs)?.into_any(),
            PyList::new(py, sm.ys)?.into_any(),
        ],
    )
}

/// `LineOver1DRangeSeries._uniform_sampling(self)`.
#[pyfunction]
pub(crate) fn _line1d_uniform<'py>(s: &B<'py>) -> PyResult<Bound<'py, PyTuple>> {
    let py = s.py();
    let np = np(py)?;
    let r = s.call_method0("_evaluate")?;
    let (x, result) = (r.get_item(0)?, r.get_item(1)?);
    let re = super::base::_correct_shape(&np.getattr("real")?.call1((&result,))?, &x)?;
    let im = super::base::_correct_shape(&np.getattr("imag")?.call1((&result,))?, &x)?;
    PyTuple::new(py, [x, re, im])
}

/// `LineOver1DRangeSeries._get_data_helper(self)`.
#[pyfunction]
pub(crate) fn _line1d_data<'py>(s: &B<'py>) -> PyResult<B<'py>> {
    let py = s.py();
    let np = np(py)?;
    if s.getattr("adaptive")?.is_truthy()? && !s.getattr("only_integers")?.is_truthy()? {
        let xy = s.call_method0("_adaptive_sampling")?;
        let arrays: Vec<B<'py>> = xy
            .try_iter()?
            .map(|t| np.getattr("array")?.call1((t?,)))
            .collect::<PyResult<_>>()?;
        return Ok(PyList::new(py, arrays)?.into_any());
    }
    let u = s.call_method0("_uniform_sampling")?;
    let (x, mut re, im) = (u.get_item(0)?, u.get_item(1)?, u.get_item(2)?);
    let ret = s.getattr("_return")?;
    if ret.is_none() {
        let close = np
            .getattr("isclose")?
            .call1((&im, np.getattr("zeros_like")?.call1((&im,))?))?;
        re.set_item(np.getattr("invert")?.call1((close,))?, np.getattr("nan")?)?;
    } else if ret.eq("real")? {
    } else if ret.eq("imag")? {
        re = im;
    } else if ret.eq("abs")? {
        re = np
            .getattr("sqrt")?
            .call1((re.pow(2, py.None())?.add(im.pow(2, py.None())?)?,))?;
    } else if ret.eq("arg")? {
        re = np.getattr("arctan2")?.call1((&im, &re))?;
    } else {
        return Err(PyValueError::new_err(format!(
            "`_return` not recognized. Received: {}",
            ret.str()?
        )));
    }
    Ok(PyTuple::new(py, [x, re])?.into_any())
}

// `centers_of_segments(array)`.
#[doc = ""]
#[pyfunction]
pub(crate) fn centers_of_segments<'py>(array: &B<'py>) -> PyResult<B<'py>> {
    let py = array.py();
    let np = np(py)?;
    let v = np.getattr("vstack")?.call1((PyTuple::new(
        py,
        [
            array.get_item(slice(py, 0, -1))?,
            array.get_item(slice(py, 1, isize::MAX))?,
        ],
    )?,))?;
    np.getattr("mean")?.call1((v, 0))
}

// `centers_of_faces(array)`.
#[doc = ""]
#[pyfunction]
pub(crate) fn centers_of_faces<'py>(array: &B<'py>) -> PyResult<B<'py>> {
    let py = array.py();
    let np = np(py)?;
    let s = |a: isize, b: isize| slice(py, a, b);
    let (lo, hi) = ((0, -1), (1, isize::MAX));
    let part = |r: (isize, isize), c: (isize, isize)| -> PyResult<B<'py>> {
        array.get_item(PyTuple::new(py, [s(r.0, r.1), s(c.0, c.1)])?)
    };
    let d = np.getattr("dstack")?.call1((PyTuple::new(
        py,
        [part(lo, lo)?, part(hi, lo)?, part(lo, hi)?, part(lo, lo)?],
    )?,))?;
    np.getattr("mean")?.call1((d, 2))
}

pub(crate) fn fill(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(_line2d_init, m)?)?;
    m.add_function(wrap_pyfunction!(_detect_poles_numerical_helper, m)?)?;
    m.add_function(wrap_pyfunction!(_detect_poles_symbolic_helper, m)?)?;
    m.add_function(wrap_pyfunction!(_line2d_get_data, m)?)?;
    m.add_function(wrap_pyfunction!(_insert_exclusions, m)?)?;
    m.add_function(wrap_pyfunction!(_range_end, m)?)?;
    m.add_function(wrap_pyfunction!(_list2d_init, m)?)?;
    m.add_function(wrap_pyfunction!(_list2d_data, m)?)?;
    m.add_function(wrap_pyfunction!(_eval_color_func_and_return, m)?)?;
    m.add_function(wrap_pyfunction!(_line1d_init, m)?)?;
    m.add_function(wrap_pyfunction!(_line1d_str, m)?)?;
    m.add_function(wrap_pyfunction!(_line1d_adaptive, m)?)?;
    m.add_function(wrap_pyfunction!(flat, m)?)?;
    m.add_function(wrap_pyfunction!(_line1d_adaptive_helper, m)?)?;
    m.add_function(wrap_pyfunction!(_line1d_uniform, m)?)?;
    m.add_function(wrap_pyfunction!(_line1d_data, m)?)?;
    m.add_function(wrap_pyfunction!(centers_of_segments, m)?)?;
    m.add_function(wrap_pyfunction!(centers_of_faces, m)?)?;
    Ok(())
}
