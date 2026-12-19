//! Parametric line series (2D and 3D): labels, uniform and adaptive
//! sampling of the coordinate expressions over the parameter range.
use pyo3::exceptions::PyException;
use pyo3::prelude::*;
use pyo3::types::{PyBool, PyDict, PyFloat, PyList, PySlice, PyTuple};

use super::base::{_post_init, B, kget_bool, np, root, warn};
use super::eval::_plot_adaptive_eval;
use super::line::flat;

fn latex<'py>(x: &B<'py>) -> PyResult<B<'py>> {
    root(x.py())?.getattr("latex")?.call1((x,))
}

/// `_set_parametric_line_label(self, label)`.
#[pyfunction]
pub(crate) fn _set_parametric_line_label(s: &B<'_>, label: &B<'_>) -> PyResult<()> {
    let var = s.getattr("var")?;
    let expr = s.getattr("expr")?;
    let none = label.is_none();
    s.setattr(
        "_label",
        if none {
            var.str()?.into_any()
        } else {
            label.clone()
        },
    )?;
    s.setattr(
        "_latex_label",
        if none { latex(&var)? } else { label.clone() },
    )?;
    let use_cm = s.getattr("use_cm")?;
    if use_cm.is(PyBool::new(s.py(), false).as_any()) && s.getattr("_label")?.eq(var.str()?)? {
        s.setattr("_label", expr.str()?)?;
        s.setattr("_latex_label", latex(&expr)?)?;
    }
    let mut callable = false;
    for e in expr.try_iter()? {
        callable |= e?.is_callable();
    }
    if callable && !use_cm.is_truthy()? && s.getattr("_label")?.eq(expr.str()?)? {
        s.setattr("_label", "")?;
    }
    Ok(())
}

/// `ParametricLineBaseSeries.get_label(self, use_latex=False, wrapper="$%s$")`.
#[pyfunction]
#[pyo3(signature = (s, use_latex=false, wrapper=None))]
pub(crate) fn _parametric_get_label<'py>(
    s: &B<'py>,
    use_latex: bool,
    wrapper: Option<&B<'py>>,
) -> PyResult<B<'py>> {
    let py = s.py();
    let wrapper = match wrapper {
        Some(w) => w.clone(),
        None => pyo3::types::PyString::new(py, "$%s$").into_any(),
    };
    let label = s.getattr("_label")?;
    let wrapped = |l: B<'py>| s.call_method1("_get_wrapped_label", (l, &wrapper));
    if s.getattr("use_cm")?.is_truthy()? {
        let var = s.getattr("var")?;
        if var.str()?.as_any().eq(&label)? {
            if use_latex {
                return wrapped(latex(&var)?);
            }
            return Ok(var.str()?.into_any());
        }
        return Ok(label);
    }
    if use_latex {
        if !label.eq(s.getattr("expr")?.str()?)? {
            return s.getattr("_latex_label");
        }
        return wrapped(s.getattr("_latex_label")?);
    }
    Ok(label)
}

/// `ParametricLineBaseSeries._get_data_helper(self)`.
#[pyfunction]
pub(crate) fn _parametric_data<'py>(s: &B<'py>) -> PyResult<B<'py>> {
    let py = s.py();
    let np = np(py)?;
    let coords = if s.getattr("adaptive")?.is_truthy()? {
        let c = s.call_method0("_adaptive_sampling")?;
        let v: Vec<B<'py>> = c
            .try_iter()?
            .map(|t| np.getattr("array")?.call1((t?,)))
            .collect::<PyResult<_>>()?;
        PyList::new(py, v)?.into_any()
    } else {
        s.call_method0("_uniform_sampling")?
    };
    let mut coords: Vec<B<'py>> = coords.try_iter()?.collect::<PyResult<_>>()?;
    if s.getattr("is_2Dline")?.is_truthy()? && s.getattr("is_polar")?.is_truthy()? {
        let (x, y) = (coords[0].clone(), coords[1].clone());
        let r = np
            .getattr("sqrt")?
            .call1((x.pow(2, py.None())?.add(y.pow(2, py.None())?)?,))?;
        let t = np.getattr("arctan2")?.call1((&y, &x))?;
        let last = coords[coords.len() - 1].clone();
        coords = vec![t, r, last];
    }
    if s.getattr("color_func")?.is_callable() {
        let n = coords.len();
        coords[n - 1] = s.call_method1("eval_color_func", PyTuple::new(py, &coords)?)?;
    }
    Ok(PyList::new(py, coords)?.into_any())
}

/// `ParametricLineBaseSeries._uniform_sampling(self)`: the coordinates
/// (NaN where complex), then the parameter.
#[pyfunction]
pub(crate) fn _parametric_uniform<'py>(s: &B<'py>) -> PyResult<Bound<'py, PyList>> {
    let py = s.py();
    let np = np(py)?;
    let results = s.call_method0("_evaluate")?;
    let mut out = Vec::new();
    for r in results.try_iter()? {
        let r = r?;
        let re = np.getattr("real")?.call1((&r,))?;
        let im = np.getattr("imag")?.call1((&r,))?;
        let close = np
            .getattr("isclose")?
            .call1((&im, np.getattr("zeros_like")?.call1((&im,))?))?;
        re.set_item(np.getattr("invert")?.call1((close,))?, np.getattr("nan")?)?;
        out.push(re);
    }
    let first = out.remove(0);
    out.push(first);
    PyList::new(py, out)
}

/// `get_parameter_points(self)`.
#[pyfunction]
pub(crate) fn _parameter_points<'py>(s: &B<'py>) -> PyResult<B<'py>> {
    s.call_method0("get_data")?.get_item(-1)
}

/// `ParametricLineBaseSeries.get_points(self)`.
#[pyfunction]
pub(crate) fn _parametric_points<'py>(s: &B<'py>) -> PyResult<B<'py>> {
    s.call_method0("_get_data_helper")?
        .get_item(PySlice::new(s.py(), 0, -1, 1))
}

fn coord(s: &B<'_>, e: &B<'_>) -> PyResult<Py<PyAny>> {
    Ok(if e.is_callable() {
        e.clone().unbind()
    } else {
        root(s.py())?.getattr("sympify")?.call1((e,))?.unbind()
    })
}

/// `Parametric2DLineSeries.__init__` / `Parametric3DLineSeries.__init__`
/// after `Line2DBaseSeries.__init__` (`exprs` has two or three entries).
#[pyfunction]
pub(crate) fn _parametric_init<'py>(
    s: &B<'py>,
    exprs: &Bound<'py, PyTuple>,
    var_start_end: &B<'py>,
    label: &B<'py>,
    kw: &Bound<'py, PyDict>,
) -> PyResult<()> {
    let py = s.py();
    let names = ["expr_x", "expr_y", "expr_z"];
    let mut es = Vec::new();
    for (name, e) in names.iter().zip(exprs.iter()) {
        let c = coord(s, &e)?;
        s.setattr(*name, &c)?;
        es.push(c);
    }
    s.setattr("expr", PyTuple::new(py, es)?)?;
    s.setattr("ranges", PyList::new(py, [var_start_end])?)?;
    s.setattr("_cast", py.get_type::<PyFloat>())?;
    let three = exprs.len() == 3;
    if three {
        s.setattr("adaptive", false)?;
    }
    s.setattr("use_cm", kget_bool(kw, "use_cm", true)?)?;
    _set_parametric_line_label(s, label)?;
    _post_init(s)?;
    if three {
        for n in ["_xlim", "_ylim", "_zlim"] {
            s.setattr(n, py.None())?;
        }
    }
    Ok(())
}

/// `__str__` of the parametric lines.
#[pyfunction]
pub(crate) fn _parametric_str(s: &B<'_>) -> PyResult<String> {
    let py = s.py();
    let three = s.getattr("is_3Dline")?.is_truthy()?;
    let mut parts = vec![
        s.getattr("expr_x")?.str()?.to_string(),
        s.getattr("expr_y")?.str()?.to_string(),
    ];
    if three {
        parts.push(s.getattr("expr_z")?.str()?.to_string());
    }
    let bounds = PyTuple::new(py, [s.getattr("start")?, s.getattr("end")?])?;
    let text = format!(
        "{}parametric cartesian line: ({}) for {} over {}",
        if three { "3D " } else { "" },
        parts.join(", "),
        s.getattr("var")?.str()?,
        bounds.str()?
    );
    super::base::_str_helper(s, &text)
}

/// `Parametric2DLineSeries._adaptive_sampling(self)`.
#[pyfunction]
pub(crate) fn _parametric_adaptive<'py>(s: &B<'py>) -> PyResult<B<'py>> {
    let py = s.py();
    let lambdify = root(py)?.getattr("lambdify")?;
    let var = PyList::new(py, [s.getattr("var")?])?;
    let (ex, ey) = (s.getattr("expr_x")?, s.getattr("expr_y")?);
    let attempt = || -> PyResult<B<'py>> {
        let (fx, fy) = if ex.is_callable() && ey.is_callable() {
            (ex.clone(), ey.clone())
        } else {
            (lambdify.call1((&var, &ex))?, lambdify.call1((&var, &ey))?)
        };
        s.call_method1("_adaptive_sampling_helper", (fx, fy))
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
            let fx = lambdify.call1((&var, &ex, "sympy"))?;
            let fy = lambdify.call1((&var, &ey, "sympy"))?;
            s.call_method1("_adaptive_sampling_helper", (fx, fy))
        }
        Err(e) => Err(e),
    }
}

struct Sampler<'a, 'py> {
    py: Python<'py>,
    np: Bound<'py, PyModule>,
    fx: &'a B<'py>,
    fy: &'a B<'py>,
    depth: i64,
    xs: Vec<B<'py>>,
    ys: Vec<B<'py>>,
    ps: Vec<B<'py>>,
}

impl<'py> Sampler<'_, 'py> {
    fn sample(&mut self, pp: B<'py>, pq: B<'py>, p: B<'py>, q: B<'py>, depth: i64) -> PyResult<()> {
        let np = self.np.clone();
        let rand: f64 = np.getattr("random")?.getattr("rand")?.call0()?.extract()?;
        let random = 0.45 + rand * 0.1;
        let pnew = pp.add(pq.sub(&pp)?.mul(random)?)?;
        let xnew = _plot_adaptive_eval(self.fx, &pnew)?;
        let ynew = _plot_adaptive_eval(self.fy, &pnew)?;
        let new_point = np
            .getattr("array")?
            .call1((PyList::new(self.py, [xnew, ynew])?,))?;
        let none = |v: &B<'py>, i: usize| -> PyResult<bool> { Ok(v.get_item(i)?.is_none()) };
        if depth > self.depth {
            self.xs.push(q.get_item(0)?);
            self.ys.push(q.get_item(1)?);
            self.ps.push(pp);
        } else if depth < 6 {
            self.sample(pp, pnew.clone(), p, new_point.clone(), depth + 1)?;
            self.sample(pnew, pq, new_point, q, depth + 1)?;
        } else if (none(&p, 0)? && none(&q, 1)?) || (none(&p, 1)? && none(&q, 1)?) {
            let params = np.getattr("linspace")?.call1((&pp, &pq, 10))?;
            let mut xa = Vec::new();
            let mut ya = Vec::new();
            for t in params.try_iter()? {
                let t = t?;
                xa.push(_plot_adaptive_eval(self.fx, &t)?);
                ya.push(_plot_adaptive_eval(self.fy, &t)?);
            }
            if !xa.iter().zip(&ya).all(|(x, y)| x.is_none() && y.is_none()) {
                for i in 0..ya.len() - 1 {
                    if (!xa[i].is_none() && !ya[i].is_none())
                        || (!xa[i + 1].is_none() && !ya[i + 1].is_none())
                    {
                        let a = PyList::new(self.py, [xa[i].clone(), ya[i].clone()])?.into_any();
                        let b = PyList::new(self.py, [xa[i + 1].clone(), ya[i + 1].clone()])?
                            .into_any();
                        // The source passes the same parameter twice here.
                        self.sample(params.get_item(i)?, params.get_item(i)?, a, b, depth + 1)?;
                    }
                }
            }
        } else if none(&p, 0)?
            || none(&p, 1)?
            || none(&q, 1)?
            || none(&q, 0)?
            || !flat(&p, &new_point, &q, 1e-3)?
        {
            self.sample(pp, pnew.clone(), p, new_point.clone(), depth + 1)?;
            self.sample(pnew, pq, new_point, q, depth + 1)?;
        } else {
            self.xs.push(q.get_item(0)?);
            self.ys.push(q.get_item(1)?);
            self.ps.push(pp);
        }
        Ok(())
    }
}

/// `Parametric2DLineSeries._adaptive_sampling_helper(self, f_x, f_y)`.
#[pyfunction]
pub(crate) fn _parametric_adaptive_helper<'py>(
    s: &B<'py>,
    f_x: &B<'py>,
    f_y: &B<'py>,
) -> PyResult<Bound<'py, PyTuple>> {
    let py = s.py();
    let (start, end) = (s.getattr("start")?, s.getattr("end")?);
    let sx = _plot_adaptive_eval(f_x, &start)?;
    let sy = _plot_adaptive_eval(f_y, &start)?;
    let ex = _plot_adaptive_eval(f_x, &end)?;
    let ey = _plot_adaptive_eval(f_y, &end)?;
    let mut sm = Sampler {
        py,
        np: np(py)?,
        fx: f_x,
        fy: f_y,
        depth: s.getattr("depth")?.extract()?,
        xs: vec![sx.clone()],
        ys: vec![sy.clone()],
        ps: vec![start.clone()],
    };
    let a = PyList::new(py, [sx, sy])?.into_any();
    let b = PyList::new(py, [ex, ey])?.into_any();
    sm.sample(start, end, a, b, 0)?;
    PyTuple::new(
        py,
        [
            PyList::new(py, sm.xs)?.into_any(),
            PyList::new(py, sm.ys)?.into_any(),
            PyList::new(py, sm.ps)?.into_any(),
        ],
    )
}

/// `Parametric3DLineSeries.get_data(self)`: the line data, recording the
/// coordinate limits.
#[pyfunction]
pub(crate) fn _parametric3d_data<'py>(s: &B<'py>) -> PyResult<Bound<'py, PyTuple>> {
    let py = s.py();
    let np = np(py)?;
    let d = super::line::_line2d_get_data(s)?;
    let v: Vec<B<'py>> = d.try_iter()?.collect::<PyResult<_>>()?;
    let lim = |a: &B<'py>| -> PyResult<Bound<'py, PyTuple>> {
        PyTuple::new(
            py,
            [
                np.getattr("amin")?.call1((a,))?,
                np.getattr("amax")?.call1((a,))?,
            ],
        )
    };
    s.setattr("_xlim", lim(&v[0])?)?;
    s.setattr("_ylim", lim(&v[1])?)?;
    s.setattr("_zlim", lim(&v[2])?)?;
    PyTuple::new(py, v)
}

pub(crate) fn fill(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(_set_parametric_line_label, m)?)?;
    m.add_function(wrap_pyfunction!(_parametric_get_label, m)?)?;
    m.add_function(wrap_pyfunction!(_parametric_data, m)?)?;
    m.add_function(wrap_pyfunction!(_parametric_uniform, m)?)?;
    m.add_function(wrap_pyfunction!(_parameter_points, m)?)?;
    m.add_function(wrap_pyfunction!(_parametric_points, m)?)?;
    m.add_function(wrap_pyfunction!(_parametric_init, m)?)?;
    m.add_function(wrap_pyfunction!(_parametric_str, m)?)?;
    m.add_function(wrap_pyfunction!(_parametric_adaptive, m)?)?;
    m.add_function(wrap_pyfunction!(_parametric_adaptive_helper, m)?)?;
    m.add_function(wrap_pyfunction!(_parametric3d_data, m)?)?;
    Ok(())
}
