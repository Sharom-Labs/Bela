//! The printed object as the printers see it: a value of Python's
//! containers and scalars ([`PyObj`]) for the str, repr, LaTeX and
//! pretty printers, and the code printers' item (`CodePrinter.doprint`'s
//! `_convert_python_lists`, `sympify` and `_handle_assign_to`).

use bela_code_printing::code::Item;
use bela_core::{Context, Expr};
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_printing::pyobj::PyObj;

use super::{printed, unsupported};
use crate::error::Result;
use crate::value::Value;

/// `v` as a printed Python object, or None for a value only the host can
/// print (a host object, an iterator, ...).
pub fn py_obj(c: &Context, v: &Value) -> Result<Option<PyObj>> {
    let all = |xs: &[Value]| -> Result<Option<Vec<PyObj>>> {
        let mut out = Vec::with_capacity(xs.len());
        for x in xs {
            match py_obj(c, x)? {
                Some(o) => out.push(o),
                None => return Ok(None),
            }
        }
        Ok(Some(out))
    };
    Ok(Some(match v {
        Value::Expr(_) => PyObj::Expr(printed(c, v)?),
        Value::Payload(__n16_payload_0)
            if bela_native_poly_values::models::transport::POLY
                .borrow(&__n16_payload_0)
                .is_some_and(|__n16_data| matches!(__n16_data, _)) =>
        {
            let _ = bela_native_poly_values::models::transport::POLY
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            PyObj::Expr(printed(c, v)?)
        }
        value if crate::owner::native_result(value) => PyObj::Expr(printed(c, value)?),
        Value::Int(i) => PyObj::Int(i.clone()),
        Value::Float(f) => PyObj::Float(*f),
        Value::Bool(b) => PyObj::Bool(*b),
        Value::None => PyObj::None,
        Value::Str(s) => PyObj::Str(s.to_string()),
        Value::List(xs) => match all(xs)? {
            Some(v) => PyObj::List(v),
            None => return Ok(None),
        },
        Value::Tuple(xs) => match all(xs)? {
            Some(v) => PyObj::Tuple(v),
            None => return Ok(None),
        },
        Value::Set(xs) => match all(xs)? {
            Some(v) => PyObj::Set(v),
            None => return Ok(None),
        },
        Value::Dict(kv) => {
            let mut out = Vec::with_capacity(kv.len());
            for (k, x) in kv {
                match (py_obj(c, k)?, py_obj(c, x)?) {
                    (Some(k), Some(x)) => out.push((k, x)),
                    _ => return Ok(None),
                }
            }
            PyObj::Dict(out)
        }
        _ => return Ok(None),
    }))
}

/// `sympify(v)` for a code printer; `None` (whose printing fails on a
/// Python attribute) needs the host.
fn sympified(c: &Context, v: &Value) -> Result<Expr> {
    if v.is_none() {
        return Err(unsupported("printing None in code"));
    }
    printed(c, v)
}

/// The printed object `None`: the code printers' `expr.replace(...)`
/// fails on it.
fn none_error() -> crate::error::NativeError {
    crate::error::NativeError::Core(bela_core::Error::Attribute(
        "'NoneType' object has no attribute 'replace'".into(),
    ))
}

/// A converted list's element (`List(*args)` sympifies it).
fn element(c: &Context, v: &Value) -> Result<Item> {
    Ok(match v {
        Value::List(xs) => Item::List(xs.iter().map(|x| element(c, x)).collect::<Result<_>>()?),
        Value::Tuple(xs) => tuple(c, xs.iter().map(|x| element(c, x)).collect::<Result<_>>()?),
        v => Item::Expr(sympified(c, v)?),
    })
}

/// A tuple sympified: a `Tuple` when its elements are expressions.
fn tuple(c: &Context, items: Vec<Item>) -> Item {
    let exprs: Option<Vec<Expr>> = items
        .iter()
        .map(|i| match i {
            Item::Expr(e) => Some(e.clone()),
            _ => None,
        })
        .collect();
    match exprs.map(|es| c.tuple(&es)) {
        Some(Ok(t)) => Item::Expr(t),
        _ => Item::PyTuple(items),
    }
}

/// `doprint`'s `expr`: Python lists become `List`s, the rest is
/// sympified (with `assign_to`, a tuple stays a sequence).
pub fn code_item(c: &Context, v: &Value, assigned: bool) -> Result<Item> {
    Ok(match v {
        Value::List(xs) => Item::List(xs.iter().map(|x| element(c, x)).collect::<Result<_>>()?),
        Value::Tuple(xs) => {
            let items: Vec<Item> = xs.iter().map(|x| element(c, x)).collect::<Result<_>>()?;
            if assigned {
                Item::PyTuple(items)
            } else {
                tuple(c, items)
            }
        }
        Value::Dict(kv) => Item::Dict(
            kv.iter()
                .map(|(k, x)| Ok((sympified(c, k)?, element(c, x)?)))
                .collect::<Result<_>>()?,
        ),
        Value::Str(s) if assigned => Item::Str(s.to_string()),
        Value::None => return Err(none_error()),
        v => Item::Expr(sympified(c, v)?),
    })
}

/// `doprint`'s `assign_to`: sequences of names or expressions.
pub fn assign_item(c: &Context, v: &Value) -> Result<Item> {
    Ok(match v {
        Value::List(xs) => Item::PyList(
            xs.iter()
                .map(|x| assign_item(c, x))
                .collect::<Result<_>>()?,
        ),
        Value::Tuple(xs) => Item::PyTuple(
            xs.iter()
                .map(|x| assign_item(c, x))
                .collect::<Result<_>>()?,
        ),
        Value::Str(s) => Item::Str(s.to_string()),
        Value::Expr(e) => Item::Expr(e.clone()),
        v => Item::Expr(printed(c, v)?),
    })
}
