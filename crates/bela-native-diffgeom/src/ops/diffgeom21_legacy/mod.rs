//! Deprecated, mutable coordinate connections; actual owner dictionaries stay live.
#[allow(unused_imports)]
use bela_vector::prelude::*;
use super::diffgeom21_model as model;
use crate::bind::Args;
use crate::object::{attr, iter, slot};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::{Ctx, Result, Value};
use bela_core::Error;

pub static COORDSYSTEM_CONNECT_TO: Op = Op::method(
    "CoordSystem.connect_to",
    "sympy.diffgeom.diffgeom.CoordSystem.connect_to",
    "CoordSystem",
    &[
        pos("self", Ty::Any),
        pos("to_sys", Ty::Any),
        pos("from_coords", Ty::Any),
        pos("to_exprs", Ty::Any),
        opt("inverse", Ty::Any, Lit::Bool(true)),
        opt("fill_in_gaps", Ty::Any, Lit::Bool(false)),
    ],
    Ty::Any,
    connect,
)
.borrow_objects();

fn connect(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    model::warn(
        c,
        "The CoordSystem.connect_to() method is deprecated. Instead, generate a new instance of CoordSystem with the 'relations' keyword argument (CoordSystem classes are now immutable).",
    )?;
    let dummyfy = c.host.module_operation(model::MODULE, "dummyfy")?;
    let result = if matches!(&dummyfy, Value::Builtin("dummyfy")) {
        c.host.call_operation(
            c,
            &super::diffgeom21_dummyfy::DUMMYFY,
            vec![a.value(2), a.value(3)],
        )?
    } else {
        c.host.call_object(&dummyfy, vec![a.value(2), a.value(3)])?
    };
    let pair = iter::items(c, &result)?;
    if pair.len() != 2 {
        return Err(Error::InvalidArgument(if pair.len() < 2 {
            format!(
                "not enough values to unpack (expected 2, got {})",
                pair.len()
            )
        } else {
            "too many values to unpack (expected 2)".into()
        })
        .into());
    }
    let forward = Value::Tuple(
        pair.iter()
            .map(|v| Ok(Value::Expr(c.core.matrix_arg(&model::matrix_input(c, v)?))))
            .collect::<Result<Vec<_>>>()?,
    );
    let transforms = attr::get(c, &a.value(0), "transforms")?;
    slot::set_item(c, &transforms, a.value(1), forward)?;
    if c.truthy(&a.value(4))? {
        // Assignment evaluates the inverse RHS before the target dictionary.
        let value = attr::call(c, &a.value(0), "_inv_transf", pair)?;
        let reverse = attr::get(c, &a.value(1), "transforms")?;
        slot::set_item(c, &reverse, a.value(0), value)?;
    }
    if c.truthy(&a.value(5))? {
        attr::call(c, &a.value(0), "_fill_gaps_in_transformations", vec![])?;
    }
    Ok(Value::None)
}

pub static COORDSYSTEM_COORD_TUPLE_TRANSFORM_TO: Op = Op::method(
    "CoordSystem.coord_tuple_transform_to",
    "sympy.diffgeom.diffgeom.CoordSystem.coord_tuple_transform_to",
    "CoordSystem",
    &[
        pos("self", Ty::Any),
        pos("to_sys", Ty::Any),
        pos("coords", Ty::Any),
    ],
    Ty::Any,
    transform,
)
.borrow_objects();

fn transform(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    model::warn(
        c,
        "The CoordSystem.coord_tuple_transform_to() method is deprecated. Use the CoordSystem.transform() method instead.",
    )?;
    let coordinates = model::matrix_input(c, &a.value(2))?;
    if !c.truthy(&model::compare(c, &a.value(0), &a.value(1), true)?)? {
        return Ok(Value::Expr(c.core.matrix_arg(&coordinates)));
    }
    let pair = c.host.ignoring_deprecations(&mut || {
        let transforms = attr::get(c, &a.value(0), "transforms")?;
        legacy_lookup(c, &transforms, &a.value(1))
    })?;
    let pair = iter::items(c, &pair)?;
    if pair.len() != 2 {
        return Err(Error::InvalidArgument(if pair.len() < 2 {
            format!(
                "not enough values to unpack (expected 2, got {})",
                pair.len()
            )
        } else {
            "too many values to unpack (expected 2)".into()
        })
        .into());
    }
    let method = if c.host.exports_containers() {
        Some(attr::get(c, &pair[1], "subs")?)
    } else {
        None
    };
    let from = iter::of(c, &pair[0])?;
    let mut pairs = Vec::new();
    let mut coordinates = coordinates.data.into_iter();
    while let Some(old) = c.host.next_object(&from)? {
        let Some(coordinate) = coordinates.next() else {
            break;
        };
        pairs.push(Value::Tuple(vec![old, Value::Expr(coordinate)]));
    }
    if let Some(method) = method {
        c.host.call_object(&method, vec![Value::List(pairs)])
    } else {
        c.host.call_operation(
            c,
            crate::find("MatrixBase.subs").expect("registered N17 operation"),
            vec![pair[1].clone(), Value::List(pairs)],
        )
    }
}
/// Native owner keys retain original parents. Their mathematical comparison
/// must project those parents, just as CoordSystem.transform's equality does.
/// Hosted mappings keep their actual __getitem__ protocol under the warning scope.
fn legacy_lookup(c: &Ctx<'_>, mapping: &Value, key: &Value) -> Result<Value> {
    let builtin = if c.host.exports_containers() {
        mapping.clone()
    } else {
        crate::object::instance::base(mapping)?.unwrap_or_else(|| mapping.clone())
    };
    if !c.host.exports_containers()
        && crate::object::instance::basic(key).is_some()
        && let Some(crate::Items::Mapping(items)) = c.items(&builtin)?
    {
        let key_node = model::node(c, key)?;
        for (stored, value) in items {
            if model::node(c, &stored).is_ok_and(|node| node == key_node) {
                return Ok(value);
            }
        }
        return Err(Error::KeyExpr(key_node).into());
    }
    slot::get_item(c, mapping, key)
}
crate::register_ops! { COORDSYSTEM_CONNECT_TO, COORDSYSTEM_COORD_TUPLE_TRANSFORM_TO }
