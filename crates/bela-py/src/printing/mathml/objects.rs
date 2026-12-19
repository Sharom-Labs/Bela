//! Adapters for the shared MathML host-object operation.
use pyo3::prelude::*;
use bela_printing::mathml::Xml;

pub(crate) type Method = fn(&Bound<'_, PyAny>, &Bound<'_, PyAny>) -> PyResult<Xml>;

fn call(name: &str, printer: &Bound<'_, PyAny>, expr: &Bound<'_, PyAny>) -> PyResult<Xml> {
    let py = printer.py();
    let result = crate::printing::slim_pr2::call(
        py,
        "slim_pr2.mathml.object",
        vec![
            name.into_pyobject(py)?.into_any().unbind(),
            printer.clone().unbind(),
            expr.clone().unbind(),
        ],
        None,
    )?;
    decode(&result)
}

/// Decode the table's transport tuple, without creating intermediate DOM nodes.
fn decode(value: &Bound<'_, PyAny>) -> PyResult<Xml> {
    let kind: String = value.get_item(0)?.extract()?;
    let data: String = value.get_item(1)?.extract()?;
    if kind == "text" {
        return Ok(Xml::Text {
            data,
            escaped: value.get_item(2)?.extract()?,
        });
    }
    let attrs = value.get_item(2)?.extract()?;
    let children = value
        .get_item(3)?
        .try_iter()?
        .map(|child| decode(&child?))
        .collect::<PyResult<_>>()?;
    Ok(Xml::Element(bela_printing::mathml::Element {
        tag: data,
        attrs,
        children,
    }))
}

/// Only dispatch metadata remains here; the kernel owns printing and layout.
pub(crate) fn method(presentation: bool, name: &str) -> Option<Method> {
    Some(match (presentation, name) {
        (false, "list") => |p, e| call("list", p, e),
        (_, "int") => |p, e| call("int", p, e),
        (_, "MatrixBase") => |p, e| call("MatrixBase", p, e),
        (true, "tuple") => |p, e| call("tuple", p, e),
        (true, "set") => |p, e| call("set", p, e),
        (true, "frozenset") => |p, e| call("frozenset", p, e),
        (true, "bool") => |p, e| call("bool", p, e),
        (true, "NoneType") => |p, e| call("NoneType", p, e),
        _ => return None,
    })
}
