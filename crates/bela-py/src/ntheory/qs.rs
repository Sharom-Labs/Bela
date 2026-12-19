//! `sympy.ntheory.qs`: `qs_factor` and `_find_factor`, and the sieve's
//! stages one by one (`SievePolynomial`, `FactorBaseElem`,
//! `_generate_factor_base`, `_generate_polynomial`, `_gen_sieve_array`,
//! `_check_smoothness`, `_trial_division_stage`) over Python factor base
//! objects that the stages update in place, as SymPy's do.

use crate::pyint::{Int, Ints};
use num_bigint::BigInt;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList, PySet};
use bela_ntheory::qs::{self, FactorBaseElem, PolyGen, SievePolynomial};

#[pyfunction]
fn nt_qs_find_factor(n: Int, rels: Vec<(Int, Int, Int)>, col: usize) -> Ints<Vec<BigInt>> {
    let rels: Vec<_> = rels.into_iter().map(|(a, b, c)| (a.0, b.0, c.0)).collect();
    Ints(qs::find_factor(&n, &rels, col))
}

/// `SievePolynomial(a, b, N)`: `(a*x + b)**2 - N` and `a*x + b`.
#[pyclass(name = "SievePolynomial", module = "sympy_bela.ntheory.qs")]
struct PySievePolynomial {
    inner: SievePolynomial,
}

#[pymethods]
impl PySievePolynomial {
    #[new]
    #[allow(non_snake_case)]
    fn new(a: Int, b: Int, N: Int) -> Self {
        PySievePolynomial {
            inner: SievePolynomial::new(a.0, b.0, &N),
        }
    }

    #[getter]
    fn a(&self) -> Ints<BigInt> {
        Ints(self.inner.a.clone())
    }

    #[getter]
    fn b(&self) -> Ints<BigInt> {
        Ints(self.inner.b.clone())
    }

    fn eval_u(&self, x: i64) -> Ints<BigInt> {
        Ints(self.inner.eval_u(x))
    }

    fn eval_v(&self, x: i64) -> Ints<BigInt> {
        Ints(self.inner.eval_v(x))
    }
}

/// `FactorBaseElem(prime, tmem_p, log_p)`: a factor base prime and the
/// solutions of `(a*x + b)**2 = N (mod prime)` of the current polynomial.
#[pyclass(name = "FactorBaseElem", module = "sympy_bela.ntheory.qs")]
struct PyFactorBaseElem {
    #[pyo3(get, set)]
    prime: u64,
    #[pyo3(get, set)]
    tmem_p: u64,
    #[pyo3(get, set)]
    log_p: i64,
    #[pyo3(get, set)]
    soln1: Option<u64>,
    #[pyo3(get, set)]
    soln2: Option<u64>,
    #[pyo3(get, set)]
    b_ainv: Option<Vec<u64>>,
}

#[pymethods]
impl PyFactorBaseElem {
    #[new]
    fn new(prime: u64, tmem_p: u64, log_p: i64) -> Self {
        Self::from(FactorBaseElem {
            prime,
            tmem_p,
            log_p,
            soln1: None,
            soln2: None,
            b_ainv: vec![],
        })
    }
}

impl From<FactorBaseElem> for PyFactorBaseElem {
    fn from(f: FactorBaseElem) -> Self {
        PyFactorBaseElem {
            prime: f.prime,
            tmem_p: f.tmem_p,
            log_p: f.log_p,
            soln1: f.soln1,
            soln2: f.soln2,
            b_ainv: (!f.b_ainv.is_empty()).then_some(f.b_ainv),
        }
    }
}

/// The factor base `fb` (a list of `FactorBaseElem`) as Rust values.
fn read_base(fb: &Bound<'_, PyAny>) -> PyResult<Vec<FactorBaseElem>> {
    fb.try_iter()?
        .map(|f| {
            let f = f?;
            let f = f.cast::<PyFactorBaseElem>()?.borrow();
            Ok(FactorBaseElem {
                prime: f.prime,
                tmem_p: f.tmem_p,
                log_p: f.log_p,
                soln1: f.soln1,
                soln2: f.soln2,
                b_ainv: f.b_ainv.clone().unwrap_or_default(),
            })
        })
        .collect()
}

/// Store the solutions of `new` back into the Python elements `fb`.
fn write_base(fb: &[Py<PyFactorBaseElem>], new: Vec<FactorBaseElem>, py: Python<'_>) {
    for (o, f) in fb.iter().zip(new) {
        let mut o = o.borrow_mut(py);
        o.soln1 = f.soln1;
        o.soln2 = f.soln2;
        if !f.b_ainv.is_empty() {
            o.b_ainv = Some(f.b_ainv);
        }
    }
}

fn py_base(fb: &Bound<'_, PyAny>) -> PyResult<Vec<Py<PyFactorBaseElem>>> {
    fb.try_iter()?
        .map(|f| Ok(f?.cast_into::<PyFactorBaseElem>()?.unbind()))
        .collect()
}

/// `_generate_factor_base(prime_bound, n)`: `(idx_1000, idx_5000,
/// factor_base)`.
#[pyfunction(name = "_generate_factor_base")]
fn generate_factor_base(
    py: Python<'_>,
    prime_bound: u64,
    n: Int,
) -> PyResult<(Option<usize>, Option<usize>, Bound<'_, PyList>)> {
    let (i1, i5, fb) = qs::generate_factor_base(prime_bound, &n);
    let items = fb
        .into_iter()
        .map(|f| Py::new(py, PyFactorBaseElem::from(f)))
        .collect::<PyResult<Vec<_>>>()?;
    Ok((i1, i5, PyList::new(py, items)?))
}

/// The generator `_generate_polynomial(...)`.
#[pyclass(
    name = "_PolynomialGenerator",
    module = "sympy_bela.ntheory.qs",
    unsendable
)]
struct PyPolyGen {
    gen_: PolyGen<'static>,
    fb: Vec<Py<PyFactorBaseElem>>,
}

#[pymethods]
impl PyPolyGen {
    fn __iter__(slf: PyRef<'_, Self>) -> PyRef<'_, Self> {
        slf
    }

    fn __next__(&mut self, py: Python<'_>) -> PyResult<PySievePolynomial> {
        let fb_obj = PyList::new(py, &self.fb)?;
        let mut fb = read_base(fb_obj.as_any())?;
        let g = self.gen_.next(&mut fb);
        write_base(&self.fb, fb, py);
        Ok(PySievePolynomial { inner: g })
    }
}

/// `_generate_polynomial(N, M, factor_base, idx_1000, idx_5000, randint)`:
/// the sieve polynomials, updating the factor base's solutions in place.
#[pyfunction(name = "_generate_polynomial")]
#[allow(non_snake_case)]
fn generate_polynomial(
    N: Int,
    M: u64,
    factor_base: &Bound<'_, PyAny>,
    idx_1000: Option<usize>,
    idx_5000: Option<usize>,
    randint: Py<PyAny>,
) -> PyResult<PyPolyGen> {
    let fb = py_base(factor_base)?;
    let rng: qs::RandInt<'static> = Box::new(move |a, b| {
        crate::host_attach(|py| {
            randint
                .call1(py, (a, b))
                .and_then(|r| r.extract::<i64>(py))
                .expect("randint(a, b) gives an int")
        })
    });
    Ok(PyPolyGen {
        gen_: PolyGen::new(&N, M, fb.len(), idx_1000, idx_5000, rng),
        fb,
    })
}

/// `_gen_sieve_array(M, factor_base)`.
#[pyfunction(name = "_gen_sieve_array")]
#[allow(non_snake_case)]
fn gen_sieve_array(M: u64, factor_base: &Bound<'_, PyAny>) -> PyResult<Vec<i64>> {
    Ok(qs::gen_sieve_array(M, &read_base(factor_base)?))
}

/// `_check_smoothness(num, factor_base)`.
#[pyfunction(name = "_check_smoothness")]
fn check_smoothness(num: Int, factor_base: &Bound<'_, PyAny>) -> PyResult<Ints<(BigInt, BigInt)>> {
    Ok(Ints(qs::check_smoothness(&num, &read_base(factor_base)?)))
}

type Rel = (BigInt, BigInt, BigInt);

/// `_trial_division_stage(N, M, factor_base, sieve_array, sieve_poly,
/// partial_relations, ERROR_TERM)`: `(smooth_relations, proper_factor)`,
/// updating the dict `partial_relations` in place.
#[pyfunction(name = "_trial_division_stage")]
#[allow(clippy::too_many_arguments, non_snake_case)]
fn trial_division_stage<'py>(
    py: Python<'py>,
    N: Int,
    M: u64,
    factor_base: &Bound<'py, PyAny>,
    sieve_array: Vec<i64>,
    sieve_poly: PyRef<'py, PySievePolynomial>,
    partial_relations: &Bound<'py, PyDict>,
    ERROR_TERM: f64,
) -> PyResult<(Ints<Vec<Rel>>, Bound<'py, PySet>)> {
    let fb = read_base(factor_base)?;
    let mut partial = partial_relations
        .iter()
        .map(|(k, v)| {
            let (a, b, c) = v.extract::<(Int, Int, Int)>()?;
            Ok((k.extract::<Int>()?.0, (a.0, b.0, c.0)))
        })
        .collect::<PyResult<Vec<_>>>()?;
    let (smooth, proper) = qs::trial_division_stage(
        &N,
        M,
        &fb,
        &sieve_array,
        &sieve_poly.inner,
        &mut partial,
        ERROR_TERM,
    );
    partial_relations.clear();
    for (k, v) in partial {
        partial_relations.set_item(Int(k), Ints(v))?;
    }
    let proper = PySet::new(py, proper.into_iter().map(Int))?;
    Ok((Ints(smooth), proper))
}

pub(super) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(nt_qs_find_factor, m)?)?;
    m.add_class::<PySievePolynomial>()?;
    m.add_class::<PyFactorBaseElem>()?;
    m.add_class::<PyPolyGen>()?;
    m.add_function(wrap_pyfunction!(generate_factor_base, m)?)?;
    m.add_function(wrap_pyfunction!(generate_polynomial, m)?)?;
    m.add_function(wrap_pyfunction!(gen_sieve_array, m)?)?;
    m.add_function(wrap_pyfunction!(check_smoothness, m)?)?;
    m.add_function(wrap_pyfunction!(trial_division_stage, m)?)?;
    Ok(())
}
