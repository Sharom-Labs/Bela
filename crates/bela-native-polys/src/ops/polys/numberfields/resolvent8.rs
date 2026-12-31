//! Shared-table operations of `sympy.polys.numberfields.galois_resolvents` and related.
//!
//! Scaffolded by `just new-op`; registered by `register_ops!` below.

#![allow(clippy::unnecessary_wraps)]
#[allow(unused_imports)]
use crate::ValueExt as _;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::op::{Op, Ty, pos};
use crate::value::Value;
use bela_core::Error;

/// `get_resolvent_by_lookup(T, number)`
pub static GET_RESOLVENT_BY_LOOKUP: Op = Op::function(
    "get_resolvent_by_lookup",
    "sympy.polys.numberfields.galois_resolvents.get_resolvent_by_lookup",
    &[pos("T", Ty::Any), pos("number", Ty::Any)],
    Ty::Any,
    get_resolvent_by_lookup,
);

fn get_resolvent_by_lookup(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let input = a.value(0);
    let (poly, _) = c.poly_of(&input)?.ok_or_else(|| {
        Error::Attribute(format!(
            "'{}' object has no attribute 'degree'",
            c.host.type_name(&input)
        ))
    })?;
    let number = a.value(1);
    // A Python dict lookup accepts numeric keys such as 0.0, but does not
    // truncate them or accept a string spelling of an integer.
    if let Value::List(_) | Value::Dict(_) | Value::Set(_) = &number {
        return Err(Error::Type(format!(
            "cannot use 'tuple' as a dict key (unhashable type: '{}')",
            c.host.type_name(&number)
        ))
        .into());
    }
    // None is intrinsically hashable, though the native cache hash service
    // has no cross-runtime numeric hash for that singleton.
    if !number.is_none() {
        c.host.hash_value(&number)?;
    }
    let degree = c.core.poly_degree(&poly, 0);
    let mut selected = None;
    for ((n, k), _) in bela_polytools::numberfields::galois::lookup::TABLE {
        if degree == Some(*n as i64) && c.host.eq(&number, &Value::int(*k as i64))? {
            selected = Some(*k);
            break;
        }
    }
    let Some(selected) = selected else {
        let degree = degree
            .map(Value::int)
            .unwrap_or_else(|| Value::Expr(c.core.special(bela_core::Special::NegativeInfinity)));
        let key = Value::Tuple(vec![degree, number]);
        let message = c.host.repr(&key)?;
        return Err(crate::NativeError::Key { key, message });
    };
    let bela_polys::densebasic::Dmp::L(coefficients) = &poly.rep else {
        let message = if selected == 1 && degree == Some(4) || selected == 2 {
            "bad operand type for unary -: 'list'"
        } else {
            "can't multiply sequence by non-int of type 'list'"
        };
        return Err(Error::Type(message.into()).into());
    };
    let result = c
        .detached_value(|| {
            bela_polytools::numberfields::galois::lookup::evaluate(
                coefficients,
                selected,
                &poly.dom,
            )
        })?
        .expect("checked resolvent key");
    let mut values = vec![Value::int(1)];
    values.extend(result.into_iter().map(|v| Value::element(&poly.dom, v)));
    Ok(Value::List(values))
}

crate::register_ops! {
    GET_RESOLVENT_BY_LOOKUP,
}
