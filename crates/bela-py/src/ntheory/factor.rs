//! `sympy.ntheory.factor_`.

use crate::pyint::{Int, Ints};
use num_bigint::BigInt;
use pyo3::prelude::*;
use bela_ntheory::factor as f;

/// `factorint`'s hooks into the Python `factor_cache`.
struct PyHooks<'py> {
    cache: Option<Bound<'py, PyAny>>,
}

impl f::Hooks for PyHooks<'_> {
    fn cache_get(&mut self, n: &BigInt) -> Option<BigInt> {
        let c = self.cache.as_ref()?;
        let v = c.call_method1("get", (Int(n.clone()),)).ok()?;
        if v.is_none() {
            return None;
        }
        v.extract::<Int>().ok().map(|v| v.0)
    }
    fn cache_set(&mut self, n: &BigInt, p: &BigInt) {
        if let Some(c) = &self.cache {
            let _ = c.set_item(Int(n.clone()), Int(p.clone()));
        }
    }
    fn cache_add(&mut self, n: &BigInt, factors: &[BigInt]) {
        if let Some(c) = &self.cache {
            let _ = c.call_method1("add", (Int(n.clone()), Ints(factors.to_vec())));
        }
    }
}

/// The hooks of the default `factorint` calls a binding makes:
/// `sympy_bela.ntheory.factor_.factor_cache`, looked up at each use as SymPy
/// reads its module global.
struct FactorCacheHooks;

impl FactorCacheHooks {
    fn with<T>(f: impl FnOnce(&mut PyHooks<'_>) -> T) -> T {
        crate::host_attach(|py| {
            let cache = py
                .import("sympy_bela.ntheory.factor_")
                .and_then(|m| m.getattr("factor_cache"))
                .ok();
            f(&mut PyHooks { cache })
        })
    }
}

impl f::Hooks for FactorCacheHooks {
    fn cache_get(&mut self, n: &BigInt) -> Option<BigInt> {
        Self::with(|h| h.cache_get(n))
    }
    fn cache_set(&mut self, n: &BigInt, p: &BigInt) {
        Self::with(|h| h.cache_set(n, p))
    }
    fn cache_add(&mut self, n: &BigInt, factors: &[BigInt]) {
        Self::with(|h| h.cache_add(n, factors))
    }
}

/// Run `f` with its internal `factorint` calls reading and filling
/// `factor_cache`, as SymPy's do.
/// The hooks of `factor_cache` for the shared kernels (`Host::factor_hooks`).
pub(crate) fn factor_cache_hooks() -> Box<dyn bela_native::owned_scope::Scope> {
    bela_native_ntheory_support::factor_scope::scope(FactorCacheHooks)
}

pub(super) fn with_factor_cache<T>(f: impl FnOnce() -> T) -> T {
    f::with_hooks(Box::new(FactorCacheHooks), f)
}

#[pyfunction]
fn nt_perfect_power_max(n: Int, next_p: u64) -> Ints<Option<(BigInt, u64)>> {
    Ints(f::perfect_power_max(&n, next_p))
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(nt_perfect_power_max, m)?)?;
    Ok(())
}
