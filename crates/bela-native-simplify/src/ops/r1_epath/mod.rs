//! Legacy typed EPath text parsing, relocated from its Python carrier.
//! The public canonical epath9 implementation remains unchanged.
//! Caller objects and traversal remain outside this independent text kernel.
use crate::op::{Op, Ty, pos};
use crate::{NativeError, Result, Value};
use bela_core::Error;

fn value_error(message: impl Into<String>) -> NativeError {
    Error::InvalidArgument(message.into()).into()
}
fn type_error(message: impl Into<String>) -> NativeError {
    Error::Type(message.into()).into()
}
fn not_implemented(message: impl Into<String>) -> NativeError {
    Error::NotImplemented(message.into()).into()
}

/// The range of a selector: an index or a slice.
#[derive(Clone, Debug)]
pub enum Span {
    Index(isize),
    Slice(Option<isize>, Option<isize>, Option<isize>),
}

/// One selector: attributes, types and the range.
#[derive(Clone, Debug)]
pub struct Selector {
    pub attrs: Vec<String>,
    pub types: Vec<String>,
    pub span: Option<Span>,
}

/// Python's `int(s)` of a selector's number.
fn parse_int(s: &str) -> Result<isize> {
    s.trim()
        .parse::<isize>()
        .map_err(|_| value_error(format!("invalid literal for int() with base 10: '{s}'")))
}

pub fn parse(path: &str) -> Result<Vec<Selector>> {
    if path.is_empty() {
        return Err(value_error("empty EPath"));
    }
    let Some(path) = path.strip_prefix('/') else {
        return Err(not_implemented("non-root EPath"));
    };
    let mut epath = vec![];
    for selector in path.split('/') {
        let selector = selector.trim();
        if selector.is_empty() {
            return Err(value_error("empty selector"));
        }
        let index = selector
            .char_indices()
            .find(|(_, c)| !(c.is_alphanumeric() || matches!(c, '_' | '|' | '?')))
            .map_or(selector.len(), |(i, _)| i);
        let (mut attrs, mut types) = (vec![], vec![]);
        let mut rest = selector;
        if index > 0 {
            let elements = &selector[..index];
            rest = &selector[index..];
            for element in elements.split('|') {
                let element = element.trim();
                if element.is_empty() {
                    return Err(value_error("empty element"));
                }
                match element.strip_suffix('?') {
                    Some(a) => attrs.push(a.to_string()),
                    None => types.push(element.to_string()),
                }
            }
        }
        let mut span = None;
        if rest != "*" {
            if let Some(inner) = rest.strip_prefix('[') {
                let Some(i) = inner.find(']') else {
                    return Err(value_error("expected ']', got EOL"));
                };
                let body = &inner[..i];
                span = Some(if !body.contains(':') {
                    Span::Index(parse_int(body)?)
                } else {
                    let parts: Vec<Option<isize>> = body
                        .splitn(4, ':')
                        .map(|e| {
                            if e.is_empty() {
                                Ok(None)
                            } else {
                                parse_int(e).map(Some)
                            }
                        })
                        .collect::<Result<_>>()?;
                    if parts.len() > 3 {
                        return Err(type_error("slice expected at most 3 arguments, got 4"));
                    }
                    let g = |k: usize| parts.get(k).copied().flatten();
                    Span::Slice(g(0), g(1), g(2))
                });
                rest = &inner[i + 1..];
            }
            if !rest.is_empty() {
                return Err(value_error("trailing characters in selector"));
            }
        }
        epath.push(Selector { attrs, types, span });
    }
    Ok(epath)
}

fn optional_index(value: Option<isize>) -> Value {
    value.map_or(Value::None, |value| Value::int(value as i64))
}
fn selector_value(selector: Selector) -> Value {
    let names = |values: Vec<String>| Value::Tuple(values.iter().map(|s| Value::str(s)).collect());
    let span = match selector.span {
        None => Value::None,
        Some(Span::Index(value)) => {
            Value::Tuple(vec![Value::str("index"), Value::int(value as i64)])
        }
        Some(Span::Slice(a, b, c)) => Value::Tuple(vec![
            Value::str("slice"),
            optional_index(a),
            optional_index(b),
            optional_index(c),
        ]),
    };
    Value::Tuple(vec![names(selector.attrs), names(selector.types), span])
}

pub static PARSE: Op = Op::function(
    "_r1_epath_parse",
    "sympy_bela._runtime.r1_epath_parse",
    &[pos("path", Ty::Str)],
    Ty::Any,
    |c, args| {
        let path = c.string(&args.value(0), "path")?;
        Ok(Value::Tuple(
            parse(&path)?.into_iter().map(selector_value).collect(),
        ))
    },
);
crate::register_ops! { PARSE, }
