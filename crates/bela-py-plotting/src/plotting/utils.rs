//! `sympy.plotting.utils`: plot-argument processing (sympifying the
//! arguments, splitting them into expressions, ranges, labels and rendering
//! keywords, and creating default ranges) and numeric extraction of set
//! solutions.
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList, PySet, PyString, PyTuple};

fn root(py: Python<'_>) -> PyResult<Bound<'_, PyModule>> {
    py.import("sympy_bela.sympy")
}

fn is_seq(a: &Bound<'_, PyAny>) -> bool {
    a.is_instance_of::<PyList>() || a.is_instance_of::<PyTuple>()
}

fn is_str_or_dict(a: &Bound<'_, PyAny>) -> bool {
    a.is_instance_of::<PyString>() || a.is_instance_of::<PyDict>()
}

/// `isinstance(e, (Expr, Relational, BooleanFunction))`.
fn is_expr_like(a: &Bound<'_, PyAny>) -> PyResult<bool> {
    let r = root(a.py())?;
    Ok(a.is_instance(&r.getattr("Expr")?)?
        || a.is_instance(&r.getattr("Rel")?)?
        || a.is_instance(
            &a.py()
                .import("sympy_bela.logic.boolalg")?
                .getattr("BooleanFunction")?,
        )?)
}

/// `_get_free_symbols(exprs)`: indexed objects and applied undefined
/// functions if any, else the free symbols.
#[pyfunction]
pub(crate) fn _get_free_symbols<'py>(exprs: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PySet>> {
    let py = exprs.py();
    (crate::host().call)(py, "slim_pl1_get_free_symbols", &PyTuple::new(py, [exprs])?)?
        .into_bound(py)
        .cast_into::<PySet>()
        .map_err(Into::into)
}

// `extract_solution(set_sol, n=10)`: each `ImageSet` replaced by its first
// `n` elements.
// Python docstring: SymPy's (see the bela-docs crate).
#[doc = bela_docs::sympy__plotting__utils__extract_solution!()]
#[pyfunction]
#[pyo3(signature = (set_sol, n=10))]
pub(crate) fn extract_solution<'py>(
    set_sol: &Bound<'py, PyAny>,
    n: usize,
) -> PyResult<Bound<'py, PyAny>> {
    let py = set_sol.py();
    let r = root(py)?;
    let images = set_sol.call_method1("find", (r.getattr("ImageSet")?,))?;
    let mut sol = set_sol.clone();
    for im in images.try_iter()? {
        let im = im?;
        let mut it = im.try_iter()?;
        let mut items = Vec::with_capacity(n);
        for _ in 0..n {
            match it.next() {
                Some(v) => items.push(v?),
                None => return Err(pyo3::exceptions::PyStopIteration::new_err(())),
            }
        }
        let s = r.getattr("FiniteSet")?.call1(PyTuple::new(py, items)?)?;
        sol = sol.call_method1("subs", (im, s))?;
    }
    Ok(sol)
}

/// `_plot_sympify(args)`: sympify every argument but strings, dicts,
/// callables and mechanics vectors, recursively through sequences.
#[pyfunction]
pub(crate) fn _plot_sympify<'py>(args: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    let py = args.py();
    let r = root(py)?;
    if args.is_instance(&r.getattr("Expr")?)? {
        return Ok(args.clone());
    }
    let basic = r.getattr("Basic")?;
    let tuple = r.getattr("Tuple")?;
    let out = PyList::empty(py);
    for a in args.try_iter()? {
        let a = a?;
        if is_seq(&a) {
            let inner = _plot_sympify(&a)?;
            let items = PyTuple::new(py, inner.try_iter()?.collect::<PyResult<Vec<_>>>()?)?;
            let kw = PyDict::new(py);
            kw.set_item("sympify", false)?;
            out.append(tuple.call(items, Some(&kw))?)?;
        } else if is_str_or_dict(&a)
            || a.is_callable()
            || (a.get_type().name()?.to_str()? == "Vector" && !a.is_instance(&basic)?)
        {
            out.append(a)?;
        } else {
            out.append(r.getattr("sympify")?.call1((a,))?)?;
        }
    }
    Ok(out.into_any())
}

fn default_range<'py>(py: Python<'py>, s: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    root(py)?.getattr("Tuple")?.call1((s, -10, 10))
}

/// `_create_ranges(exprs, ranges, npar, label="", params=None)`: check the
/// free symbols against `npar` and append default ranges where missing.
#[pyfunction]
#[pyo3(signature = (exprs, ranges, npar, label="", params=None))]
pub(crate) fn _create_ranges<'py>(
    exprs: &Bound<'py, PyAny>,
    ranges: &Bound<'py, PyAny>,
    npar: usize,
    label: &str,
    params: Option<&Bound<'py, PyAny>>,
) -> PyResult<Bound<'py, PyAny>> {
    let _ = label;
    let py = exprs.py();
    let mut free = _get_free_symbols(exprs)?;
    if let Some(p) = params.filter(|p| !p.is_none()) {
        free = free
            .call_method1("difference", (p.call_method0("keys")?,))?
            .cast_into()?;
    }
    if free.len() > npar {
        return Err(PyValueError::new_err(format!(
            "Too many free symbols.\nExpected {npar} free symbols.\nReceived {}: {}",
            free.len(),
            free.str()?
        )));
    }
    let nranges = ranges.len()?;
    if nranges > npar {
        return Err(PyValueError::new_err(format!(
            "Too many ranges. Received {nranges}, expected {npar}"
        )));
    }
    let firsts = |ranges: &Bound<'py, PyAny>| -> PyResult<Bound<'py, PySet>> {
        let s = PySet::empty(py)?;
        for r in ranges.try_iter()? {
            s.add(r?.get_item(0)?)?;
        }
        Ok(s)
    };
    let rfs = firsts(ranges)?;
    if rfs.len() != nranges {
        return Err(PyValueError::new_err(
            "Multiple ranges with the same symbol",
        ));
    }
    if nranges < npar {
        let symbols = free.call_method1("difference", (&rfs,))?;
        for s in symbols.try_iter()? {
            ranges.call_method1("append", (default_range(py, &s?)?,))?;
        }
        let missing = npar.saturating_sub(ranges.len()?);
        for _ in 0..missing {
            let d = root(py)?.getattr("Dummy")?.call0()?;
            ranges.call_method1("append", (default_range(py, &d)?,))?;
        }
    }
    if free.len() == npar {
        let rfs = firsts(ranges)?;
        if free.call_method1("difference", (&rfs,))?.len()? > 0 {
            return Err(PyValueError::new_err(format!(
                "Incompatible free symbols of the expressions with the ranges.\nFree symbols in the expressions: {}\nFree symbols in the ranges: {}",
                free.str()?,
                rfs.str()?
            )));
        }
    }
    Ok(ranges.clone())
}

/// `_is_range(r)`: a `Tuple` `(symbol, start, end)` with numeric ends.
#[pyfunction]
pub(crate) fn _is_range(r: &Bound<'_, PyAny>) -> PyResult<bool> {
    let py = r.py();
    (crate::host().call)(py, "slim_pl1_is_range", &PyTuple::new(py, [r])?)?
        .bind(py)
        .extract()
}

/// `_unpack_args(*args)`: (expressions, ranges, label, rendering keywords).
#[pyfunction]
#[pyo3(signature = (*args))]
pub(crate) fn _unpack_args<'py>(args: &Bound<'py, PyTuple>) -> PyResult<Bound<'py, PyTuple>> {
    let py = args.py();
    (crate::host().call)(py, "slim_pl1_unpack_args", args)?
        .into_bound(py)
        .cast_into::<PyTuple>()
        .map_err(Into::into)
}

/// `_check_arguments(args, nexpr, npar, **kwargs)`: the plot arguments as
/// tuples `(*exprs, *ranges, label, rendering_kw)`.
#[pyfunction]
#[pyo3(signature = (args, nexpr, npar, **kwargs))]
pub(crate) fn _check_arguments<'py>(
    args: &Bound<'py, PyAny>,
    nexpr: usize,
    npar: usize,
    kwargs: Option<&Bound<'py, PyDict>>,
) -> PyResult<Bound<'py, PyList>> {
    let py = args.py();
    let output = PyList::empty(py);
    if !args.is_truthy()? {
        return Ok(output);
    }
    let params = match kwargs {
        Some(k) => k.get_item("params")?,
        None => None,
    };
    let items: Vec<Bound<'py, PyAny>> = args.try_iter()?.collect::<PyResult<_>>()?;
    let mut leading = true;
    for a in items.iter().take(nexpr) {
        if !is_expr_like(a)? {
            leading = false;
            break;
        }
    }
    let unpack = |v: &[Bound<'py, PyAny>]| _unpack_args(&PyTuple::new(py, v).expect("tuple"));
    if leading {
        let u = unpack(&items)?;
        let (exprs, ranges, label, rkw) = (
            u.get_item(0)?,
            u.get_item(1)?,
            u.get_item(2)?,
            u.get_item(3)?,
        );
        let ranges = _create_ranges(&exprs, &ranges, npar, "", params.as_ref())?;
        let mut exprs: Vec<Bound<'py, PyAny>> = exprs.try_iter()?.collect::<PyResult<_>>()?;
        if nexpr > 1 && exprs.len() == nexpr {
            exprs = vec![PyTuple::new(py, &exprs)?.into_any()];
        }
        for e in exprs {
            let mut row: Vec<Bound<'py, PyAny>> = if is_expr_like(&e)? {
                vec![e]
            } else {
                e.try_iter()?.collect::<PyResult<_>>()?
            };
            row.extend(ranges.try_iter()?.collect::<PyResult<Vec<_>>>()?);
            row.push(label.clone());
            row.push(rkw.clone());
            output.append(PyTuple::new(py, row)?)?;
        }
        return Ok(output);
    }
    let u = unpack(&items)?;
    let (ranges, label, rkw) = (u.get_item(1)?, u.get_item(2)?, u.get_item(3)?);
    let labels: Vec<Bound<'py, PyAny>> = if label.is_truthy()? {
        vec![label]
    } else {
        vec![]
    };
    let n = ranges.len()? + labels.len() + if rkw.is_none() { 0 } else { rkw.len()? };
    let new_args: Bound<'py, PyAny> = if n > 0 {
        args.get_item(pyo3::types::PySlice::new(py, 0, -(n as isize), 1))?
    } else {
        args.clone()
    };
    let first = new_args.get_item(0)?;
    let tuple_cls = root(py)?.getattr("Tuple")?;
    let new_args: Vec<Bound<'py, PyAny>> = if !(is_seq(&first) || first.is_instance(&tuple_cls)?) {
        vec![new_args]
    } else {
        new_args.try_iter()?.collect::<PyResult<_>>()?
    };
    for arg in new_args {
        let parts: Vec<Bound<'py, PyAny>> = arg.try_iter()?.collect::<PyResult<_>>()?;
        let mut l: Vec<Bound<'py, PyAny>> = parts
            .iter()
            .filter(|a| a.is_instance_of::<PyString>())
            .cloned()
            .collect();
        if l.is_empty() {
            l = labels.clone();
        }
        let mut r = Vec::new();
        for a in &parts {
            if _is_range(a)? {
                r.push(a.clone());
            }
        }
        if r.is_empty() {
            r = ranges.try_iter()?.collect::<PyResult<_>>()?;
        }
        let rend: Vec<&Bound<'py, PyAny>> = parts
            .iter()
            .filter(|a| a.is_instance_of::<PyDict>())
            .collect();
        let rend_kw = if rend.is_empty() {
            rkw.clone()
        } else {
            rend[0].clone()
        };
        let mut exprs = Vec::with_capacity(nexpr);
        for i in 0..nexpr {
            exprs.push(arg.get_item(i)?);
        }
        if exprs.iter().all(|a| !a.is_callable()) {
            for a in &exprs {
                a.getattr("free_symbols")?;
            }
        }
        if r.len() != npar {
            let rl = PyList::new(py, &r)?;
            let e = PyList::new(py, &exprs)?;
            r = _create_ranges(e.as_any(), rl.as_any(), npar, "", params.as_ref())?
                .try_iter()?
                .collect::<PyResult<_>>()?;
        }
        let label = l
            .into_iter()
            .next()
            .unwrap_or_else(|| py.None().into_bound(py));
        let mut row = exprs;
        row.extend(r);
        row.push(label);
        row.push(rend_kw);
        output.append(PyTuple::new(py, row)?)?;
    }
    Ok(output)
}

pub(crate) fn fill(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(_get_free_symbols, m)?)?;
    m.add_function(wrap_pyfunction!(extract_solution, m)?)?;
    m.add_function(wrap_pyfunction!(_plot_sympify, m)?)?;
    m.add_function(wrap_pyfunction!(_create_ranges, m)?)?;
    m.add_function(wrap_pyfunction!(_is_range, m)?)?;
    m.add_function(wrap_pyfunction!(_unpack_args, m)?)?;
    m.add_function(wrap_pyfunction!(_check_arguments, m)?)?;
    Ok(())
}
