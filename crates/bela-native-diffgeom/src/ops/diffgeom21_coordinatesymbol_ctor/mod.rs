//! Shared-table operations of `sympy.diffgeom.diffgeom` and related.
//!
//! Scaffolded by `just new-op`; registered by `register_ops!` below.

#![allow(clippy::unnecessary_wraps)]

use super::diffgeom21_model as model;
use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::object::{attr, instance, slot};
use crate::op::{Op, Ty, pos, varkw};
use crate::value::Value;
use bela_core::{Error, assume::Fact};
use bela_diffgeom::Role;

/// `__new__(cls, coord_sys, index, **assumptions)`
pub static COORDINATESYMBOL_DUNDER_NEW: Op = Op::method(
    "CoordinateSymbol.__new__",
    "sympy.diffgeom.diffgeom.CoordinateSymbol.__new__",
    "CoordinateSymbol",
    &[
        pos("cls", Ty::Any),
        pos("coord_sys", Ty::Any),
        pos("index", Ty::Any),
        varkw("assumptions"),
    ],
    Ty::Any,
    coordinatesymbol_dunder_new,
)
.staticmethod()
.borrow_objects();

fn coordinatesymbol_dunder_new(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let system_args = attr::get(c, &a.value(1), "args")?;
    let symbols = slot::get_item(c, &system_args, &Value::int(2))?;
    let symbol = slot::get_item(c, &symbols, &a.value(2))?;
    let name = attr::get(c, &symbol, "name")?;
    let name = c.string(&name, "name")?;
    let mut given = Vec::new();
    for (key, value) in &a.varkw {
        if let Some(fact) = Fact::from_name(key) {
            if fact == Fact::Commutative
                && (c.host.same_object(value, &Value::None)
                    || !(c.host.eq(value, &Value::Bool(true))?
                        || c.host.eq(value, &Value::Bool(false))?))
            {
                return Err(Error::InvalidArgument(
                    "CoordinateSymbol commutativity must be True or False.".into(),
                )
                .into());
            }
            if !c.host.same_object(value, &Value::None) {
                given.push((fact, c.truthy(value)?));
            }
        }
    }
    let opaque = c
        .host
        .expression_node_class(&a.value(0))?
        .unwrap_or_else(|| model::canonical(Role::CoordinateSymbol));
    let class = c.host.class_identity(&a.value(0))?;
    let key = c
        .core
        .tuple(&[model::node(c, &a.value(1))?, model::node(c, &a.value(2))?])?;
    let node = c
        .core
        .symbol_subclass_keyed(&name, &given, &opaque, Some(key))?;
    let owner = if let Some(cached) = c.host.cached_expression(&node)? {
        cached
    } else {
        instance::live_for_node(&model::COORDINATESYMBOL, &node).unwrap_or_else(|| {
            Value::Shared(instance::new_basic(&model::COORDINATESYMBOL, class, node).object())
        })
    };
    attr::set(c, &owner, "coord_sys", a.value(1))?;
    attr::set(c, &owner, "index", a.value(2))?;
    Ok(owner)
}

crate::register_ops! {
    COORDINATESYMBOL_DUNDER_NEW,
}
