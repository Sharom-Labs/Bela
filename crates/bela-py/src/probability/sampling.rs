//! `Distribution.sample` (and the joint and matrix distributions'): the
//! SciPy or NumPy call that [`bela_stats::SamplePlan`]
//! chooses, made as SymPy makes it (`sympy/stats/sampling`): the same
//! conversions of the parameters, generator and keywords, so a seed gives
//! SymPy's samples.
use bela_stats::prelude::SamplingContext as _;
#[allow(unused_imports)]
use bela_stats::prelude::*;

use pyo3::prelude::*;
use pyo3::types::{PyDict, PyInt, PyList, PyTuple};

use super::done;
use crate::{Out, ctx, require};
use bela_core::Expr;
use bela_native::ops::sampling_dispatch as policy;
use bela_stats::SampleConv;
use bela_stats::SampleKwarg;
use bela_stats::SampleLib;
use bela_stats::SamplePlan;
use bela_stats::SampleSize;
use bela_stats::StatsClass;
use bela_stats::class_of;

/// SymPy's `import_module(name)`: the module, or `None` when it can't be
/// imported.
pub(super) fn import_module<'py>(py: Python<'py>, name: &str) -> Option<Bound<'py, PyModule>> {
    py.import(name).ok()
}

pub(super) fn failed_import(library: &str) -> PyErr {
    crate::host_attach(|py| crate::native::error(py, policy::import_error(library)))
}

/// `numpy.random.default_rng(seed=seed)` for `None` or an int seed, else
/// the seed itself (a generator or `RandomState`).
fn rand_state<'py>(py: Python<'py>, seed: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    if seed.is_none() || seed.is_instance_of::<PyInt>() {
        let kw = PyDict::new(py);
        kw.set_item("seed", seed)?;
        return py
            .import("numpy.random")?
            .getattr("default_rng")?
            .call((), Some(&kw));
    }
    Ok(seed.clone())
}

fn float<'py>(py: Python<'py>, e: &Expr) -> PyResult<Bound<'py, PyAny>> {
    py.import("builtins")?
        .getattr("float")?
        .call1((Out(e.clone()),))
}

/// `matrix2numpy(m, dtype)`: an array of `m`'s shape with its entries.
fn matrix2numpy<'py>(py: Python<'py>, m: &Expr, dtype: &str) -> PyResult<Bound<'py, PyAny>> {
    let np = py.import("numpy")?;
    let m = Out(m.clone()).into_pyobject(py)?;
    let shape = m.getattr("shape")?;
    let dtype = if dtype == "object" {
        py.import("builtins")?.getattr("object")?
    } else {
        py.import("builtins")?.getattr("float")?
    };
    let a = np.getattr("empty")?.call1((&shape, dtype))?;
    let (rows, cols): (usize, usize) = shape.extract()?;
    for i in 0..rows {
        for j in 0..cols {
            let ij = PyTuple::new(py, [i, j])?;
            a.set_item(&ij, m.get_item(&ij)?)?;
        }
    }
    Ok(a)
}

/// `list2numpy(l, float)`: a float array of `l`'s entries.
fn list2numpy<'py>(py: Python<'py>, l: &Expr) -> PyResult<Bound<'py, PyAny>> {
    let l = Out(l.clone()).into_pyobject(py)?;
    let items: Vec<Bound<'py, PyAny>> = l.try_iter()?.collect::<PyResult<_>>()?;
    let a = py
        .import("numpy")?
        .getattr("empty")?
        .call1((items.len(), py.import("builtins")?.getattr("float")?))?;
    for (i, s) in items.into_iter().enumerate() {
        a.set_item(i, s)?;
    }
    Ok(a)
}

fn convert<'py>(py: Python<'py>, conv: SampleConv, e: &Expr) -> PyResult<Bound<'py, PyAny>> {
    Ok(match conv {
        SampleConv::Float => float(py, e)?,
        SampleConv::RecipFloat => py
            .import("operator")?
            .getattr("truediv")?
            .call1((1, float(py, e)?))?,
        SampleConv::Int => py
            .import("builtins")?
            .getattr("int")?
            .call1((Out(e.clone()),))?,
        SampleConv::ObjFlat => matrix2numpy(py, e, "object")?.call_method0("flatten")?,
        SampleConv::ObjMatrix => matrix2numpy(py, e, "object")?,
        SampleConv::FloatFlat => matrix2numpy(py, e, "float")?.call_method0("flatten")?,
        SampleConv::FloatMatrix => matrix2numpy(py, e, "float")?,
        SampleConv::FloatList => list2numpy(py, e)?.call_method0("flatten")?,
        SampleConv::RowShape => {
            let rows = Out(e.clone())
                .into_pyobject(py)?
                .getattr("shape")?
                .get_item(0)?;
            PyTuple::new(py, [1i64.into_pyobject(py)?.into_any(), rows])?.into_any()
        }
        SampleConv::LenShape => {
            let len = Out(e.clone()).into_pyobject(py)?.len()?;
            PyTuple::new(py, [1, len])?.into_any()
        }
        SampleConv::MatShape => Out(e.clone()).into_pyobject(py)?.getattr("shape")?,
    })
}

fn kwargs<'py>(py: Python<'py>, kw: &[SampleKwarg]) -> PyResult<Bound<'py, PyDict>> {
    let d = PyDict::new(py);
    for (k, conv, e) in kw {
        d.set_item(*k, convert(py, *conv, e)?)?;
    }
    Ok(d)
}

fn scipy_stats(py: Python<'_>) -> PyResult<Bound<'_, PyModule>> {
    py.import("scipy.stats")
}

/// `type(name, (base,), {method: staticmethod(f)})(a=float(a),
/// b=float(b), name=name)`: SymPy's handmade `rv_continuous` /
/// `rv_discrete` subclass, its density the lambdified `pdf`.
fn handmade<'py>(
    py: Python<'py>,
    discrete: bool,
    pdf: &Expr,
    var: &Expr,
    a: &Expr,
    b: &Expr,
) -> PyResult<Bound<'py, PyAny>> {
    let lambdify = py
        .import("sympy_bela.utilities.lambdify")?
        .getattr("lambdify")?;
    let modules = PyList::new(py, ["numpy", "scipy"])?;
    let f = lambdify.call1((Out(var.clone()), Out(pdf.clone()), modules))?;
    let (base, method, name) = if discrete {
        ("rv_discrete", "_pmf", "scipy_pmf")
    } else {
        ("rv_continuous", "_pdf", "scipy_pdf")
    };
    let builtins = py.import("builtins")?;
    let ns = PyDict::new(py);
    ns.set_item(method, builtins.getattr("staticmethod")?.call1((f,))?)?;
    let bases = PyTuple::new(py, [scipy_stats(py)?.getattr(base)?])?;
    let cls = builtins.getattr("type")?.call1((name, bases, ns))?;
    let kw = PyDict::new(py);
    kw.set_item("a", float(py, a)?)?;
    kw.set_item("b", float(py, b)?)?;
    kw.set_item("name", name)?;
    cls.call((), Some(&kw))
}

/// `scipy_rv.rvs(size=size, random_state=rng)` (more keywords first).
fn rvs<'py>(
    rv: &Bound<'py, PyAny>,
    kw: Bound<'py, PyDict>,
    size: &Bound<'py, PyAny>,
    rng: Option<&Bound<'py, PyAny>>,
) -> PyResult<Bound<'py, PyAny>> {
    kw.set_item("size", size)?;
    if let Some(rng) = rng {
        kw.set_item("random_state", rng)?;
    }
    rv.call_method("rvs", (), Some(&kw))
}

/// `rv_discrete(name='scipy_rv', values=(x, y))` of `dist.dict`.
fn finite<'py>(py: Python<'py>, dist: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    let builtins = py.import("builtins")?;
    let (int, flt) = (builtins.getattr("int")?, builtins.getattr("float")?);
    let (x, y) = (PyList::empty(py), PyList::empty(py));
    for kv in dist.getattr("dict")?.call_method0("items")?.try_iter()? {
        let (k, v): (Bound<'py, PyAny>, Bound<'py, PyAny>) = kv?.extract()?;
        x.append(int.call1((k,))?)?;
        y.append(flt.call1((v,))?)?;
    }
    let kw = PyDict::new(py);
    kw.set_item("name", "scipy_rv")?;
    kw.set_item("values", (x, y))?;
    scipy_stats(py)?.getattr("rv_discrete")?.call((), Some(&kw))
}

/// `pymc` (else `pymc3`), its logger `logger` set to errors only.
fn pymc<'py>(py: Python<'py>, logger: &str) -> PyResult<Bound<'py, PyModule>> {
    let logging = py.import("logging")?;
    logging
        .getattr("getLogger")?
        .call1((logger,))?
        .call_method1("setLevel", (logging.getattr("ERROR")?,))?;
    py.import("pymc").or_else(|_| py.import("pymc3"))
}

/// In a `pymc.Model()` context: the variable `'X'` `create` makes (none:
/// `None`), sampled with `pymc.sample(draws=prod(size), chains=1, ...)`,
/// the trace (sliced `[:]` when `slice`) at `'X'`, reshaped to `size` in
/// the context when `reshape`.
#[allow(clippy::too_many_arguments)]
fn pymc_sample<'py>(
    py: Python<'py>,
    pm: &Bound<'py, PyModule>,
    size: &Bound<'py, PyAny>,
    seed: &Bound<'py, PyAny>,
    slice: bool,
    reshape: bool,
    create: impl FnOnce() -> PyResult<bool>,
) -> PyResult<Option<Bound<'py, PyAny>>> {
    let model = pm.getattr("Model")?.call0()?;
    model.call_method0("__enter__")?;
    let body = || -> PyResult<Option<Bound<'py, PyAny>>> {
        if !create()? {
            return Ok(None);
        }
        let kw = PyDict::new(py);
        kw.set_item("draws", py.import("math")?.getattr("prod")?.call1((size,))?)?;
        kw.set_item("chains", 1)?;
        kw.set_item("compute_convergence_checks", false)?;
        kw.set_item("progressbar", false)?;
        kw.set_item("random_seed", seed)?;
        kw.set_item("return_inferencedata", false)?;
        let mut trace = pm.getattr("sample")?.call((), Some(&kw))?;
        if slice {
            let all = py
                .import("builtins")?
                .getattr("slice")?
                .call1((py.None(),))?;
            trace = trace.get_item(all)?;
        }
        let samps = trace.get_item("X")?;
        if reshape {
            return samps.call_method1("reshape", (size,)).map(Some);
        }
        Ok(Some(samps))
    };
    match body() {
        Ok(r) => {
            model.call_method1("__exit__", (py.None(), py.None(), py.None()))?;
            Ok(r)
        }
        Err(e) => {
            model.call_method1("__exit__", (e.get_type(py), e.value(py), e.traceback(py)))?;
            Err(e)
        }
    }
}

/// `pymc.<name>('X', *args, **kwargs)` (the arguments named `""` are
/// positional).
fn pymc_variable<'py>(
    py: Python<'py>,
    pm: &Bound<'py, PyModule>,
    name: &str,
    kw: &[SampleKwarg],
) -> PyResult<Bound<'py, PyAny>> {
    let (args, kw): (Vec<_>, Vec<_>) = kw.iter().cloned().partition(|(k, _, _)| k.is_empty());
    let mut positional = vec!["X".into_pyobject(py)?.into_any()];
    for (_, conv, e) in &args {
        positional.push(convert(py, *conv, e)?);
    }
    pm.getattr(name)?
        .call(PyTuple::new(py, positional)?, Some(&kwargs(py, &kw)?))
}

/// SymPy's `do_sample_pymc(dist)`: the PyMC variable `'X'` of the
/// distribution (in the current model), `None` without a map.
#[pyfunction]
pub(super) fn do_sample_pymc<'py>(
    py: Python<'py>,
    dist: &Bound<'py, PyAny>,
) -> PyResult<Option<Bound<'py, PyAny>>> {
    let pm = py.import("pymc").or_else(|_| py.import("pymc3"))?;
    match done(ctx().sample_plan(&require(dist)?, SampleLib::Pymc))? {
        Some(SamplePlan::Pymc { name, kwargs: kw }) => pymc_variable(py, &pm, name, &kw).map(Some),
        _ => Ok(None),
    }
}

/// SymPy's `do_sample_scipy(dist, size, rand_state)` (`library`
/// `"scipy"`) and `do_sample_numpy` (`"numpy"`).
#[pyfunction]
pub(super) fn do_sample<'py>(
    py: Python<'py>,
    dist: &Bound<'py, PyAny>,
    size: &Bound<'py, PyAny>,
    library: &str,
    rand_state: &Bound<'py, PyAny>,
) -> PyResult<Option<Bound<'py, PyAny>>> {
    let lib = SampleLib::from_name(library).expect("scipy or numpy");
    single(py, dist, &require(dist)?, size, lib, rand_state)
}

/// A univariate distribution's sample from PyMC, `None` without a plan.
fn single_pymc<'py>(
    py: Python<'py>,
    d: &Expr,
    size: &Bound<'py, PyAny>,
    seed: &Bound<'py, PyAny>,
) -> PyResult<Option<Bound<'py, PyAny>>> {
    let pm = pymc(py, "pymc")?;
    pymc_sample(py, &pm, size, seed, true, true, || {
        match done(ctx().sample_plan(d, SampleLib::Pymc))? {
            Some(SamplePlan::Pymc { name, kwargs: kw }) => {
                Ok(!pymc_variable(py, &pm, name, &kw)?.is_none())
            }
            _ => Ok(false),
        }
    })
}

/// A univariate distribution's sample, `None` without a plan (SymPy's
/// `do_sample_scipy`, `do_sample_numpy`).
fn single<'py>(
    py: Python<'py>,
    dist: &Bound<'py, PyAny>,
    d: &Expr,
    size: &Bound<'py, PyAny>,
    library: SampleLib,
    rng: &Bound<'py, PyAny>,
) -> PyResult<Option<Bound<'py, PyAny>>> {
    let Some(plan) = done(ctx().sample_plan(d, library))? else {
        return Ok(None);
    };
    Ok(Some(match plan {
        SamplePlan::ScipyRvs { name, kwargs: kw } => {
            let kw = kwargs(py, &kw)?;
            rvs(&scipy_stats(py)?.getattr(name)?, kw, size, Some(rng))?
        }
        SamplePlan::ScipyHandmade {
            discrete,
            pdf,
            var,
            a,
            b,
        } => rvs(
            &handmade(py, discrete, &pdf, &var, &a, &b)?,
            PyDict::new(py),
            size,
            Some(rng),
        )?,
        SamplePlan::ScipyFinite => rvs(&finite(py, dist)?, PyDict::new(py), size, Some(rng))?,
        SamplePlan::Numpy { name, kwargs: kw } => {
            let kw = kwargs(py, &kw)?;
            kw.set_item("size", size)?;
            rng.call_method(name, (), Some(&kw))?
        }
        SamplePlan::NumpyPareto { alpha, xm } => {
            let kw = PyDict::new(py);
            kw.set_item("a", float(py, &alpha)?)?;
            kw.set_item("size", size)?;
            let p = py
                .import("numpy.random")?
                .getattr("pareto")?
                .call((), Some(&kw))?;
            p.add(1)?.mul(float(py, &xm)?)?
        }
        SamplePlan::Pymc { .. } | SamplePlan::Multi { .. } => return Ok(None),
    }))
}

/// A joint or matrix distribution's sample, `None` without a plan.
fn multi<'py>(
    py: Python<'py>,
    d: &Expr,
    size: &Bound<'py, PyAny>,
    library: &str,
    seed: &Bound<'py, PyAny>,
) -> PyResult<Option<Bound<'py, PyAny>>> {
    let Some(lib) = SampleLib::from_name(library) else {
        return Ok(None);
    };
    if lib == SampleLib::Pymc {
        let joint = class_of(d).is_some_and(StatsClass::is_joint_distribution);
        let pm = pymc(py, if joint { "pymc3" } else { "pymc" })?;
        let mut shape_of = None;
        let samples = pymc_sample(py, &pm, size, seed, joint, false, || {
            match done(ctx().sample_plan(d, lib))? {
                Some(SamplePlan::Multi {
                    name,
                    kwargs: kw,
                    shape_of: s,
                    flat,
                    ..
                }) => {
                    pymc_variable(py, &pm, name, &kw)?;
                    shape_of = Some((s, flat));
                    Ok(true)
                }
                _ => Ok(false),
            }
        })?;
        let (Some(samples), Some((s, flat))) = (samples, shape_of) else {
            return Ok(None);
        };
        return reshape(py, &samples, size, &s, flat).map(Some);
    }
    let Some(SamplePlan::Multi {
        lib,
        name,
        kwargs: kw,
        size: how,
        seeded,
        shape_of,
        flat,
    }) = done(ctx().sample_plan(d, lib))?
    else {
        return Ok(None);
    };
    let rng = rand_state(py, seed)?;
    let n = match how {
        SampleSize::Size => size.clone(),
        SampleSize::Prod => py.import("math")?.getattr("prod")?.call1((size,))?,
    };
    let kw = kwargs(py, &kw)?;
    let samples = if lib == SampleLib::Scipy {
        rvs(
            &scipy_stats(py)?.getattr(name)?,
            kw,
            &n,
            seeded.then_some(&rng),
        )?
    } else {
        kw.set_item("size", n)?;
        rng.call_method(name, (), Some(&kw))?
    };
    reshape(py, &samples, size, &shape_of, flat).map(Some)
}

/// `samples.reshape(size + shape)`, the shape that of `shape_of`'s
/// entries (flattened when `flat`).
fn reshape<'py>(
    py: Python<'py>,
    samples: &Bound<'py, PyAny>,
    size: &Bound<'py, PyAny>,
    shape_of: &Expr,
    flat: bool,
) -> PyResult<Bound<'py, PyAny>> {
    let shape = if flat {
        matrix2numpy(py, shape_of, "object")?
            .call_method0("flatten")?
            .getattr("shape")?
    } else {
        Out(shape_of.clone()).into_pyobject(py)?.getattr("shape")?
    };
    samples.call_method1("reshape", (size.add(shape)?,))
}

/// `SampleJointScipy(dist, size, seed)` (and NumPy's, PyMC's): the
/// sample, `None` without a map for the distribution.
#[pyfunction]
pub(super) fn multi_sample<'py>(
    py: Python<'py>,
    dist: &Bound<'py, PyAny>,
    size: &Bound<'py, PyAny>,
    library: &str,
    seed: &Bound<'py, PyAny>,
) -> PyResult<Option<Bound<'py, PyAny>>> {
    multi(py, &require(dist)?, size, library, seed)
}

/// `dist.sample(size, library, seed)`.
#[pyfunction]
pub(super) fn dist_sample<'py>(
    py: Python<'py>,
    dist: &Bound<'py, PyAny>,
    size: &Bound<'py, PyAny>,
    library: &str,
    seed: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    let supported = policy::supported(library);
    let d = require(dist)?;
    let c = class_of(&d);
    if c.is_some_and(|c| c.is_joint_distribution() || c.is_matrix_distribution()) {
        if !supported {
            return Err(crate::native::error(py, policy::library_error(library)));
        }
        if import_module(py, library).is_none() {
            return Err(failed_import(library));
        }
        return match multi(py, &d, size, library, seed)? {
            Some(s) => Ok(s),
            None => Err(crate::native::with_ctx(py, |c| {
                Err::<(), _>(policy::distribution_error(
                    c,
                    &d,
                    &crate::native::retained_value(dist),
                    library,
                ))
            })
            .unwrap_err()),
        };
    }
    let module = import_module(py, library);
    if supported && module.is_none() {
        return Err(failed_import(library));
    }
    let samps = match library {
        "scipy" | "numpy" => {
            py.import("numpy")?;
            let rng = rand_state(py, seed)?;
            if library == "scipy" {
                single(py, dist, &d, size, SampleLib::Scipy, &rng)?
            } else {
                let size = if size.eq(PyTuple::empty(py))? {
                    py.None().into_bound(py)
                } else {
                    size.clone()
                };
                single(py, dist, &d, &size, SampleLib::Numpy, &rng)?
            }
        }
        "pymc" | "pymc3" => single_pymc(py, &d, size, seed)?,
        _ => {
            return Err(crate::native::error(py, policy::library_error(library)));
        }
    };
    samps.ok_or_else(|| {
        crate::native::with_ctx(py, |c| {
            Err::<(), _>(policy::distribution_error(
                c,
                &d,
                &crate::native::retained_value(dist),
                library,
            ))
        })
        .unwrap_err()
    })
}
