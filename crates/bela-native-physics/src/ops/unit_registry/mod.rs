//! Mutable unit registry data, through engine-owned mapping handles.
#[allow(unused_imports)]
use bela_physics::prelude::*;
use crate::object::dict;
use crate::op::{Ty, pos};
use crate::{
    Args, Ctx, Op, Result, Value,
    shared_map::{self, Mapping, State},
};
use bela_core::Error;
use crate::unit_maps::UnitMap;
fn state(ctx: &Ctx<'_>, v: &Value) -> Result<State> {
    ctx.host
        .shared_object(v)?
        .and_then(|o| o.typed::<Mapping>())
        .ok_or_else(|| Error::Type("expected shared mapping".into()).into())
}
fn set_dimension(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let registry = ctx.host.unit_registry(UnitMap::Dimension.field(), &crate::ops::quantity_mapper10::CLASS)?;
    ctx.host
        .mutable_mapping_set(&registry, &a.value(0), &a.value(1))?;
    Ok(Value::None)
}
pub static SET_GLOBAL_DIMENSION: Op = Op::method(
    "Quantity.set_global_dimension",
    "sympy.physics.units.quantities.Quantity.set_global_dimension",
    "Quantity",
    &[pos("self", Ty::Any), pos("dimension", Ty::Any)],
    Ty::Any,
    set_dimension,
)
.borrow_objects();
pub static UNIT_GLOBAL_MAP: Op = Op::function(
    "_unit_global_map",
    "sympy_bela._runtime.unit_global_map",
    &[pos("name", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let kind = UnitMap::parse(&ctx.host.to_str(&a.value(0))?)?;
        ctx.host.unit_registry(kind.field(), &crate::ops::quantity_mapper10::CLASS)
    },
);
pub static MAP_SET: Op = Op::function(
    "_map_set",
    "sympy_bela._runtime.map_set",
    &[
        pos("mapping", Ty::Any),
        pos("key", Ty::Any),
        pos("value", Ty::Any),
    ],
    Ty::Any,
    |ctx, a| {
        ctx.host
            .mutable_mapping_set(&a.value(0), &a.value(1), &a.value(2))?;
        Ok(Value::None)
    },
)
.borrow_objects();
pub static MAP_GET: Op = Op::function(
    "_map_get",
    "sympy_bela._runtime.map_get",
    &[pos("mapping", Ty::Any), pos("key", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        if ctx.host.exports_containers()
            || dict::of(&a.value(0)).is_some()
            || matches!(a.value(0), Value::Dict(_))
        {
            return crate::object::slot::get_item(ctx, &a.value(0), &a.value(1));
        }
        shared_map::get(ctx.host, &state(ctx, &a.value(0))?, &a.value(1))?
            .ok_or_else(|| Error::Key("mapping key".into()).into())
    },
)
.borrow_objects();
pub static MAP_LEN: Op = Op::function(
    "_map_len",
    "sympy_bela._runtime.map_len",
    &[pos("mapping", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let n = if ctx.host.exports_containers()
            || dict::of(&a.value(0)).is_some()
            || matches!(a.value(0), Value::Dict(_))
        {
            crate::object::slot::len(ctx, &a.value(0))?
        } else {
            shared_map::len(&state(ctx, &a.value(0))?)?
        };
        Ok(Value::int(n as i64))
    },
)
.borrow_objects();
// Minimal native value construction for a default unit name. A transport
// fixture, not a replacement for the public constructors' runtime metadata.
pub static UNIT_EXPR: Op = Op::function(
    "_unit_expr",
    "sympy_bela._runtime.unit_expr",
    &[pos("kind", Ty::Any), pos("name", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let kind = ctx.host.to_str(&a.value(0))?;
        let name = ctx.core.symbol(&ctx.host.to_str(&a.value(1))?);
        let e = match kind.as_str() {
            "quantity" => ctx
                .core
                .unit_quantity(false, &name, &name, [None; 4], false)?,
            "dimension" => ctx.core.unit_dimension(&name, None)?,
            _ => return Err(Error::InvalidArgument("unknown unit expression kind".into()).into()),
        };
        Ok(Value::Expr(e))
    },
);
pub static MAP_NEW: Op = Op::function(
    "_map_new",
    "sympy_bela._runtime.map_new",
    &[],
    Ty::Any,
    |_, _| Ok(Value::Shared(shared_map::new().object())),
);
pub static MAP_REMOVE: Op = Op::function(
    "_map_remove",
    "sympy_bela._runtime.map_remove",
    &[pos("mapping", Ty::Any), pos("key", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        if ctx.host.exports_containers() {
            return crate::object::attr::call(ctx, &a.value(0), "pop", vec![a.value(1)]);
        }
        if let Some(d) = dict::of(&a.value(0)) {
            return dict::pop(ctx, &d, &a.value(1), None);
        }
        shared_map::remove(ctx.host, &state(ctx, &a.value(0))?, &a.value(1))?
            .ok_or_else(|| Error::Key("mapping key".into()).into())
    },
)
.borrow_objects();
pub static MAP_CLEAR: Op = Op::function(
    "_map_clear",
    "sympy_bela._runtime.map_clear",
    &[pos("mapping", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        if ctx.host.exports_containers() {
            return crate::object::attr::call(ctx, &a.value(0), "clear", vec![]);
        }
        if let Some(d) = dict::of(&a.value(0)) {
            dict::clear(ctx, &d)?;
        } else {
            shared_map::clear(&state(ctx, &a.value(0))?)?;
        }
        Ok(Value::None)
    },
)
.borrow_objects();
