//! Python printer dispatch adapters for the shared polynomial printer methods.
use super::native::shared_method;
use pyo3::prelude::*;
type Method = fn(&Bound<'_, PyAny>, &Bound<'_, PyAny>) -> PyResult<String>;

macro_rules! adapter {
    ($mode:literal, $name:literal) => {
        |p, e| shared_method("slim_pr3_polys_method", $mode, $name, p, e)
    };
}
pub(crate) fn repr_method(name: &str) -> Option<Method> {
    Some(match name {
        "PolyRing" => adapter!("repr", "PolyRing"),
        "FracField" => adapter!("repr", "FracField"),
        "PolyElement" => adapter!("repr", "PolyElement"),
        "FracElement" => adapter!("repr", "FracElement"),
        "FractionField" => adapter!("repr", "FractionField"),
        _ => return None,
    })
}
pub(crate) fn str_method(name: &str) -> Option<Method> {
    Some(match name {
        "GroebnerBasis" => adapter!("str", "GroebnerBasis"),
        _ => return None,
    })
}
pub(crate) fn latex_method(name: &str) -> Option<Method> {
    Some(match name {
        "PolyElement" => adapter!("latex", "PolyElement"),
        "FracElement" => adapter!("latex", "FracElement"),
        "PrimeIdeal" => adapter!("latex", "PrimeIdeal"),
        _ => return None,
    })
}
