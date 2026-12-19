//! Python descriptor selection only; container behaviour is in the native table.
use super::native::{Kind, shared_method};
use pyo3::prelude::*;
type Method = fn(&Bound<'_, PyAny>, &Bound<'_, PyAny>) -> PyResult<String>;
macro_rules! adapter {
    ($mode:literal, $name:literal) => {
        |p, e| shared_method("slim_pr3_containers_method", $mode, $name, p, e)
    };
}
pub(crate) fn method(kind: Kind, name: &str) -> Option<Method> {
    if kind.is_str() {
        Some(match name {
            "dict" => adapter!("str", "dict"),
            "Dict" => adapter!("str", "Dict"),
            "set" => adapter!("str", "set"),
            "frozenset" => adapter!("str", "frozenset"),
            "list" => adapter!("str", "list"),
            "List" => adapter!("str", "List"),
            "tuple" => adapter!("str", "tuple"),
            "str" if kind == Kind::StrRepr => adapter!("strrepr", "str"),
            "str" => adapter!("str", "str"),
            "int" => adapter!("str", "int"),
            "Poly" => adapter!("str", "Poly"),
            "Fraction" => adapter!("str", "Fraction"),
            "GaussianElement" => adapter!("str", "GaussianElement"),
            "Cycle" => adapter!("str", "Cycle"),
            "FreeGroupElement" => adapter!("str", "FreeGroupElement"),
            "MatrixBase" => adapter!("str", "MatrixBase"),
            _ => return super::polys::str_method(name),
        })
    } else {
        Some(match name {
            "list" => adapter!("repr", "list"),
            "dict" => adapter!("repr", "dict"),
            "set" => adapter!("repr", "set"),
            "tuple" => adapter!("repr", "tuple"),
            "str" => adapter!("repr", "str"),
            "FunctionClass" => adapter!("repr", "FunctionClass"),
            "Cycle" => adapter!("repr", "Cycle"),
            "MatrixBase" => adapter!("repr", "MatrixBase"),
            _ => return super::polys::repr_method(name).or_else(|| super::agca::repr_method(name)),
        })
    }
}
