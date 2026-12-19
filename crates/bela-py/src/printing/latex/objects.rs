//! Python value adapters for the shared LaTeX host-object kernels.
use pyo3::prelude::*;

pub(crate) type Method = fn(&Bound<'_, PyAny>, &Bound<'_, PyAny>) -> PyResult<String>;

fn call(name: &str, printer: &Bound<'_, PyAny>, expr: &Bound<'_, PyAny>) -> PyResult<String> {
    let py = printer.py();
    crate::printing::slim_pr2::call(
        py,
        "slim_pr2.latex.object",
        vec![
            name.into_pyobject(py)?.into_any().unbind(),
            printer.clone().unbind(),
            expr.clone().unbind(),
        ],
        None,
    )?
    .extract()
}

pub(crate) fn method(name: &str) -> Option<Method> {
    Some(match name {
        "list" => |p, e| call("list", p, e),
        "tuple" => |p, e| call("tuple", p, e),
        "dict" => |p, e| call("dict", p, e),
        "set" => |p, e| call("set", p, e),
        "frozenset" => |p, e| call("frozenset", p, e),
        "bool" => |p, e| call("bool", p, e),
        "NoneType" => |p, e| call("NoneType", p, e),
        "int" | "mpz" | "mpq" | "fmpz" | "fmpq" => |p, e| call("int", p, e),
        "float" => |p, e| call("float", p, e),
        "MatrixBase" => |p, e| call("MatrixBase", p, e),
        "NDimArray" => |p, e| call("NDimArray", p, e),
        "Poly" => |p, e| call("Poly", p, e),
        "DiagramGrid" => |p, e| call("DiagramGrid", p, e),
        "IntegerRing" => |p, e| call("IntegerRing", p, e),
        "RationalField" => |p, e| call("RationalField", p, e),
        "RealField" => |p, e| call("RealField", p, e),
        "ComplexField" => |p, e| call("ComplexField", p, e),
        "FiniteField" => |p, e| call("FiniteField", p, e),
        "PolynomialRing" => |p, e| call("PolynomialRing", p, e),
        "FractionField" => |p, e| call("FractionField", p, e),
        "FunctionClass" => |p, e| call("FunctionClass", p, e),
        "UndefinedFunction" => |p, e| call("UndefinedFunction", p, e),
        _ => return None,
    })
}
