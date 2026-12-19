//! The Rust XML tree as `xml.dom.minidom` nodes, and back.
//!
//! A printer's `dom` is a minidom `Document` whose `createTextNode` makes
//! SymPy's raw text nodes (written unescaped); minidom's own `Text` nodes
//! (from a user's method) stay escaped both ways.

use crate::attr::AttrExt as _;
use pyo3::exceptions::PyTypeError;
use pyo3::intern;
use pyo3::prelude::*;
use bela_printing::mathml::Element;
use bela_printing::mathml::Xml;

/// minidom's node types.
const ELEMENT_NODE: u8 = 1;
const TEXT_NODE: u8 = 3;

/// `printer.dom`.
fn document<'py>(printer: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    printer.getattr(intern!(printer.py(), "dom"))
}

/// `x` as minidom nodes of the printer's document.
pub(crate) fn to_dom<'py>(printer: &Bound<'py, PyAny>, x: &Xml) -> PyResult<Bound<'py, PyAny>> {
    let dom = document(printer)?;
    build(&dom, x)
}

fn build<'py>(dom: &Bound<'py, PyAny>, x: &Xml) -> PyResult<Bound<'py, PyAny>> {
    let py = dom.py();
    match x {
        Xml::Text {
            data,
            escaped: false,
        } => dom.call_method1(intern!(py, "createTextNode"), (data,)),
        Xml::Text {
            data,
            escaped: true,
        } => dom
            .get_type()
            .getattr(intern!(py, "createTextNode"))?
            .call1((dom, data)),
        Xml::Element(e) => {
            let node = dom.call_method1(intern!(py, "createElement"), (&e.tag,))?;
            for (k, v) in &e.attrs {
                node.call_method1(intern!(py, "setAttribute"), (k, v))?;
            }
            for c in &e.children {
                let child = build(dom, c)?;
                node.call_method1(intern!(py, "appendChild"), (child,))?;
            }
            Ok(node)
        }
    }
}

/// A minidom node (as a printer method returns it) as the Rust tree.
pub(crate) fn from_dom(node: &Bound<'_, PyAny>) -> PyResult<Xml> {
    let py = node.py();
    let Some(kind) = node.get_attr_opt(intern!(py, "nodeType"))? else {
        return Err(PyTypeError::new_err(format!(
            "a MathML printer method returned {}, not an XML node",
            node.get_type().name()?
        )));
    };
    let kind: u8 = kind.extract()?;
    match kind {
        ELEMENT_NODE => {
            let tag: String = node.getattr(intern!(py, "tagName"))?.extract()?;
            let items = node
                .getattr(intern!(py, "attributes"))?
                .call_method0(intern!(py, "items"))?;
            let mut attrs = Vec::new();
            for item in items.try_iter()? {
                let (k, v): (String, String) = item?.extract()?;
                attrs.push((k, v));
            }
            let kids = node.getattr(intern!(py, "childNodes"))?;
            let mut children = Vec::new();
            for c in kids.try_iter()? {
                children.push(from_dom(&c?)?);
            }
            Ok(Xml::Element(Element {
                tag,
                attrs,
                children,
            }))
        }
        TEXT_NODE => {
            let data: String = node.getattr(intern!(py, "data"))?.extract()?;
            let minidom = py.import("xml.dom.minidom")?;
            let own = minidom
                .getattr(intern!(py, "Text"))?
                .getattr(intern!(py, "writexml"))?;
            let writexml = node.get_type().getattr(intern!(py, "writexml"))?;
            Ok(Xml::Text {
                data,
                escaped: writexml.is(&own),
            })
        }
        _ => {
            let data: String = node.call_method0(intern!(py, "toxml"))?.extract()?;
            Ok(Xml::text(&data))
        }
    }
}
