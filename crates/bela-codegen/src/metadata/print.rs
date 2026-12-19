//! The `str` and `repr` of the codegen classes: `Token._sympyrepr` (which
//! is also its `_sympystr`), `CodeBlock`'s, and the `_sympystr` of
//! `String`, `Type`, `Attribute` and `Extent`.

use super::fields::{self, FieldDefault};
use super::{CodegenClass, codegen_class, text};
use crate::display::{ReprPrinter, StrPrinter};
use crate::expr::{Compound, Expr, Node};

/// The printer a token prints its fields with: `StrPrinter` or
/// `ReprPrinter`, with SymPy's `_context['indent_level']`.
pub trait FieldPrinter {
    /// `printer._print(e)`.
    fn print(&mut self, e: &Expr) -> String;
    /// `printer._print(s)` of a Python `str`.
    fn print_text(&mut self, s: &str) -> String;
    /// Whether this is the `StrPrinter` (whose printmethod is
    /// `_sympystr`), not the `ReprPrinter`.
    fn is_str(&self) -> bool;
    fn indent_level(&self) -> i64;
    fn set_indent_level(&mut self, level: i64);
}

fn spaces(n: i64) -> String {
    " ".repeat(n.max(0) as usize)
}

/// The text a codegen node prints as with the printer's printmethod
/// (`_sympystr` or `_sympyrepr`), `joiner` being the `joiner` keyword a
/// token is printed with; None for a class without one.
pub fn print_node(p: &mut dyn FieldPrinter, e: &Expr, joiner: &str) -> Option<String> {
    let c = codegen_class(e)?;
    if p.is_str() {
        match c {
            _ if c.is_string() => return text(e).map(str::to_string),
            _ if c.is_type() => {
                return Some(text(&e.args()[0]).unwrap_or("").to_string());
            }
            CodegenClass::Attribute => {
                let mut s = text(&e.args()[0]).unwrap_or("").to_string();
                let params = e.args()[1].args();
                if !params.is_empty() {
                    let parts: Vec<String> = params.iter().map(|a| p.print(a)).collect();
                    s += &format!("({})", parts.join(", "));
                }
                return Some(s);
            }
            CodegenClass::Extent => {
                if e.args().is_empty() {
                    return Some(":".into());
                }
                let parts: Vec<String> = e.args().iter().map(crate::display::to_str).collect();
                return Some(parts.join(":"));
            }
            _ => {}
        }
    }
    match c {
        CodegenClass::CodeBlock => Some(code_block(p, e)),
        _ if c.is_token() => Some(token(p, e, c, joiner)),
        _ => None,
    }
}

/// `CodeBlock._sympyrepr`.
fn code_block(p: &mut dyn FieldPrinter, e: &Expr) -> String {
    let il = p.indent_level();
    let joiner = format!(",\n{}", spaces(il));
    let parts: Vec<String> = e.args().iter().map(|a| p.print(a)).collect();
    format!(
        "{}CodeBlock(\n{}{}\n{})",
        spaces(il - 4),
        spaces(il),
        parts.join(&joiner),
        spaces(il - 4)
    )
}

/// Whether `v` is the default `d`.
fn is_default(v: &Expr, d: FieldDefault) -> bool {
    match d {
        FieldDefault::Required => false,
        FieldDefault::NoneToken => codegen_class(v) == Some(CodegenClass::NoneToken),
        FieldDefault::EmptyTuple => {
            matches!(v.node(), Node::Compound(Compound::Tuple, a) if a.is_empty())
        }
        FieldDefault::Untyped => {
            codegen_class(v) == Some(CodegenClass::Type) && super::type_name(v) == Some("untyped")
        }
        FieldDefault::One => v.is_one(),
        FieldDefault::False => matches!(v.node(), Node::Special(crate::Special::False)),
    }
}

/// `Token._joiner(k, indent_level)`.
fn field_joiner(k: &str, il: i64) -> String {
    if fields::is_indented(k) {
        format!(",\n{}", spaces(il))
    } else {
        ", ".into()
    }
}

/// `Token._sympyrepr(printer, joiner=joiner)`.
fn token(p: &mut dyn FieldPrinter, e: &Expr, c: CodegenClass, joiner: &str) -> String {
    let fs = fields::fields(c);
    let il = p.indent_level();
    let mut parts = vec![];
    for (i, f) in fs.iter().enumerate() {
        let s = if c.is_string() {
            let t = text(e).unwrap_or("").to_string();
            p.print_text(&t)
        } else {
            let v = &e.args()[i];
            if is_default(v, f.default) {
                continue;
            }
            let ilvl = if fields::is_indented(f.name) {
                il + 4
            } else {
                0
            };
            p.set_indent_level(ilvl);
            let s = indented(p, f.name, v);
            p.set_indent_level(il);
            s
        };
        let s = s.trim_start();
        parts.push(if i == 0 {
            s.to_string()
        } else {
            format!("{}={s}", f.name)
        });
    }
    format!("{}({})", c.name(), parts.join(joiner))
}

/// `Token._indented(printer, k, v)`.
fn indented(p: &mut dyn FieldPrinter, k: &str, v: &Expr) -> String {
    let il = p.indent_level();
    let joiner = field_joiner(k, il);
    let print = |p: &mut dyn FieldPrinter, a: &Expr| -> String {
        if codegen_class(a).is_some_and(CodegenClass::is_token) {
            print_node(p, a, &joiner).unwrap_or_else(|| p.print(a))
        } else {
            p.print(a)
        }
    };
    let items = match v.node() {
        Node::Compound(Compound::Tuple, a) => Some(a),
        Node::Compound(_, a) if codegen_class(v).is_some_and(CodegenClass::is_list) => Some(a),
        _ => None,
    };
    match items {
        Some(a) => {
            let parts: Vec<String> = a.iter().map(|x| print(p, x)).collect();
            let joined = parts.join(&joiner);
            if fields::is_indented(k) {
                format!("(\n{}{joined},\n{})", spaces(il), spaces(il - 4))
            } else if a.len() == 1 {
                format!("({joined},)")
            } else {
                format!("({joined})")
            }
        }
        None => print(p, v),
    }
}
impl FieldPrinter for StrPrinter<'_> {
    fn print(&mut self, e: &Expr) -> String {
        StrPrinter::print(self, e)
    }

    fn print_text(&mut self, s: &str) -> String {
        s.to_string()
    }

    fn is_str(&self) -> bool {
        true
    }

    fn indent_level(&self) -> i64 {
        self.indent_level
    }

    fn set_indent_level(&mut self, level: i64) {
        self.indent_level = level;
    }
}
impl FieldPrinter for ReprPrinter<'_> {
    fn print(&mut self, e: &Expr) -> String {
        self.repr(e)
    }

    fn print_text(&mut self, s: &str) -> String {
        crate::display::strings::py_str_repr(s)
    }

    fn is_str(&self) -> bool {
        false
    }

    fn indent_level(&self) -> i64 {
        self.indent_level
    }

    fn set_indent_level(&mut self, level: i64) {
        self.indent_level = level;
    }
}
