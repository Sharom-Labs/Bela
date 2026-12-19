//! The XML tree the MathML printers build, and its serialization as
//! `xml.dom.minidom` writes it.
//!
//! SymPy builds `xml.dom.minidom` nodes, with its text nodes replaced by
//! raw ones (written unescaped, so that entities such as `&InvisibleTimes;`
//! survive). [`Xml::to_xml`] is `node.toxml()` and [`Xml::to_pretty_xml`]
//! `node.toprettyxml()` of such a tree.

/// A node: an element or a text node.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Xml {
    Element(Element),
    /// A text node; `escaped` for minidom's own `Text` (from a user's
    /// method), which escapes `&`, `<` and `>` when written, else SymPy's
    /// raw text.
    Text {
        data: String,
        escaped: bool,
    },
}

/// An element, with its attributes in the order they were set.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Element {
    pub tag: String,
    pub attrs: Vec<(String, String)>,
    pub children: Vec<Xml>,
}

impl Xml {
    /// `dom.createElement(tag)`.
    pub fn el(tag: &str) -> Xml {
        Xml::Element(Element {
            tag: tag.to_string(),
            attrs: Vec::new(),
            children: Vec::new(),
        })
    }

    /// `dom.createTextNode(data)` (a raw text node).
    pub fn text(data: &str) -> Xml {
        Xml::Text {
            data: data.to_string(),
            escaped: false,
        }
    }

    /// An element holding the text `data`.
    pub fn leaf(tag: &str, data: &str) -> Xml {
        Xml::el(tag).with(Xml::text(data))
    }

    /// The element with `child` appended (`appendChild`).
    pub fn with(mut self, child: Xml) -> Xml {
        self.push(child);
        self
    }

    /// `appendChild(child)`; text nodes take no children.
    pub fn push(&mut self, child: Xml) {
        if let Xml::Element(e) = self {
            e.children.push(child);
        }
    }

    /// `setAttribute(name, value)`.
    pub fn set_attr(&mut self, name: &str, value: &str) {
        if let Xml::Element(e) = self {
            match e.attrs.iter_mut().find(|(k, _)| k == name) {
                Some(kv) => kv.1 = value.to_string(),
                None => e.attrs.push((name.to_string(), value.to_string())),
            }
        }
    }

    /// The element with the attribute set.
    pub fn attr(mut self, name: &str, value: &str) -> Xml {
        self.set_attr(name, value);
        self
    }

    /// `nodeName`: the tag, or `#text`.
    pub fn name(&self) -> &str {
        match self {
            Xml::Element(e) => &e.tag,
            Xml::Text { .. } => "#text",
        }
    }

    /// The children of an element.
    pub fn children(&self) -> &[Xml] {
        match self {
            Xml::Element(e) => &e.children,
            Xml::Text { .. } => &[],
        }
    }

    /// `node.toxml()`.
    pub fn to_xml(&self) -> String {
        let mut out = String::new();
        self.write(&mut out, "", "", "");
        out
    }

    /// `node.toprettyxml(indent, newl)`.
    pub fn to_pretty_xml(&self, indent: &str, newl: &str) -> String {
        let mut out = String::new();
        self.write(&mut out, "", indent, newl);
        out
    }

    /// `writexml(writer, indent, addindent, newl)`.
    pub fn write(&self, out: &mut String, indent: &str, addindent: &str, newl: &str) {
        match self {
            Xml::Text {
                data,
                escaped: false,
            } => {
                if !data.is_empty() {
                    out.push_str(indent);
                    out.push_str(data);
                    out.push_str(newl);
                }
            }
            Xml::Text {
                data,
                escaped: true,
            } => {
                let s = format!("{indent}{data}{newl}");
                write_data(out, &s, false);
            }
            Xml::Element(e) => {
                out.push_str(indent);
                out.push('<');
                out.push_str(&e.tag);
                for (k, v) in &e.attrs {
                    out.push(' ');
                    out.push_str(k);
                    out.push_str("=\"");
                    write_data(out, v, true);
                    out.push('"');
                }
                if e.children.is_empty() {
                    out.push_str("/>");
                    out.push_str(newl);
                    return;
                }
                out.push('>');
                if let [t @ Xml::Text { .. }] = e.children.as_slice() {
                    t.write(out, "", "", "");
                } else {
                    out.push_str(newl);
                    let inner = format!("{indent}{addindent}");
                    for c in &e.children {
                        c.write(out, &inner, addindent, newl);
                    }
                    out.push_str(indent);
                }
                out.push_str("</");
                out.push_str(&e.tag);
                out.push('>');
                out.push_str(newl);
            }
        }
    }
}

/// minidom's `_write_data`: `&`, `<` and `>` escaped (and in an attribute
/// value `"` and the whitespace controls).
fn write_data(out: &mut String, text: &str, attr: bool) {
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' if attr => out.push_str("&quot;"),
            '\r' if attr => out.push_str("&#13;"),
            '\n' if attr => out.push_str("&#10;"),
            '\t' if attr => out.push_str("&#9;"),
            c => out.push(c),
        }
    }
}

/// `s.encode('ascii', 'xmlcharrefreplace').decode()`: every non-ASCII
/// character as a decimal character reference.
pub fn ascii_charrefs(s: &str) -> String {
    if s.is_ascii() {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len() + 16);
    for ch in s.chars() {
        if ch.is_ascii() {
            out.push(ch);
        } else {
            out.push_str(&format!("&#{};", ch as u32));
        }
    }
    out
}
