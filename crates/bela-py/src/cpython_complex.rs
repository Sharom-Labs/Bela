//! The running interpreter's complex multiplication and quotient rounding.
//! See `bela_core::order::python_complex` and `number::python_complex_scalar`.

use num_complex::Complex64;
use pyo3::prelude::*;
use bela_core::order::python_complex::{self, ProductForm};

/// Follow the interpreter's `complex * complex`: its infinity recovery
/// (3.14 and later) and how its build rounds products/quotients (probed).
pub(crate) fn follow(py: Python<'_>) -> PyResult<()> {
    python_complex::set_infinity_recovery(py.version_info().minor >= 14);
    let mut products = Vec::new();
    for (z, w) in ProductForm::probes() {
        let z = z.into_pyobject(py)?;
        let w = w.into_pyobject(py)?;
        products.push(z.mul(w)?.extract::<Complex64>()?);
    }
    python_complex::set_product_form(ProductForm::detect(&products));
    use bela_core::number::python_complex_scalar as scalar;
    let probe = scalar::quotient_probe().into_pyobject(py)?;
    let quotient = probe.div(&probe)?.extract::<Complex64>()?;
    scalar::set_quotient_fusion(scalar::detect_quotient_fusion(quotient));
    Ok(())
}
