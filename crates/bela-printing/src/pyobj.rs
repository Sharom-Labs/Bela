//! Python's containers and scalars as printed objects (`sstr([x, y])`,
//! `latex((x,))`, `pretty({x: 1})`, `srepr(None)`): SymPy 1.14's
//! `_print_list`, `_print_tuple`, `_print_dict`, `_print_set`,
//! `_print_str`, `_print_int`, `_print_float`, `_print_bool`,
//! `_print_NoneType` and `emptyPrinter` of the str, repr, LaTeX and
//! pretty printers, over the engine's printing of the expressions inside.
//!
//! A function returns None where the object needs Python (a dict or set
//! whose items `default_sort_key` can't order natively).

use crate::Integer;
use crate::display::StrPrinter;
use crate::display::StrSettings;
use crate::display::strings::{py_float_repr, py_str_repr};
use crate::expr::Expr;
use crate::latex::settings::DecimalSeparator;
use crate::latex::{LatexPrinter, LatexSettings, wrap_mode};
use crate::order::sort_key;
use crate::pretty::stringpict::{Part, Pict, next};
use crate::pretty::{PrettyPrinter, seq_layout};

/// A Python object a printing function is given.
#[derive(Clone, Debug)]
pub enum PyObj {
    Expr(Expr),
    Int(Integer),
    Float(f64),
    Bool(bool),
    None,
    Str(String),
    List(Vec<PyObj>),
    Tuple(Vec<PyObj>),
    /// Items in insertion order.
    Dict(Vec<(PyObj, PyObj)>),
    /// Items in the set's iteration order.
    Set(Vec<PyObj>),
}

/// `default_sort_key` of an item, where it is native.
fn item_key(c: &crate::Context, o: &PyObj) -> Option<crate::order::Key> {
    match o {
        PyObj::Expr(e) => Some(sort_key(e)),
        PyObj::Int(i) => Some(sort_key(&c.integer(i.clone()))),
        _ => None,
    }
}

/// The items sorted by `default_sort_key`, or None.
fn sorted<'a, T>(
    c: &crate::Context,
    items: &'a [T],
    key: impl Fn(&T) -> &PyObj,
) -> Option<Vec<&'a T>> {
    let mut keyed = items
        .iter()
        .map(|t| Some((item_key(c, key(t))?, t)))
        .collect::<Option<Vec<_>>>()?;
    crate::order::sort_by_key(&mut keyed, |(key, _)| key.clone());
    Some(keyed.into_iter().map(|(_, t)| t).collect())
}

/// `StrPrinter` (or `StrReprPrinter`, by the settings) printing `o` at
/// `level`. Write the whole container into one buffer, keeping the level
/// at each leaf for `full_prec='auto'`.
fn str_at(
    p: &mut StrPrinter<'_>,
    c: &crate::Context,
    o: &PyObj,
    level: i64,
    out: &mut String,
) -> crate::Result<bool> {
    use std::fmt::Write as _;
    match o {
        PyObj::Expr(e) => match crate::display::str::atom_text(e, p.settings(), level + 1) {
            Some(text) => out.push_str(&text),
            None => out.push_str(&p.print_checked_at(e, level, false)?),
        },
        PyObj::Int(i) => write!(out, "{i}").expect("writing to a String cannot fail"),
        PyObj::Float(f) => out.push_str(&py_float_repr(*f)),
        PyObj::Bool(b) => out.push_str(if *b { "True" } else { "False" }),
        PyObj::None => out.push_str("None"),
        PyObj::Str(s) if p.settings().str_repr => out.push_str(&py_str_repr(s)),
        PyObj::Str(s) => out.push_str(s),
        PyObj::List(xs) => {
            out.push('[');
            if !str_items(p, c, xs, level, out)? {
                return Ok(false);
            }
            out.push(']');
        }
        PyObj::Tuple(xs) => {
            out.push('(');
            if !str_items(p, c, xs, level, out)? {
                return Ok(false);
            }
            if xs.len() == 1 {
                out.push(',');
            }
            out.push(')');
        }
        PyObj::Set(xs) if xs.is_empty() => out.push_str("set()"),
        PyObj::Set(xs) => {
            let Some(items) = sorted(c, xs, |x| x) else {
                return Ok(false);
            };
            out.push('{');
            if !str_items(p, c, items, level, out)? {
                return Ok(false);
            }
            out.push('}');
        }
        PyObj::Dict(kv) => {
            let Some(items) = sorted(c, kv, |(k, _)| k) else {
                return Ok(false);
            };
            out.push('{');
            for (i, (k, v)) in items.into_iter().enumerate() {
                if i != 0 {
                    out.push_str(", ");
                }
                if !str_at(p, c, k, level + 1, out)? {
                    return Ok(false);
                }
                out.push_str(": ");
                if !str_at(p, c, v, level + 1, out)? {
                    return Ok(false);
                }
            }
            out.push('}');
        }
    }
    Ok(true)
}

fn str_items<'a>(
    p: &mut StrPrinter<'_>,
    c: &crate::Context,
    items: impl IntoIterator<Item = &'a PyObj>,
    level: i64,
    out: &mut String,
) -> crate::Result<bool> {
    for (i, child) in items.into_iter().enumerate() {
        if i != 0 {
            out.push_str(", ");
        }
        if !str_at(p, c, child, level + 1, out)? {
            return Ok(false);
        }
    }
    Ok(true)
}

/// `sstr(o, **settings)` / `sstrrepr(o, **settings)`.
pub fn sstr(c: &crate::Context, o: &PyObj, s: StrSettings) -> crate::Result<Option<String>> {
    let mut p = StrPrinter::new(s);
    let mut text = String::new();
    Ok(str_at(&mut p, c, o, 0, &mut text)?.then_some(text))
}

/// `srepr(o)` (`ReprPrinter`'s `reprify` of containers, `repr` of
/// scalars; dicts and sets in their iteration order).
pub fn srepr(o: &PyObj) -> String {
    let all = |xs: &[PyObj]| xs.iter().map(srepr).collect::<Vec<_>>();
    match o {
        PyObj::Expr(e) => crate::display::srepr(e),
        PyObj::Int(i) => i.to_string(),
        PyObj::Float(f) => py_float_repr(*f),
        PyObj::Bool(b) => if *b { "True" } else { "False" }.into(),
        PyObj::None => "None".into(),
        PyObj::Str(s) => py_str_repr(s),
        PyObj::List(xs) => format!("[{}]", all(xs).join(", ")),
        PyObj::Tuple(xs) if xs.len() == 1 => format!("({},)", srepr(&xs[0])),
        PyObj::Tuple(xs) => format!("({})", all(xs).join(", ")),
        PyObj::Dict(kv) => {
            let parts: Vec<String> = kv
                .iter()
                .map(|(k, v)| format!("{}: {}", srepr(k), srepr(v)))
                .collect();
            format!("{{{}}}", parts.join(", "))
        }
        PyObj::Set(xs) if xs.is_empty() => "set()".into(),
        PyObj::Set(xs) => format!("{{{}}}", all(xs).join(", ")),
    }
}

/// The LaTeX of `o` at `level`; Err for `Unknown Decimal Separator`.
fn latex_at(
    p: &mut LatexPrinter<'_>,
    c: &crate::Context,
    o: &PyObj,
    level: i64,
) -> Result<Option<String>, String> {
    let sep = |p: &LatexPrinter<'_>| match p.settings().decimal_separator {
        DecimalSeparator::Period => Ok(","),
        DecimalSeparator::Comma => Ok(";"),
        _ => Err("Unknown Decimal Separator".to_string()),
    };
    let all = |p: &mut LatexPrinter<'_>, xs: &[&PyObj]| -> Result<Option<Vec<String>>, String> {
        let mut out = Vec::with_capacity(xs.len());
        for x in xs {
            match latex_at(p, c, x, level + 1)? {
                Some(s) => out.push(s),
                None => return Ok(None),
            }
        }
        Ok(Some(out))
    };
    Ok(Some(match o {
        PyObj::Expr(e) => p.print_at(e, level, false),
        PyObj::Int(i) => i.to_string(),
        PyObj::Float(f) => p.print_at(&c.float(*f), level, false),
        PyObj::Bool(b) => format!("\\text{{{}}}", if *b { "True" } else { "False" }),
        PyObj::None => "\\text{None}".into(),
        PyObj::Str(s) => format!(
            "\\mathtt{{\\text{{{}}}}}",
            crate::latex::symbols::latex_escape(s)
        ),
        PyObj::List(xs) => {
            let s = sep(p)?;
            let Some(v) = all(p, &xs.iter().collect::<Vec<_>>())? else {
                return Ok(None);
            };
            format!("\\left[ {}\\right]", v.join(&format!("{s} \\  ")))
        }
        PyObj::Tuple(xs) => {
            let s = sep(p)?;
            let Some(v) = all(p, &xs.iter().collect::<Vec<_>>())? else {
                return Ok(None);
            };
            if v.len() == 1 {
                format!("\\left( {}{s}\\right)", v[0])
            } else {
                format!("\\left( {}\\right)", v.join(&format!("{s} \\  ")))
            }
        }
        PyObj::Dict(kv) => {
            let Some(items) = sorted(c, kv, |(k, _)| k) else {
                return Ok(None);
            };
            let mut parts = Vec::with_capacity(items.len());
            for (k, v) in items {
                let (Some(k), Some(v)) =
                    (latex_at(p, c, k, level + 1)?, latex_at(p, c, v, level + 1)?)
                else {
                    return Ok(None);
                };
                parts.push(format!("{k} : {v}"));
            }
            format!("\\left\\{{ {}\\right\\}}", parts.join(", \\  "))
        }
        PyObj::Set(xs) => {
            let Some(items) = sorted(c, xs, |x| x) else {
                return Ok(None);
            };
            let s = sep(p)?;
            let Some(v) = all(p, &items)? else {
                return Ok(None);
            };
            format!("\\left\\{{{}\\right\\}}", v.join(&format!("{s} ")))
        }
    }))
}

/// `latex(o, **settings)`: Ok(None) where Python is needed; Err with
/// the message of a `ValueError` the printer raised.
pub fn latex(c: &crate::Context, o: &PyObj, s: LatexSettings) -> Result<Option<String>, String> {
    let mut p = LatexPrinter::new(s);
    let tex = latex_at(&mut p, c, o, 0)?;
    if let Some(msg) = p.take_error() {
        return Err(msg);
    }
    Ok(tex.map(|t| wrap_mode(p.settings(), &t)))
}

/// The picture of `o` at `level`.
fn pretty_at(p: &mut PrettyPrinter<'_>, c: &crate::Context, o: &PyObj, level: i64) -> Option<Pict> {
    let seq = |p: &mut PrettyPrinter<'_>, xs: &[&PyObj], l: Option<&str>, r: Option<&str>| {
        let forms = xs
            .iter()
            .map(|x| pretty_at(p, c, x, level + 1))
            .collect::<Option<Vec<_>>>()?;
        Some(seq_layout(&forms, l, r, ", ", true))
    };
    Some(match o {
        PyObj::Expr(e) => p.print_at(e, level, false),
        PyObj::Int(i) => Pict::atom(&i.to_string()),
        PyObj::Float(f) => Pict::atom(&py_float_repr(*f)),
        PyObj::Bool(b) => Pict::atom(if *b { "True" } else { "False" }),
        PyObj::None => Pict::atom("None"),
        PyObj::Str(s) => Pict::atom(s),
        PyObj::List(xs) => seq(p, &xs.iter().collect::<Vec<_>>(), Some("["), Some("]"))?,
        PyObj::Tuple(xs) if xs.len() == 1 => {
            let f = pretty_at(p, c, &xs[0], level + 1)?;
            let t = Pict::laid_atom(f.right1(","));
            Pict::laid_atom(
                t.parens_with(Some("("), Some(")"), true)
                    .unwrap_or_else(|| t.parens()),
            )
        }
        PyObj::Tuple(xs) => seq(p, &xs.iter().collect::<Vec<_>>(), Some("("), Some(")"))?,
        PyObj::Dict(kv) => {
            let items = sorted(c, kv, |(k, _)| k)?;
            let mut forms = Vec::with_capacity(items.len());
            for (k, v) in items {
                let kp = pretty_at(p, c, k, level + 1)?;
                let vp = pretty_at(p, c, v, level + 1)?;
                forms.push(Pict::laid_atom(next(&[
                    Part::Pict(&kp),
                    Part::Str(": "),
                    Part::Pict(&vp),
                ])));
            }
            seq_layout(&forms, Some("{"), Some("}"), ", ", true)
        }
        PyObj::Set(xs) if xs.is_empty() => Pict::atom("set()"),
        PyObj::Set(xs) => {
            let items = sorted(c, xs, |x| x)?;
            let body = seq(p, &items, None, None)?;
            Pict::laid_atom(
                body.parens_with(Some("{"), Some("}"), true)
                    .unwrap_or_else(|| body.parens()),
            )
        }
    })
}

/// `pretty(o)`'s picture before rendering, or None where Python is
/// needed.
pub fn pretty(p: &mut PrettyPrinter<'_>, c: &crate::Context, o: &PyObj) -> Option<Pict> {
    pretty_at(p, c, o, 0)
}

/// `MathMLContentPrinter.doprint(o)`: a list is `<list>` of its items,
/// an `int` (or `bool`) `<cn>`; any other object prints by
/// `emptyPrinter` as a `str`, which fails as SymPy's DOM code does
/// (`Err` with the `AttributeError` message).
pub fn mathml_content(
    p: &mut crate::mathml::MathmlPrinter<'_>,
    o: &PyObj,
) -> Result<String, String> {
    use crate::mathml::Xml;
    fn node(
        p: &mut crate::mathml::MathmlPrinter<'_>,
        o: &PyObj,
        level: i64,
        missing: &str,
    ) -> Result<Xml, String> {
        Ok(match o {
            PyObj::Expr(e) => p.print_at(e, level, false),
            PyObj::Int(i) => Xml::leaf("cn", &i.to_string()),
            PyObj::Bool(b) => Xml::leaf("cn", if *b { "True" } else { "False" }),
            PyObj::List(xs) => {
                let mut l = Xml::el("list");
                for x in xs {
                    l.push(node(p, x, level + 1, "nodeType")?);
                }
                l
            }
            _ => return Err(format!("'str' object has no attribute '{missing}'")),
        })
    }
    let x = node(p, o, 0, "toxml")?;
    Ok(crate::mathml::ascii_charrefs(&x.to_xml()))
}
