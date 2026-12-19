//! `BaseSeries`: the state every data series shares (expressions, ranges,
//! discretization, parameters, transforms, labels) and the uniform-mesh
//! evaluation of its expressions. The Python class is a shell whose methods
//! land here with `self`.
use pyo3::exceptions::{PyNotImplementedError, PyTypeError, PyValueError};
use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{PyComplex, PyDict, PyList, PySet, PyString, PyTuple};

use super::eval::_plot_uniform_eval;
use crate::plotting::utils::_get_free_symbols;

pub(crate) type B<'py> = Bound<'py, PyAny>;

pub(crate) fn root(py: Python<'_>) -> PyResult<Bound<'_, PyModule>> {
    py.import("sympy_bela.sympy")
}

pub(crate) fn np(py: Python<'_>) -> PyResult<Bound<'_, PyModule>> {
    py.import("numpy")
}

pub(crate) fn warn(py: Python<'_>, msg: &str) -> PyResult<()> {
    py.import("warnings")?.call_method1("warn", (msg,))?;
    Ok(())
}

/// `kwargs.get(key, default)`.
pub(crate) fn kget<'py>(kw: &Bound<'py, PyDict>, key: &str, default: B<'py>) -> PyResult<B<'py>> {
    if kw.is_empty() {
        return Ok(default);
    }
    Ok(kw.get_item(key)?.unwrap_or(default))
}

pub(crate) fn kget_bool<'py>(
    kw: &Bound<'py, PyDict>,
    key: &str,
    default: bool,
) -> PyResult<B<'py>> {
    kget(
        kw,
        key,
        pyo3::types::PyBool::new(kw.py(), default)
            .to_owned()
            .into_any(),
    )
}

/// `kwargs.get(a, kwargs.get(b, default))`.
pub(crate) fn kget2<'py>(
    kw: &Bound<'py, PyDict>,
    a: &str,
    b: &str,
    default: bool,
) -> PyResult<B<'py>> {
    let inner = kget_bool(kw, b, default)?;
    kget(kw, a, inner)
}

pub(crate) fn has_iter(x: &B<'_>) -> PyResult<bool> {
    (crate::host().has_attr)(x, "__iter__")
}

/// `exprs if hasattr(exprs, "__iter__") else [exprs]`, as a list.
pub(crate) fn as_list<'py>(x: &B<'py>) -> PyResult<Vec<B<'py>>> {
    if has_iter(x)? {
        x.try_iter()?.collect()
    } else {
        Ok(vec![x.clone()])
    }
}

fn sorted_by_name<'py>(py: Python<'py>, items: B<'py>) -> PyResult<B<'py>> {
    let kw = PyDict::new(py);
    kw.set_item(
        "key",
        py.import("operator")?
            .getattr("attrgetter")?
            .call1(("name",))?,
    )?;
    py.import("builtins")?
        .getattr("sorted")?
        .call((items,), Some(&kw))
}

/// `_set_discretization_points(kwargs, pt)`: the old point-count keywords
/// mapped to `n`, `n1`, `n2` for the series type `pt`.
#[pyfunction]
pub(crate) fn _set_discretization_points<'py>(
    kwargs: &Bound<'py, PyDict>,
    pt: &B<'py>,
) -> PyResult<Bound<'py, PyDict>> {
    let py = kwargs.py();
    if kwargs.is_empty() {
        return Ok(kwargs.clone());
    }
    for (k, v) in [
        ("nb_of_points", "n"),
        ("nb_of_points_x", "n1"),
        ("nb_of_points_y", "n2"),
        ("nb_of_points_u", "n1"),
        ("nb_of_points_v", "n2"),
        ("points", "n"),
    ] {
        if kwargs.contains(k)? {
            let val = kwargs.call_method1("pop", (k,))?;
            kwargs.set_item(v, val)?;
        }
    }
    let series = py.import("sympy_bela.plotting.series")?;
    let is_one = |names: &[&str]| -> PyResult<bool> {
        for n in names {
            if let Ok(c) = series.getattr(*n)
                && c.is(pt)
            {
                return Ok(true);
            }
        }
        Ok(false)
    };
    if let Some(n) = kwargs.get_item("n")? {
        if is_one(&[
            "LineOver1DRangeSeries",
            "Parametric2DLineSeries",
            "Parametric3DLineSeries",
        ])? {
            kwargs.set_item("n1", &n)?;
            if has_iter(&n)? && n.len()? > 0 {
                kwargs.set_item("n1", n.get_item(0)?)?;
            }
        } else if is_one(&[
            "SurfaceOver2DRangeSeries",
            "ContourSeries",
            "ParametricSurfaceSeries",
            "ImplicitSeries",
        ])? {
            if has_iter(&n)? && n.len()? > 1 {
                kwargs.set_item("n1", n.get_item(0)?)?;
                kwargs.set_item("n2", n.get_item(1)?)?;
            } else {
                kwargs.set_item("n1", &n)?;
                kwargs.set_item("n2", &n)?;
            }
        }
    }
    Ok(kwargs.clone())
}

/// `BaseSeries.__init__(self, *args, **kwargs)`.
#[pyfunction]
pub(crate) fn _base_init<'py>(s: &B<'py>, kwargs: &Bound<'py, PyDict>) -> PyResult<()> {
    let py = s.py();
    let kw = _set_discretization_points(&kwargs.copy()?, &s.get_type().into_any())?;
    s.setattr(
        intern!(py, "only_integers"),
        kget_bool(&kw, "only_integers", false)?,
    )?;
    s.setattr(
        intern!(py, "modules"),
        kget(&kw, "modules", py.None().into_bound(py))?,
    )?;
    s.setattr(
        intern!(py, "show_in_legend"),
        kget_bool(&kw, "show_in_legend", true)?,
    )?;
    s.setattr(intern!(py, "colorbar"), kget_bool(&kw, "colorbar", true)?)?;
    s.setattr(intern!(py, "use_cm"), kget_bool(&kw, "use_cm", false)?)?;
    s.setattr(
        intern!(py, "is_polar"),
        kget2(&kw, "is_polar", "polar", false)?,
    )?;
    s.setattr(
        intern!(py, "is_point"),
        kget2(&kw, "is_point", "point", false)?,
    )?;
    s.setattr(intern!(py, "_label"), "")?;
    s.setattr(intern!(py, "_latex_label"), "")?;
    s.setattr(intern!(py, "_ranges"), PyList::empty(py))?;
    let int = py.import("builtins")?.getattr("int")?;
    let big_n = s.getattr(intern!(py, "_N"))?;
    let n = PyList::empty(py);
    for k in ["n1", "n2", "n3"] {
        n.append(int.call1((kget(&kw, k, big_n.clone())?,))?)?;
    }
    s.setattr(intern!(py, "_n"), n)?;
    let scales = PyList::empty(py);
    for k in ["xscale", "yscale", "zscale"] {
        scales.append(kget(&kw, k, PyString::new(py, "linear").into_any())?)?;
    }
    s.setattr(intern!(py, "_scales"), scales)?;
    let params = kget(&kw, "params", PyDict::new(py).into_any())?;
    s.setattr(intern!(py, "_params"), &params)?;
    if !params.is_instance_of::<PyDict>() {
        return Err(PyTypeError::new_err(
            "`params` must be a dictionary mapping symbols to numeric values.",
        ));
    }
    if params.len()? > 0 {
        s.setattr(intern!(py, "is_interactive"), true)?;
    }
    s.setattr(
        "rendering_kw",
        kget(&kw, "rendering_kw", PyDict::new(py).into_any())?,
    )?;
    let mut ts = Vec::new();
    for k in ["tx", "ty", "tz", "tp"] {
        let t = kget(&kw, k, py.None().into_bound(py))?;
        s.setattr(format!("_{k}").as_str(), &t)?;
        ts.push(t);
    }
    if !ts.iter().all(|t| t.is_callable() || t.is_none()) {
        return Err(PyTypeError::new_err(
            "`tx`, `ty`, `tz`, `tp` must be functions.",
        ));
    }
    s.setattr(intern!(py, "_functions"), PyList::empty(py))?;
    s.setattr(intern!(py, "_signature"), PyList::empty(py))?;
    s.setattr(
        "_force_real_eval",
        kget(&kw, "force_real_eval", py.None().into_bound(py))?,
    )?;
    s.setattr(intern!(py, "_discretized_domain"), py.None())?;
    s.setattr(intern!(py, "_interactive_ranges"), false)?;
    s.setattr(intern!(py, "_needs_to_be_int"), PyList::empty(py))?;
    s.setattr(intern!(py, "color_func"), py.None())?;
    s.setattr(intern!(py, "_eval_color_func_with_signature"), false)?;
    Ok(())
}

/// `_block_lambda_functions(self, *exprs)`.
#[pyfunction]
#[pyo3(signature = (s, *exprs))]
pub(crate) fn _block_lambda_functions(s: &B<'_>, exprs: &Bound<'_, PyTuple>) -> PyResult<()> {
    if exprs.iter().any(|e| e.is_callable()) {
        return Err(PyTypeError::new_err(format!(
            "{} requires a symbolic expression.",
            s.get_type().name()?
        )));
    }
    Ok(())
}

fn first_items<'py>(py: Python<'py>, ranges: &B<'py>) -> PyResult<Bound<'py, PyList>> {
    let l = PyList::empty(py);
    for r in ranges.try_iter()? {
        l.append(r?.get_item(0)?)?;
    }
    Ok(l)
}

/// `_check_fs(self)`: every free symbol is a range variable or a parameter.
#[pyfunction]
pub(crate) fn _check_fs(s: &B<'_>) -> PyResult<()> {
    let py = s.py();
    let (exprs, ranges) = (s.getattr("expr")?, s.getattr("ranges")?);
    let (params, label) = (s.getattr("params")?, s.getattr("label")?);
    let list = PyList::new(py, as_list(&exprs)?)?;
    if list.iter().any(|e| e.is_callable()) {
        return Ok(());
    }
    let mut fs = _get_free_symbols(list.as_any())?
        .call_method1("difference", (params.call_method0("keys")?,))?;
    if !ranges.is_none() {
        fs = fs.call_method1("difference", (first_items(py, &ranges)?,))?;
    }
    if fs.len()? > 0 {
        let shown = if ranges.is_none() {
            PyTuple::new(py, [list.as_any(), &label])?
        } else {
            PyTuple::new(py, [list.as_any(), &ranges, &label])?
        };
        return Err(PyValueError::new_err(format!(
            "Incompatible expression and parameters.\nExpression: {}\nparams: {}\nSpecify what these symbols represent: {}\nAre they ranges or parameters?",
            shown.str()?,
            params.str()?,
            fs.str()?
        )));
    }
    let range_symbols = first_items(py, &ranges)?;
    for r in ranges.try_iter()? {
        let r = r?;
        let fs = PySet::empty(py)?;
        for e in r
            .get_item(pyo3::types::PySlice::new(py, 1, isize::MAX, 1))?
            .try_iter()?
        {
            for f in e?.getattr("free_symbols")?.try_iter()? {
                fs.add(f?)?;
            }
        }
        for t in range_symbols.iter() {
            if fs.contains(&t)? {
                return Err(PyValueError::new_err(format!(
                    "Range symbols can't be included into minimum and maximum of a range. Received range: {}",
                    r.str()?
                )));
            }
        }
        if fs.len() > 0 {
            s.setattr("_interactive_ranges", true)?;
        }
        let remaining = fs.call_method1("difference", (params.call_method0("keys")?,))?;
        if remaining.len()? > 0 {
            return Err(PyValueError::new_err(format!(
                "Unknown symbols found in plotting range: {}. Are the following parameters? {}",
                r.str()?,
                remaining.str()?
            )));
        }
    }
    Ok(())
}

/// `_create_lambda_func(self)`: the default and the SymPy-backed fallback
/// numerical functions of each expression.
#[pyfunction]
pub(crate) fn _create_lambda_func(s: &B<'_>) -> PyResult<()> {
    let py = s.py();
    let r = root(py)?;
    let lambdify = r.getattr("lambdify")?;
    let expr = s.getattr("expr")?;
    let exprs = as_list(&expr)?;
    if !exprs.iter().any(|e| e.is_callable()) {
        let fs = _get_free_symbols(PyList::new(py, &exprs)?.as_any())?;
        let sig = sorted_by_name(py, fs.into_any())?;
        s.setattr("_signature", &sig)?;
        let funcs = PyList::empty(py);
        for e in &exprs {
            let kw = PyDict::new(py);
            kw.set_item("modules", s.getattr("modules")?)?;
            let f1 = lambdify.call((&sig, e), Some(&kw))?;
            let kw2 = PyDict::new(py);
            kw2.set_item("modules", "sympy")?;
            kw2.set_item("dummify", true)?;
            let f2 = lambdify.call((&sig, e), Some(&kw2))?;
            funcs.append(PyList::new(py, [f1, f2])?)?;
        }
        s.setattr("_functions", funcs)?;
    } else {
        let sig = sorted_by_name(py, first_items(py, &s.getattr("ranges")?)?.into_any())?;
        s.setattr("_signature", &sig)?;
        let funcs = PyList::empty(py);
        for e in &exprs {
            funcs.append(PyTuple::new(py, [e.clone(), py.None().into_bound(py)])?)?;
        }
        s.setattr("_functions", funcs)?;
    }
    let cf = s.getattr("color_func")?;
    if cf.is_instance(&r.getattr("Expr")?)? {
        s.setattr(
            "color_func",
            lambdify.call1((s.getattr("_signature")?, cf))?,
        )?;
        s.setattr("_eval_color_func_with_signature", true)?;
    }
    Ok(())
}

/// `_update_range_value(self, t)`: a range endpoint as a complex.
#[pyfunction]
pub(crate) fn _update_range_value<'py>(s: &B<'py>, t: &B<'py>) -> PyResult<B<'py>> {
    let complex = s.py().get_type::<PyComplex>();
    if !s.getattr("_interactive_ranges")?.is_truthy()? {
        return complex.call1((t,));
    }
    complex.call1((t.call_method1("subs", (s.getattr("params")?,))?,))
}

/// `BaseSeries._discretize(start, end, N, scale, only_integers)`.
#[pyfunction]
#[pyo3(signature = (start, end, N, scale="linear", only_integers=false))]
#[allow(non_snake_case)]
pub(crate) fn _discretize<'py>(
    start: &B<'py>,
    end: &B<'py>,
    N: &B<'py>,
    scale: &str,
    only_integers: bool,
) -> PyResult<B<'py>> {
    let py = start.py();
    let np = np(py)?;
    let (mut start, mut end, mut n) = (start.clone(), end.clone(), N.clone());
    if only_integers {
        let int = py.import("builtins")?.getattr("int")?;
        start = int.call1((start,))?;
        end = int.call1((end,))?;
        n = end.sub(&start)?.add(1)?;
    }
    np.getattr(if scale == "linear" {
        "linspace"
    } else {
        "geomspace"
    })?
    .call1((start, end, n))
}

/// `BaseSeries._correct_shape(a, b)`: `a` as an array shaped like `b`.
#[pyfunction]
pub(crate) fn _correct_shape<'py>(a: &B<'py>, b: &B<'py>) -> PyResult<B<'py>> {
    let np = np(a.py())?;
    let mut a = a.clone();
    if !a.is_instance(&np.getattr("ndarray")?)? {
        a = np.getattr("array")?.call1((a,))?;
    }
    let (sa, sb) = (a.getattr("shape")?, b.getattr("shape")?);
    if !sa.eq(&sb)? {
        a = if sa.len()? == 0 {
            a.mul(np.getattr("ones_like")?.call1((b,))?)?
        } else {
            a.call_method1("reshape", (sb,))?
        };
    }
    Ok(a)
}

/// `_create_discretized_domain(self)`.
#[pyfunction]
pub(crate) fn _create_discretized_domain(s: &B<'_>) -> PyResult<()> {
    let py = s.py();
    let symbols = PyList::empty(py);
    let discr = PyList::empty(py);
    let n = s.getattr("n")?;
    let scales = s.getattr("scales")?;
    let only_int = s.getattr("only_integers")?.is_truthy()?;
    let needs_int = s.getattr("_needs_to_be_int")?;
    for (i, r) in s.getattr("ranges")?.try_iter()?.enumerate() {
        let r = r?;
        let sym = r.get_item(0)?;
        symbols.append(&sym)?;
        let c_start = _update_range_value(s, &r.get_item(1)?)?;
        let c_end = _update_range_value(s, &r.get_item(2)?)?;
        let (si, ei) = (c_start.getattr("imag")?, c_end.getattr("imag")?);
        let real = si.eq(&ei)? && ei.eq(0)?;
        let start = if real {
            c_start.getattr("real")?
        } else {
            c_start.clone()
        };
        let end = if real {
            c_end.getattr("real")?
        } else {
            c_end.clone()
        };
        let integer = only_int || needs_int.contains(&sym)?;
        let mut d = _discretize(
            &start,
            &end,
            &n.get_item(i)?,
            scales.get_item(i)?.extract::<String>()?.as_str(),
            integer,
        )?;
        if !s.getattr("_force_real_eval")?.is_truthy()?
            && !integer
            && !d.getattr("dtype")?.eq("complex")?
        {
            let j = PyComplex::from_doubles(py, 0.0, 1.0);
            d = d.add(j.mul(&si)?)?;
        }
        if integer {
            d = d.call_method1("astype", (py.import("builtins")?.getattr("int")?,))?;
        }
        discr.append(d)?;
    }
    s.call_method1("_create_discretized_domain_helper", (symbols, discr))?;
    Ok(())
}

/// `_create_discretized_domain_helper(self, discr_symbols, discretizations)`.
#[pyfunction]
pub(crate) fn _create_discretized_domain_helper(
    s: &B<'_>,
    symbols: &B<'_>,
    discr: &B<'_>,
) -> PyResult<()> {
    let py = s.py();
    let ij = s.getattr("is_3Dvector")?.is_truthy()?
        || (s.getattr("is_3Dsurface")?.is_truthy()? && s.getattr("is_implicit")?.is_truthy()?);
    let kw = PyDict::new(py);
    kw.set_item("indexing", if ij { "ij" } else { "xy" })?;
    let args = PyTuple::new(py, discr.try_iter()?.collect::<PyResult<Vec<_>>>()?)?;
    let meshes = np(py)?.getattr("meshgrid")?.call(args, Some(&kw))?;
    let d = PyDict::new(py);
    for (k, v) in symbols.try_iter()?.zip(meshes.try_iter()?) {
        d.set_item(k?, v?)?;
    }
    s.setattr("_discretized_domain", d)
}

/// `_aggregate_args(self)`: the lambda arguments in signature order.
#[pyfunction]
pub(crate) fn _aggregate_args<'py>(s: &B<'py>) -> PyResult<Bound<'py, PyList>> {
    let py = s.py();
    let params = s.getattr("_params")?;
    let needs_int = s.getattr("_needs_to_be_int")?;
    let force_real = s.getattr("_force_real_eval")?.is_truthy()?;
    let domain = s.getattr("_discretized_domain")?;
    let out = PyList::empty(py);
    for sym in s.getattr("_signature")?.try_iter()? {
        let sym = sym?;
        if params.call_method0("keys")?.contains(&sym)? {
            let v = params.get_item(&sym)?;
            out.append(if needs_int.contains(&sym)? {
                py.import("builtins")?.getattr("int")?.call1((v,))?
            } else if force_real {
                v
            } else {
                py.get_type::<PyComplex>().call1((v,))?
            })?;
        } else {
            out.append(domain.get_item(&sym)?)?;
        }
    }
    Ok(out)
}

/// `_evaluate(self, cast_to_real=True)`: the meshes and the complex results
/// of each expression.
#[pyfunction]
#[pyo3(signature = (s, cast_to_real=true))]
pub(crate) fn _evaluate<'py>(s: &B<'py>, cast_to_real: bool) -> PyResult<Bound<'py, PyList>> {
    let py = s.py();
    let np = np(py)?;
    if !s.getattr("_functions")?.is_truthy()? {
        s.call_method0("_create_lambda_func")?;
    }
    if !s.getattr("_discretized_domain")?.is_truthy()?
        || s.getattr("_interactive_ranges")?.is_truthy()?
    {
        s.call_method0("_create_discretized_domain")?;
    }
    let domain = s.getattr("_discretized_domain")?;
    let mut discr = Vec::new();
    for r in s.getattr("ranges")?.try_iter()? {
        discr.push(domain.get_item(r?.get_item(0)?)?);
    }
    let args = _aggregate_args(s)?;
    let complex = py.get_type::<PyComplex>();
    let mut results = Vec::new();
    for f in s.getattr("_functions")?.try_iter()? {
        let f = f?;
        // The source calls `_uniform_eval(*f, *args)`: `modules` stays None.
        let r = _plot_uniform_eval(
            &f.get_item(0)?,
            &f.get_item(1)?,
            &args.to_tuple(),
            None,
            false,
            false,
        )?;
        let r = _correct_shape(&np.getattr("array")?.call1((r,))?, &discr[0])?;
        results.push(r.call_method1("astype", (&complex,))?);
    }
    let out = PyList::empty(py);
    for d in discr {
        out.append(if cast_to_real {
            np.getattr("real")?
                .call1((d.call_method1("astype", (&complex,))?,))?
        } else {
            d
        })?;
    }
    for r in results {
        out.append(r)?;
    }
    Ok(out)
}

/// The `expr` setter: sympify, record the summation indices that need
/// integer values, and switch to real evaluation for functions NumPy can't
/// take complex arguments to.
#[pyfunction]
pub(crate) fn _set_expr(s: &B<'_>, e: &B<'_>) -> PyResult<()> {
    let py = s.py();
    let r = root(py)?;
    let is_iter = has_iter(e)?;
    let is_callable = if is_iter {
        as_list(e)?.iter().any(|t| t.is_callable())
    } else {
        e.is_callable()
    };
    if is_callable {
        return s.setattr("_expr", e);
    }
    let expr = if is_iter {
        r.getattr("Tuple")?.call1(PyTuple::new(py, as_list(e)?)?)?
    } else {
        r.getattr("sympify")?.call1((e,))?
    };
    s.setattr("_expr", &expr)?;
    let symbol = r.getattr("Symbol")?;
    let needs = PySet::empty(py)?;
    for t in expr
        .call_method1("atoms", (r.getattr("Sum")?, r.getattr("Product")?))?
        .try_iter()?
    {
        let args = t?.getattr("args")?;
        for a in args
            .get_item(pyo3::types::PySlice::new(py, 1, isize::MAX, 1))?
            .try_iter()?
        {
            let last = a?.get_item(-1)?;
            if last.is_instance(&symbol)? {
                needs.add(last)?;
            }
        }
    }
    s.setattr("_needs_to_be_int", PyList::new(py, needs.iter())?)?;
    let names = ["ceiling", "floor", "atan2", "frac", "zeta"];
    let pf: Vec<B<'_>> = names
        .iter()
        .map(|n| r.getattr(*n))
        .collect::<PyResult<_>>()?;
    if !s
        .getattr("_force_real_eval")?
        .is(pyo3::types::PyBool::new(py, true).as_any())
    {
        let mut check = Vec::new();
        for f in &pf {
            check.push(expr.call_method1("has", (f,))?.is_truthy()?);
        }
        let any = check.iter().any(|c| *c);
        s.setattr("_force_real_eval", any)?;
        let modules = s.getattr("modules")?;
        let numpyish = modules.is_none()
            || (modules.is_instance_of::<PyString>() && modules.contains("numpy")?);
        if any && numpyish {
            let funcs: Vec<B<'_>> = pf
                .iter()
                .zip(&check)
                .filter(|(_, c)| **c)
                .map(|(f, _)| f.clone())
                .collect();
            warn(
                py,
                &format!(
                    "NumPy is unable to evaluate with complex numbers some of the functions included in this symbolic expression: {}. Hence, the evaluation will use real numbers. If you believe the resulting plot is incorrect, change the evaluation module by setting the `modules` keyword argument.",
                    PyList::new(py, funcs)?.str()?
                ),
            )?;
        }
    }
    if s.getattr("_functions")?.is_truthy()? {
        s.call_method0("_create_lambda_func")?;
    }
    Ok(())
}

/// `_line_surface_color(self, prop, val)`.
#[pyfunction]
pub(crate) fn _line_surface_color(s: &B<'_>, prop: &str, val: &B<'_>) -> PyResult<()> {
    let py = s.py();
    s.setattr(prop, val)?;
    if val.is_callable() || val.is_instance(&root(py)?.getattr("Expr")?)? {
        s.setattr("color_func", val)?;
        s.setattr(prop, py.None())?;
    } else if !val.is_none() {
        s.setattr("color_func", py.None())?;
    }
    Ok(())
}

/// The `n` setter.
#[pyfunction]
pub(crate) fn _set_n(s: &B<'_>, v: &B<'_>) -> PyResult<()> {
    let n = s.getattr("_n")?;
    if !has_iter(v)? {
        n.set_item(0, v)?;
    } else {
        n.set_item(
            pyo3::types::PySlice::new(s.py(), 0, v.len()? as isize, 1),
            v,
        )?;
    }
    if s.getattr("_discretized_domain")?.is_truthy()? {
        s.call_method0("_create_discretized_domain")?;
    }
    Ok(())
}

/// The `scales` setter.
#[pyfunction]
pub(crate) fn _set_scales(s: &B<'_>, v: &B<'_>) -> PyResult<()> {
    let sc = s.getattr("_scales")?;
    if v.is_instance_of::<PyString>() {
        sc.set_item(0, v)
    } else {
        sc.set_item(
            pyo3::types::PySlice::new(s.py(), 0, v.len()? as isize, 1),
            v,
        )
    }
}

/// The `rendering_kw` setter.
#[pyfunction]
pub(crate) fn _set_rendering_kw(s: &B<'_>, kwargs: &B<'_>) -> PyResult<()> {
    let py = s.py();
    if kwargs.is_instance_of::<PyDict>() {
        return s.setattr("_rendering_kw", kwargs);
    }
    s.setattr("_rendering_kw", PyDict::new(py))?;
    if !kwargs.is_none() {
        warn(
            py,
            &format!(
                "`rendering_kw` must be a dictionary, instead an object of type {} was received. Automatically setting `rendering_kw` to an empty dictionary",
                kwargs.get_type().str()?
            ),
        )?;
    }
    Ok(())
}

/// `_post_init(self)`.
#[pyfunction]
pub(crate) fn _post_init(s: &B<'_>) -> PyResult<()> {
    let py = s.py();
    let expr = s.getattr("expr")?;
    let callable = as_list(&expr)?.iter().any(|e| e.is_callable());
    if callable && s.getattr("params")?.is_truthy()? {
        return Err(PyTypeError::new_err(
            "`params` was provided, hence an interactive plot is expected. However, interactive plots do not support user-provided numerical functions.",
        ));
    }
    if callable && s.getattr("_label")?.eq(expr.str()?)? {
        s.setattr("label", "")?;
    }
    s.call_method0("_check_fs")?;
    if (crate::host().has_attr)(s, "adaptive")?
        && s.getattr("adaptive")?.is_truthy()?
        && s.getattr("params")?.is_truthy()?
    {
        warn(
            py,
            "`params` was provided, hence an interactive plot is expected. However, interactive plots do not support adaptive evaluation. Automatically switched to adaptive=False.",
        )?;
        s.setattr("adaptive", false)?;
    }
    Ok(())
}

/// `eval_color_func(self, *args)`.
#[pyfunction]
#[pyo3(signature = (s, *args))]
pub(crate) fn eval_color_func<'py>(s: &B<'py>, args: &Bound<'py, PyTuple>) -> PyResult<B<'py>> {
    let py = s.py();
    let np = np(py)?;
    let cf = s.getattr("color_func")?;
    if cf.is_none() {
        warn(
            py,
            "This is likely not the result you were looking for. Please, re-execute the plot command, this time with the appropriate an appropriate value to line_color or surface_color.",
        )?;
        return np.getattr("ones_like")?.call1((args.get_item(0)?,));
    }
    if s.getattr("_eval_color_func_with_signature")?.is_truthy()? {
        let a = _aggregate_args(s)?;
        let color = cf.call1(a.to_tuple())?;
        let re = np.getattr("real")?.call1((&color,))?;
        let im = np.getattr("imag")?.call1((&color,))?;
        let close = np
            .getattr("isclose")?
            .call1((&im, np.getattr("zeros_like")?.call1((&im,))?))?;
        re.set_item(np.getattr("invert")?.call1((close,))?, np.getattr("nan")?)?;
        return Ok(re);
    }
    let nargs: usize = py
        .import("sympy_bela.core.function")?
        .getattr("arity")?
        .call1((&cf,))?
        .extract()?;
    let flag = |n: &str| -> PyResult<bool> { s.getattr(n)?.is_truthy() };
    let a = |i: usize| args.get_item(i);
    let call = |items: Vec<B<'py>>, like: B<'py>| -> PyResult<B<'py>> {
        _correct_shape(&cf.call1(PyTuple::new(py, items)?)?, &like)
    };
    let parametric = flag("is_parametric")?;
    if nargs == 1 {
        if flag("is_2Dline")? && parametric {
            let i = if args.len() == 2 { 0 } else { 2 };
            return call(vec![a(i)?], a(i)?);
        } else if (flag("is_3Dline")? || flag("is_3Dsurface")?) && parametric {
            return call(vec![a(3)?], a(3)?);
        }
        return call(vec![a(0)?], a(0)?);
    } else if nargs == 2 {
        if flag("is_3Dsurface")? && parametric {
            return call(args.iter().skip(3).collect(), a(3)?);
        }
        return call(args.iter().take(2).collect(), a(0)?);
    }
    call(args.iter().take(nargs).collect(), a(0)?)
}

/// `get_data(self)` of the base class.
#[pyfunction]
pub(crate) fn _base_get_data(_s: &B<'_>) -> PyResult<()> {
    Err(PyNotImplementedError::new_err(()))
}

/// `get_label(self, use_latex=False, wrapper="$%s$")`.
#[pyfunction]
#[pyo3(signature = (s, use_latex=None, wrapper=None))]
pub(crate) fn get_label<'py>(
    s: &B<'py>,
    use_latex: Option<&B<'py>>,
    wrapper: Option<&B<'py>>,
) -> PyResult<B<'py>> {
    let py = s.py();
    let wrapper = match wrapper {
        Some(w) => w.clone(),
        None => PyString::new(py, "$%s$").into_any(),
    };
    let label = s.getattr("_label")?;
    if use_latex.is_none_or(|u| u.is(pyo3::types::PyBool::new(py, false).as_any())) {
        return Ok(label);
    }
    if label.eq(s.getattr("expr")?.str()?)? {
        return s.call_method1("_get_wrapped_label", (s.getattr("_latex_label")?, wrapper));
    }
    s.getattr("_latex_label")
}

/// The `label` setter: both the plain and the LaTeX label.
#[pyfunction]
pub(crate) fn _set_label(s: &B<'_>, val: &B<'_>) -> PyResult<()> {
    s.setattr("_label", val)?;
    s.setattr("_latex_label", val)
}

/// The `ranges` setter: each non-None range sympified into a tuple.
#[pyfunction]
pub(crate) fn _set_ranges(s: &B<'_>, val: &B<'_>) -> PyResult<()> {
    let py = s.py();
    let sympify = root(py)?.getattr("sympify")?;
    let out = PyList::empty(py);
    for v in val.try_iter()? {
        let v = v?;
        if !v.is_none() {
            let items: Vec<B<'_>> = v
                .try_iter()?
                .map(|t| sympify.call1((t?,)))
                .collect::<PyResult<_>>()?;
            out.append(PyTuple::new(py, items)?)?;
        }
    }
    s.setattr("_ranges", out)
}

/// `_apply_transform(self, *args)`.
#[pyfunction]
#[pyo3(signature = (s, *args))]
pub(crate) fn _apply_transform<'py>(s: &B<'py>, args: &Bound<'py, PyTuple>) -> PyResult<B<'py>> {
    let py = s.py();
    let t = |x: B<'py>, name: &str| -> PyResult<B<'py>> {
        let f = s.getattr(name)?;
        if f.is_none() { Ok(x) } else { f.call1((x,)) }
    };
    let series = py.import("sympy_bela.plotting.series")?;
    let isa = |n: &str| -> PyResult<bool> {
        match series.getattr(n) {
            Ok(c) => s.is_instance(&c),
            Err(_) => Ok(false),
        }
    };
    let a = |i: usize| args.get_item(i);
    let tup = |v: Vec<B<'py>>| -> PyResult<B<'py>> { Ok(PyTuple::new(py, v)?.into_any()) };
    match args.len() {
        2 => tup(vec![t(a(0)?, "_tx")?, t(a(1)?, "_ty")?]),
        3 if isa("Parametric2DLineSeries")? => {
            tup(vec![t(a(0)?, "_tx")?, t(a(1)?, "_ty")?, t(a(2)?, "_tp")?])
        }
        3 => tup(vec![t(a(0)?, "_tx")?, t(a(1)?, "_ty")?, t(a(2)?, "_tz")?]),
        4 if isa("Parametric3DLineSeries")? => tup(vec![
            t(a(0)?, "_tx")?,
            t(a(1)?, "_ty")?,
            t(a(2)?, "_tz")?,
            t(a(3)?, "_tp")?,
        ]),
        4 => tup(vec![
            t(a(0)?, "_tx")?,
            t(a(1)?, "_ty")?,
            t(a(2)?, "_tx")?,
            t(a(3)?, "_ty")?,
        ]),
        5 if isa("ParametricSurfaceSeries")? => tup(vec![
            t(a(0)?, "_tx")?,
            t(a(1)?, "_ty")?,
            t(a(2)?, "_tz")?,
            a(3)?,
            a(4)?,
        ]),
        6 if s.getattr("is_3Dvector")?.is_truthy()? => tup(vec![
            t(a(0)?, "_tx")?,
            t(a(1)?, "_ty")?,
            t(a(2)?, "_tz")?,
            t(a(3)?, "_tx")?,
            t(a(4)?, "_ty")?,
            t(a(5)?, "_tz")?,
        ]),
        6 => tup(vec![a(0)?, a(1)?, t(a(2)?, "_tz")?, a(3)?, a(4)?, a(5)?]),
        _ => Ok(args.clone().into_any()),
    }
}

/// `_str_helper(self, s)`.
#[pyfunction]
pub(crate) fn _str_helper(s: &B<'_>, text: &str) -> PyResult<String> {
    if s.getattr("is_interactive")?.is_truthy()? {
        let keys = PyTuple::new(
            s.py(),
            s.getattr("params")?
                .call_method0("keys")?
                .try_iter()?
                .collect::<PyResult<Vec<_>>>()?,
        )?;
        return Ok(format!("interactive {text} and parameters {}", keys.str()?));
    }
    Ok(text.to_owned())
}

pub(crate) fn fill(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(_set_discretization_points, m)?)?;
    m.add_function(wrap_pyfunction!(_base_init, m)?)?;
    m.add_function(wrap_pyfunction!(_block_lambda_functions, m)?)?;
    m.add_function(wrap_pyfunction!(_check_fs, m)?)?;
    m.add_function(wrap_pyfunction!(_create_lambda_func, m)?)?;
    m.add_function(wrap_pyfunction!(_update_range_value, m)?)?;
    m.add_function(wrap_pyfunction!(_discretize, m)?)?;
    m.add_function(wrap_pyfunction!(_correct_shape, m)?)?;
    m.add_function(wrap_pyfunction!(_create_discretized_domain, m)?)?;
    m.add_function(wrap_pyfunction!(_create_discretized_domain_helper, m)?)?;
    m.add_function(wrap_pyfunction!(_aggregate_args, m)?)?;
    m.add_function(wrap_pyfunction!(_evaluate, m)?)?;
    m.add_function(wrap_pyfunction!(_set_expr, m)?)?;
    m.add_function(wrap_pyfunction!(_line_surface_color, m)?)?;
    m.add_function(wrap_pyfunction!(_set_n, m)?)?;
    m.add_function(wrap_pyfunction!(_set_scales, m)?)?;
    m.add_function(wrap_pyfunction!(_set_rendering_kw, m)?)?;
    m.add_function(wrap_pyfunction!(_post_init, m)?)?;
    m.add_function(wrap_pyfunction!(eval_color_func, m)?)?;
    m.add_function(wrap_pyfunction!(_base_get_data, m)?)?;
    m.add_function(wrap_pyfunction!(get_label, m)?)?;
    m.add_function(wrap_pyfunction!(_set_ranges, m)?)?;
    m.add_function(wrap_pyfunction!(_set_label, m)?)?;
    m.add_function(wrap_pyfunction!(_apply_transform, m)?)?;
    m.add_function(wrap_pyfunction!(_str_helper, m)?)?;
    Ok(())
}
