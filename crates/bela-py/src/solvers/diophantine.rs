//! Bindings for `bela_solvers::diophantine`, used by
//! `python/sympy_bela/solvers/diophantine/diophantine.py`.
use bela_solvers::prelude::DiophantineClassifyContext as _;
use bela_solvers::prelude::DiophantineContext as _;
use bela_solvers::prelude::DiophantineDriverContext as _;
use bela_solvers::prelude::DiophantineLinearContext as _;
use bela_solvers::prelude::DiophantineQuadraticContext as _;
use bela_solvers::prelude::DiophantineSolutionsContext as _;
use bela_solvers::prelude::DiophantineTernaryContext as _;
#[allow(unused_imports)]
use bela_solvers::prelude::*;

use num_bigint::BigInt;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::PyTuple;
use bela_core::Expr;
use bela_solvers::diophantine::Coeffs;
use bela_solvers::diophantine::DiopEq;
use bela_solvers::diophantine::DiopType;
use bela_solvers::diophantine::Limit;
use bela_solvers::diophantine::SolutionSet;
use bela_solvers::diophantine::numbers as nb;
use bela_solvers::diophantine::pell;
use bela_solvers::diophantine::power;

use super::super::{Out, ctx, err, exprs, require};
use super::outs;

fn diop_type(name: &str) -> PyResult<DiopType> {
    DiopType::require_name(name).map_err(|e| PyValueError::new_err(e.to_string()))
}

fn opt_expr(v: Option<&Bound<'_, PyAny>>) -> PyResult<Option<Expr>> {
    match v {
        Some(v) if !v.is_none() => Ok(Some(require(v)?)),
        _ => Ok(None),
    }
}

fn opt_exprs(v: Option<&Bound<'_, PyAny>>) -> PyResult<Option<Vec<Expr>>> {
    match v {
        Some(v) if !v.is_none() => Ok(Some(exprs(v)?)),
        _ => Ok(None),
    }
}

/// `limit`: `None` (the type's default), an integer, or `oo`.
fn limit(v: Option<&Bound<'_, PyAny>>) -> PyResult<Limit> {
    let value = v
        .map(crate::native::convert::retained_value)
        .unwrap_or(bela_native::Value::None);
    crate::host_attach(|py| {
        crate::native::with_ctx(py, |c| {
            bela_native::ops::slim_sv1_diophantine::limit(c, &value)
        })
    })
}

fn rows(v: Vec<Vec<Expr>>) -> Vec<Vec<Out>> {
    v.into_iter().map(outs).collect()
}

fn coeff_pairs(c: &Coeffs) -> Vec<(Out, BigInt)> {
    c.0.iter()
        .map(|(k, v)| (Out(k.clone()), v.clone()))
        .collect()
}

fn coeffs_from(v: Vec<(Bound<'_, PyAny>, BigInt)>) -> PyResult<Coeffs> {
    let mut out = vec![];
    for (k, c) in v {
        out.push((require(&k)?, c));
    }
    Ok(Coeffs(out))
}

/// A solution set: `(symbols, parameters, solutions)`.
type SetOut = (Vec<Out>, Vec<Out>, Vec<Vec<Out>>);

fn set_out(s: SolutionSet) -> SetOut {
    (outs(s.symbols), outs(s.parameters), rows(s.sols))
}

type EqInfo = (
    Out,
    Vec<Out>,
    Vec<(Out, BigInt)>,
    Option<i64>,
    bool,
    bool,
    usize,
);

fn eq_of(eq: &Bound<'_, PyAny>, free: Option<&Bound<'_, PyAny>>) -> PyResult<DiopEq> {
    let e = require(eq)?;
    let f = opt_exprs(free)?;
    ctx().diop_eq(&e, f.as_deref()).map_err(err)
}

/// `DiophantineEquationType(equation, free_symbols)`'s attributes.
#[pyfunction]
#[pyo3(signature = (eq, free=None))]
fn _diop_eq_info(eq: &Bound<'_, PyAny>, free: Option<&Bound<'_, PyAny>>) -> PyResult<EqInfo> {
    let d = eq_of(eq, free)?;
    Ok((
        Out(d.equation.clone()),
        outs(d.free_symbols.clone()),
        coeff_pairs(&d.coeff),
        d.total_degree,
        d.homogeneous,
        d.homogeneous_order,
        d.dimension,
    ))
}

/// `type(eq, free_symbols).matches()`.
#[pyfunction]
#[pyo3(signature = (name, eq, free=None))]
fn _diop_matches(
    name: &str,
    eq: &Bound<'_, PyAny>,
    free: Option<&Bound<'_, PyAny>>,
) -> PyResult<bool> {
    let d = eq_of(eq, free)?;
    Ok(ctx().diop_matches(&d, diop_type(name)?))
}

/// The default parameters of a type.
#[pyfunction]
#[pyo3(signature = (name, eq, free=None))]
fn _diop_default_parameters(
    name: &str,
    eq: &Bound<'_, PyAny>,
    free: Option<&Bound<'_, PyAny>>,
) -> PyResult<Vec<Out>> {
    let d = eq_of(eq, free)?;
    ctx()
        .diop_default_parameters(&d, diop_type(name)?)
        .map(outs)
        .map_err(err)
}

/// `type(eq, free_symbols).solve(parameters, limit)`: `(symbols,
/// parameters, solutions)`.
#[pyfunction]
#[pyo3(signature = (name, eq, free=None, parameters=None, limit_=None))]
fn _diop_type_solve(
    py: Python<'_>,
    name: &str,
    eq: &Bound<'_, PyAny>,
    free: Option<&Bound<'_, PyAny>>,
    parameters: Option<&Bound<'_, PyAny>>,
    limit_: Option<&Bound<'_, PyAny>>,
) -> PyResult<SetOut> {
    let d = eq_of(eq, free)?;
    let t = diop_type(name)?;
    let p = opt_exprs(parameters)?;
    let l = limit(limit_)?;
    let c = ctx();
    py.detach(|| c.diop_type_solve(&d, t, p.as_deref(), l))
        .map(set_out)
        .map_err(err)
}

/// The canonical form of a solution tuple.
#[pyfunction]
fn _diop_canonical(sol: &Bound<'_, PyAny>) -> PyResult<Vec<Out>> {
    let s = exprs(sol)?;
    ctx().diop_canonical(s).map(outs).map_err(err)
}

/// `transformation_to_DN(eq)`: the entries of `A` and `B`, or `None`.
#[pyfunction]
fn _diop_transformation_to_dn(eq: &Bound<'_, PyAny>) -> PyResult<Option<(Vec<Out>, Vec<Out>)>> {
    let e = require(eq)?;
    let r = ctx().transformation_to_dn(&e).map_err(err)?;
    Ok(r.map(|(a, b)| (outs(a), outs(b))))
}

/// `find_DN(eq)`.
#[pyfunction]
fn _diop_find_dn(eq: &Bound<'_, PyAny>) -> PyResult<Option<(Out, Out)>> {
    let e = require(eq)?;
    let r = ctx().find_dn(&e).map_err(err)?;
    Ok(r.map(|(a, b)| (Out(a), Out(b))))
}

/// `transformation_to_normal(eq)`: the 9 entries, or `None`.
#[pyfunction]
fn _diop_transformation_to_normal(eq: &Bound<'_, PyAny>) -> PyResult<Option<Vec<Out>>> {
    let e = require(eq)?;
    ctx()
        .transformation_to_normal(&e)
        .map(|r| r.map(outs))
        .map_err(err)
}

/// `_diop_ternary_quadratic_normal(var, coeff)`.
#[pyfunction]
fn _diop_ternary_normal(
    var: &Bound<'_, PyAny>,
    coeff: Vec<(Bound<'_, PyAny>, BigInt)>,
) -> PyResult<Vec<Vec<Out>>> {
    let v = exprs(var)?;
    let c = coeffs_from(coeff)?;
    ctx()
        .diop_ternary_normal_sol(&v, &c)
        .map(|s| rows(s.sols))
        .map_err(err)
}

/// `check_param(x, y, a, params)`.
#[pyfunction]
fn _diop_check_param(
    x: &Bound<'_, PyAny>,
    y: &Bound<'_, PyAny>,
    a: BigInt,
    params: Option<&Bound<'_, PyAny>>,
) -> PyResult<SetOut> {
    let (x, y) = (require(x)?, require(y)?);
    let p = opt_exprs(params)?;
    ctx()
        .diop_check_param(&x, &y, &a, p.as_deref())
        .map(set_out)
        .map_err(err)
}

/// `_remove_gcd(*x)`.
#[pyfunction]
fn _diop_remove_gcd(xs: &Bound<'_, PyAny>) -> PyResult<Vec<Out>> {
    let mut v = vec![];
    for x in xs.try_iter()? {
        let x = x?;
        if x.is_instance_of::<PyTuple>() {
            return Err(pyo3::exceptions::PyTypeError::new_err(
                "_remove_gcd(a,b,c) or _remove_gcd(*container)",
            ));
        }
        v.push(require(&x)?);
    }
    ctx().remove_gcd_exprs(&v).map(outs).map_err(err)
}

/// `base_solution_linear(c, a, b, t)`.
#[pyfunction]
#[pyo3(signature = (c, a, b, t=None))]
fn _diop_base_solution_linear(
    c: BigInt,
    a: BigInt,
    b: BigInt,
    t: Option<&Bound<'_, PyAny>>,
) -> PyResult<(Option<Out>, Option<Out>)> {
    let t = opt_expr(t)?;
    let r = ctx()
        .base_solution_linear(&c, &a, &b, t.as_ref())
        .map_err(err)?;
    Ok(match r {
        Some((x, y)) => (Some(Out(x)), Some(Out(y))),
        None => (None, None),
    })
}

/// The `PQa(P_0, Q_0, D)` generator.
#[pyclass(name = "_PQa", module = "sympy_bela._sympy_bela")]
struct PyPqa(pell::Pqa);

#[pymethods]
impl PyPqa {
    #[new]
    fn new(p0: BigInt, q0: BigInt, d: BigInt) -> PyPqa {
        PyPqa(pell::Pqa::new(&p0, &q0, &d))
    }

    fn __iter__(slf: PyRef<'_, Self>) -> PyRef<'_, Self> {
        slf
    }

    fn __next__(&mut self) -> Option<(BigInt, BigInt, BigInt, BigInt, BigInt, BigInt)> {
        self.0.next()
    }
}

/// The `power_representation(n, p, k, zeros)` generator.
#[pyclass(name = "_PowerRepresentation", module = "sympy_bela._sympy_bela")]
struct PyPowRep(power::PowerRepresentation);

#[pymethods]
impl PyPowRep {
    #[new]
    fn new(n: BigInt, p: BigInt, k: BigInt, zeros: bool) -> PyResult<PyPowRep> {
        power::PowerRepresentation::new(&n, &p, &k, zeros)
            .map(PyPowRep)
            .map_err(err)
    }

    fn __iter__(slf: PyRef<'_, Self>) -> PyRef<'_, Self> {
        slf
    }

    fn __next__(&mut self, py: Python<'_>) -> Option<Vec<BigInt>> {
        py.detach(|| self.0.next())
    }
}

/// `merge_solution(var, var_t, solution)`: `None` for `()`.
#[pyfunction]
fn _diop_merge_solution(
    var: &Bound<'_, PyAny>,
    var_t: &Bound<'_, PyAny>,
    solution: Vec<Option<Bound<'_, PyAny>>>,
) -> PyResult<Option<Vec<Out>>> {
    let (v, vt) = (exprs(var)?, exprs(var_t)?);
    let s = solution
        .iter()
        .map(|e| e.as_ref().map(require).transpose())
        .collect::<PyResult<Vec<_>>>()?;
    ctx()
        .diop_merge_solution(&v, &vt, &s)
        .map(|r| r.map(outs))
        .map_err(err)
}

/// `square_factor` of a factorization `{p: e}`.
#[pyfunction]
fn _diop_square_factor_of(f: Vec<(BigInt, u32)>) -> BigInt {
    nb::square_factor_of(&f)
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(_diop_eq_info, m)?)?;
    m.add_function(wrap_pyfunction!(_diop_matches, m)?)?;
    m.add_function(wrap_pyfunction!(_diop_default_parameters, m)?)?;
    m.add_function(wrap_pyfunction!(_diop_type_solve, m)?)?;
    m.add_function(wrap_pyfunction!(_diop_canonical, m)?)?;
    m.add_function(wrap_pyfunction!(_diop_transformation_to_dn, m)?)?;
    m.add_function(wrap_pyfunction!(_diop_find_dn, m)?)?;
    m.add_function(wrap_pyfunction!(_diop_transformation_to_normal, m)?)?;
    m.add_function(wrap_pyfunction!(_diop_ternary_normal, m)?)?;
    m.add_function(wrap_pyfunction!(_diop_check_param, m)?)?;
    m.add_function(wrap_pyfunction!(_diop_remove_gcd, m)?)?;
    m.add_function(wrap_pyfunction!(_diop_base_solution_linear, m)?)?;
    m.add_function(wrap_pyfunction!(_diop_square_factor_of, m)?)?;
    m.add_function(wrap_pyfunction!(_diop_merge_solution, m)?)?;
    m.add_class::<PyPqa>()?;
    m.add_class::<PyPowRep>()?;
    Ok(())
}
