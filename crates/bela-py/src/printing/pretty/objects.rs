//! Value adapters for shared pretty host-object and layout kernels.
use super::form::from_py;
use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::PyDict;
use bela_printing::pretty::Pict;

pub(crate) type Method =
    fn(&Bound<'_, PyAny>, &Bound<'_, PyAny>, Option<&Bound<'_, PyDict>>) -> PyResult<Pict>;

fn call(
    name: &str,
    printer: &Bound<'_, PyAny>,
    expr: &Bound<'_, PyAny>,
    kwargs: Option<&Bound<'_, PyDict>>,
) -> PyResult<Pict> {
    let py = printer.py();
    let result = crate::printing::slim_pr2::call(
        py,
        "slim_pr2.pretty.object",
        vec![
            name.into_pyobject(py)?.into_any().unbind(),
            printer.clone().unbind(),
            expr.clone().unbind(),
            kwargs
                .map(|kw| kw.clone().into_any().unbind())
                .unwrap_or_else(|| py.None()),
        ],
        None,
    )?;
    from_py(&result)
}

pub(crate) fn method(name: &str) -> Option<Method> {
    Some(match name {
        "stringPict" => |p, e, kw| call("stringPict", p, e, kw),
        "basestring" => |p, e, kw| call("basestring", p, e, kw),
        "list" => |p, e, kw| call("list", p, e, kw),
        "tuple" => |p, e, kw| call("tuple", p, e, kw),
        "dict" => |p, e, kw| call("dict", p, e, kw),
        "set" | "frozenset" => |p, e, kw| call("set", p, e, kw),
        "MatrixBase" => |p, e, kw| call("MatrixBase", p, e, kw),
        "NDimArray" => |p, e, kw| call("NDimArray", p, e, kw),
        "Cycle" => |p, e, kw| call("Cycle", p, e, kw),
        "Permutation" => |p, e, kw| call("Permutation", p, e, kw),
        "FunctionClass" => |p, e, kw| call("FunctionClass", p, e, kw),
        "IntegerRing" => |p, e, kw| call("IntegerRing", p, e, kw),
        "RationalField" => |p, e, kw| call("RationalField", p, e, kw),
        "RealField" => |p, e, kw| call("RealField", p, e, kw),
        "ComplexField" => |p, e, kw| call("ComplexField", p, e, kw),
        "FiniteField" => |p, e, kw| call("FiniteField", p, e, kw),
        "PolynomialRing" => |p, e, kw| call("PolynomialRing", p, e, kw),
        "FractionField" => |p, e, kw| call("FractionField", p, e, kw),
        "PolynomialRingBase" => |p, e, kw| call("PolynomialRingBase", p, e, kw),
        "PolyRing" | "FracField" | "PolyElement" | "FracElement" => {
            |p, e, kw| call("PolyRing", p, e, kw)
        }
        "GroebnerBasis" => |p, e, kw| call("GroebnerBasis", p, e, kw),
        "FreeGroupElement" => |p, e, kw| call("FreeGroupElement", p, e, kw),
        "DMP" | "DMF" => |p, e, kw| call("DMP", p, e, kw),
        "DiagramGrid" => |p, e, kw| call("DiagramGrid", p, e, kw),
        "GeometryEntity" => |p, e, kw| call("GeometryEntity", p, e, kw),
        _ => return super::super::agca::pretty_method(name),
    })
}

pub(crate) fn print(p: &Bound<'_, PyAny>, x: &Bound<'_, PyAny>) -> PyResult<Pict> {
    from_py(&p.call_method1(intern!(p.py(), "_print"), (x,))?)
}
