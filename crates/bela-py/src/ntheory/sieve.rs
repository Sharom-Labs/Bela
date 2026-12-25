//! SymPy's `Sieve` class over the shared sieve value
//! (`bela_native::sieve::SieveValue`). The methods, `__new__` and the
//! Python protocols (`__repr__`, `__contains__`, `__getitem__`,
//! `__iter__`) are the table's operations (`ops::ntheory::sieve`),
//! installed by `sympy_bela.ntheory.generate`; this class holds the handle and
//! shows the tables as SymPy's attributes (`_list`, `_tlist`, `_mlist`
//! as `array`s, `_n`, `sieve_interval`).

use std::sync::Arc;

use bela_native::sieve::SieveValue;
use pyo3::prelude::*;
use pyo3::types::PyTuple;

/// `array(typecode, items)`.
fn array<'py, T: IntoPyObject<'py> + Copy>(
    py: Python<'py>,
    typecode: &str,
    items: &[T],
) -> PyResult<Bound<'py, PyAny>> {
    py.import("array")?
        .getattr("array")?
        .call1((typecode, items.to_vec()))
}

/// `array('L', items)`.
pub(crate) fn uint_array<'py>(py: Python<'py>, items: &[u64]) -> PyResult<Bound<'py, PyAny>> {
    array(py, "L", items)
}

macro_rules! items {
    ($v:expr, $t:ty) => {{
        let mut out: Vec<$t> = vec![];
        for x in $v.try_iter()? {
            out.push(x?.extract::<$t>()?);
        }
        out
    }};
}

/// A SymPy `Sieve` object.
#[pyclass(
    name = "Sieve",
    module = "sympy_bela.ntheory.generate",
    subclass,
    frozen
)]
pub(crate) struct PySieve {
    pub(crate) h: Arc<SieveValue>,
}

impl PySieve {
    pub(crate) fn wrap(py: Python<'_>, h: Arc<SieveValue>) -> PyResult<Bound<'_, PyAny>> {
        Ok(Bound::new(py, PySieve { h })?.into_any())
    }
}

#[pymethods]
impl PySieve {
    /// Replaced by the table's `Sieve.__new__` when the module installs
    /// the methods.
    #[new]
    #[pyo3(signature = (*_args, **_kwargs))]
    fn new(_args: &Bound<'_, PyTuple>, _kwargs: Option<&Bound<'_, PyAny>>) -> Self {
        PySieve {
            h: Arc::new(SieveValue::new(1_000_000)),
        }
    }

    #[getter(_list)]
    fn get_list<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let xs = self.h.lock().list.clone();
        array(py, "L", &xs)
    }

    #[setter(_list)]
    fn set_list(&self, v: &Bound<'_, PyAny>) -> PyResult<()> {
        let xs = items!(v, u64);
        self.h.lock().list = xs;
        Ok(())
    }

    #[getter(_tlist)]
    fn get_tlist<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let xs = self.h.lock().tlist.clone();
        array(py, "L", &xs)
    }

    #[setter(_tlist)]
    fn set_tlist(&self, v: &Bound<'_, PyAny>) -> PyResult<()> {
        let xs = items!(v, u64);
        self.h.lock().tlist = xs;
        Ok(())
    }

    #[getter(_mlist)]
    fn get_mlist<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let xs = self.h.lock().mlist.clone();
        array(py, "i", &xs)
    }

    #[setter(_mlist)]
    fn set_mlist(&self, v: &Bound<'_, PyAny>) -> PyResult<()> {
        let xs = items!(v, i32);
        self.h.lock().mlist = xs;
        Ok(())
    }

    #[getter(_n)]
    fn get_n(&self) -> usize {
        self.h.lock().n
    }

    #[setter(_n)]
    fn set_n(&self, n: usize) {
        self.h.lock().n = n;
    }

    #[getter]
    fn get_sieve_interval<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        crate::native::value_to_py(py, self.h.interval(), None)
    }

    #[setter]
    fn set_sieve_interval(&self, v: &Bound<'_, PyAny>) -> PyResult<()> {
        self.h.set_interval(crate::native::to_value(v)?);
        Ok(())
    }

    /// Whether `n` is one of the primes held (`n <= _list[-1] and
    /// _list[bisect_left(_list, n)] == n`), without copying the table
    /// (`factor_cache.get`).
    fn _holds(&self, n: num_bigint::BigInt) -> bool {
        use num_traits::ToPrimitive;
        n.to_u64()
            .is_some_and(|n| self.h.lock().list.binary_search(&n).is_ok())
    }

    /// Pickled with its tables.
    fn __reduce__<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyTuple>> {
        let restore = py
            .import("sympy_bela._sympy_bela")?
            .getattr("_sieve_restore")?;
        let (n, list, tlist, mlist) = {
            let t = self.h.lock();
            (t.n, t.list.clone(), t.tlist.clone(), t.mlist.clone())
        };
        let interval = crate::native::value_to_py(py, self.h.interval(), None)?;
        let args = (interval, n, list, tlist, mlist).into_pyobject(py)?;
        PyTuple::new(py, [restore, args.into_any()])
    }
}

/// A `Sieve` with the given tables (`Sieve.__reduce__`'s reconstructor).
#[pyfunction]
fn _sieve_restore<'py>(
    py: Python<'py>,
    interval: &Bound<'py, PyAny>,
    n: usize,
    list: Vec<u64>,
    tlist: Vec<u64>,
    mlist: Vec<i32>,
) -> PyResult<Bound<'py, PyAny>> {
    let mut s = bela_ntheory::generate::Sieve::new(1);
    s.n = n;
    s.list = list;
    s.tlist = tlist;
    s.mlist = mlist;
    let h = SieveValue::from_state(s, bela_native::Value::None);
    h.set_interval(crate::native::to_value(interval)?);
    PySieve::wrap(py, Arc::new(h))
}

/// `sympy.ntheory.generate.sieve`: the global sieve both adapters share.
#[pyfunction]
fn _global_sieve(py: Python<'_>) -> PyResult<Bound<'_, PyAny>> {
    PySieve::wrap(py, bela_native::sieve::global().clone())
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<PySieve>()?;
    m.add_function(wrap_pyfunction!(_sieve_restore, m)?)?;
    m.add_function(wrap_pyfunction!(_global_sieve, m)?)?;
    Ok(())
}
