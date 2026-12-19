//! UnitSystem source queries and the reviewed composite-scale engine helper.
#[allow(unused_imports)]
use bela_physics::prelude::*;
use crate::op::{Op, Ty, pos};
use crate::{Ctx, Result, Value};
use bela_core::{Error, Expr};

// Retain the existing generic mapping-data bridge for legacy DimensionSystem
// fields. UnitSystem itself is a general instance, not a record codec.
pub fn lookup(ctx: &Ctx<'_>, map: &Value, key: &Value) -> Result<Option<Value>> {
    if let Some(d) = crate::object::dict::of(map) {
        return if crate::object::dict::contains(ctx, &d, key)? {
            crate::object::dict::get_item(ctx, &d, key).map(Some)
        } else {
            Ok(None)
        };
    }
    if let Value::Shared(owner) = map {
        if let Some(state) = owner.typed::<crate::physics_data::Container>() {
            return lookup(ctx, &crate::physics_data::read(&state)?, key);
        }
        if let Some(state) = owner.typed::<crate::shared_map::Mapping>() {
            if crate::shared_map::get_runtime(ctx.host, &state, key)?.is_none() {
                return Ok(None);
            }
            return crate::shared_map::get_runtime(ctx.host, &state, key);
        }
    }
    if let Value::Dict(entries) = map {
        ctx.host.hash_value(key)?;
        for (candidate, value) in entries {
            let equal = if !ctx.host.runtime_mapping_keys()
                && let (Value::Expr(a), Value::Expr(b)) = (candidate, key)
            {
                ctx.core.import(a)? == ctx.core.import(b)?
            } else {
                ctx.host.same_object(candidate, key) || ctx.host.eq(candidate, key)?
            };
            if equal {
                return Ok(Some(value.clone()));
            }
        }
        return Ok(None);
    }
    if !ctx.host.mapping_contains(map, key)? {
        return Ok(None);
    }
    Ok(Some(ctx.host.item_object(ctx, map, key)?))
}

fn core_callback<T>(
    f: impl FnOnce(&mut Option<crate::NativeError>) -> bela_core::Result<T>,
) -> Result<T> {
    let mut error = None;
    let result = f(&mut error);
    if let Some(error) = error {
        Err(error)
    } else {
        Ok(result?)
    }
}
fn callback_expr(
    ctx: &Ctx<'_>,
    value: Result<Value>,
    error: &mut Option<crate::NativeError>,
) -> bela_core::Result<Expr> {
    match value.and_then(|value| Ok(ctx.core.import(&ctx.sympify_expr(&value)?)?)) {
        Ok(value) => Ok(value),
        Err(e) => {
            *error = Some(e);
            Err(Error::Unsupported("quantity metadata callback".into()))
        }
    }
}
/// Shared implementation of the project's reviewed master #27821 correction.
pub fn composite_scale(ctx: &Ctx<'_>, owner: &Value, unit: &Value) -> Result<Option<Value>> {
    let Ok(expression) = ctx.basic(unit) else {
        return Ok(None);
    };
    let expression = ctx.core.import(&expression)?;
    let composite = core_callback(|error| {
        ctx.core.unit_composite_scale_factor(&expression, &mut |q| {
            callback_expr(
                ctx,
                crate::method_dispatch::call(
                    ctx,
                    owner,
                    "get_quantity_scale_factor",
                    vec![Value::Expr(q.clone())],
                ),
                error,
            )
        })
    })?;
    Ok(composite.map(Value::Expr))
}
macro_rules! query {
    ($id:ident, $method:literal, $arg:literal, $body:expr) => {
        pub static $id: Op = Op::method(
            concat!("UnitSystem.", $method),
            concat!("sympy.physics.units.unitsystem.UnitSystem.", $method),
            "UnitSystem",
            &[pos("self", Ty::Any), pos($arg, Ty::Any)],
            Ty::Any,
            $body,
        )
        .borrow_objects()
        .runtime_class("sympy.physics.units.unitsystem", "UnitSystem");
    };
}
query!(DIMENSION, "get_quantity_dimension", "unit", |c, a| {
    super::unit_system10::get_quantity(c, &a.value(0), &a.value(1), false)
});
query!(SCALE, "get_quantity_scale_factor", "unit", |c, a| {
    super::unit_system10::get_quantity(c, &a.value(0), &a.value(1), true)
});
query!(DIMENSIONAL, "get_dimensional_expr", "expr", |c, a| {
    super::unit_system10::dimensional(c, &a.value(0), &a.value(1))
});
