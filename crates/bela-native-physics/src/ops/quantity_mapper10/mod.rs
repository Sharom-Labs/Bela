//! QuantityMapper's ordinary dictionaries, live class maps and callbacks.
use crate::object::{
    attr, base, callable,
    class::{ClassAttrs, ClassSpec},
    list, slot,
};
use crate::op::{Op, Ty, pos, varargs, varkw};
use crate::{Args, Arith, Ctx, Result, Value, raw_ops};
use bela_core::Error;
#[allow(unused_imports)]
use bela_physics::prelude::*;
pub const MODULE: &str = "sympy.physics.units.dimensions";
crate::register_ops! { QUANTITYMAPPER_DUNDER_INIT, QUANTITYMAPPER_SET_QUANTITY_DIMENSION, QUANTITYMAPPER_SET_QUANTITY_SCALE_FACTOR, QUANTITYMAPPER_GET_QUANTITY_DIMENSION, QUANTITYMAPPER_GET_QUANTITY_SCALE_FACTOR, PREDICATE, PREFIX_FACTOR, QUANTITY_FACTOR, }
crate::register_classes! { CLASS, }
crate::register_class_attrs! { ATTRS, }
pub static CLASS: ClassSpec = ClassSpec {
    key: "sympy.physics.units.dimensions._QuantityMapper",
    name: "_QuantityMapper",
    module: MODULE,
    properties: &[],
    methods: &[
        &QUANTITYMAPPER_DUNDER_INIT,
        &QUANTITYMAPPER_SET_QUANTITY_DIMENSION,
        &QUANTITYMAPPER_SET_QUANTITY_SCALE_FACTOR,
        &QUANTITYMAPPER_GET_QUANTITY_DIMENSION,
        &QUANTITYMAPPER_GET_QUANTITY_SCALE_FACTOR,
    ],
};
pub static ATTRS: ClassAttrs = ClassAttrs {
    class: &CLASS,
    attrs: &[
        ("_quantity_scale_factors_global", fresh_dict),
        ("_quantity_dimensional_equivalence_map_global", fresh_dict),
        ("_quantity_dimension_global", fresh_dict),
    ],
};
pub fn is(c: &Ctx<'_>, value: &Value, module: &str, name: &str) -> Result<bool> {
    let cls = base::global_value(c, module, name, Value::Class(name.into()))?;
    c.host.instance_of(value, &cls)
}
pub fn dimension(c: &Ctx<'_>, name: Value) -> Result<Value> {
    base::call_global(c, MODULE, "Dimension", vec![name], vec![], |c, args| {
        Ok(Value::Expr(
            c.core.unit_dimension(&c.sympify_expr(&args[0])?, None)?,
        ))
    })
}
pub fn fresh_dict() -> Value {
    Value::Shared(crate::object::dict::new(crate::object::dict::Flavor::Dict).object())
}
pub static QUANTITYMAPPER_DUNDER_INIT: Op = Op::method(
    "_QuantityMapper.__init__",
    "sympy.physics.units.dimensions._QuantityMapper.__init__",
    "_QuantityMapper",
    &[
        pos("self", Ty::Any),
        varargs("args", Ty::Any),
        varkw("kwargs"),
    ],
    Ty::Any,
    |c, a| {
        for name in ["_quantity_dimension_map", "_quantity_scale_factors"] {
            // Source literals are fresh runtime dictionaries. Do not build and
            // export a general native owner just to import that empty map back
            // through a field descriptor on the very next boundary.
            let dictionary = if c.host.exports_containers() {
                c.host.dictionary(vec![])?
            } else {
                fresh_dict()
            };
            attr::set(c, &a.value(0), name, dictionary)?;
        }
        Ok(Value::None)
    },
)
.borrow_objects();
pub static QUANTITYMAPPER_SET_QUANTITY_DIMENSION: Op = Op::method(
    "_QuantityMapper.set_quantity_dimension",
    "sympy.physics.units.dimensions._QuantityMapper.set_quantity_dimension",
    "_QuantityMapper",
    &[
        pos("self", Ty::Any),
        pos("quantity", Ty::Any),
        pos("dimension", Ty::Any),
    ],
    Ty::Any,
    |c, a| {
        let quantity = base::global_value(
            c,
            "sympy.physics.units",
            "Quantity",
            Value::Class("Quantity".into()),
        )?;
        let owner = a.value(0);
        let mut d = c.sympify(&a.value(2))?;
        if !is(c, &d, MODULE, "Dimension")? {
            if c.host.eq(&d, &Value::int(1))? {
                d = dimension(c, Value::int(1))?;
            } else {
                return Err(Error::InvalidArgument("expected dimension or 1".into()).into());
            }
        } else if c.host.instance_of(&d, &quantity)? {
            d = attr::call(c, &owner, "get_quantity_dimension", vec![d])?;
        }
        slot::set_item(
            c,
            &attr::get(c, &owner, "_quantity_dimension_map")?,
            a.value(1),
            d,
        )?;
        Ok(Value::None)
    },
)
.borrow_objects();
pub fn lambda(
    op: &'static Op,
    capture: Value,
    capture_name: &'static [&'static str],
    qualname: &'static str,
) -> Value {
    callable::function(callable::Function {
        op,
        captures: Value::Shared(
            list::new(if capture_name.is_empty() {
                vec![]
            } else {
                vec![capture]
            })
            .object(),
        ),
        capture_names: capture_name,
        defaults: vec![],
        name: "<lambda>",
        qualname,
        module: MODULE,
    })
}
pub fn captured(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    slot::get_item(c, &a.value(0), &Value::int(0))
}
pub static PREDICATE: Op = Op::function(
    "_quantity_mapper_predicate",
    "sympy_bela._runtime.quantity_mapper_predicate",
    &[pos("captures", Ty::Any), pos("x", Ty::Any)],
    Ty::Any,
    |c, a| {
        Ok(Value::Bool(
            c.host.instance_of(&a.value(1), &captured(c, a)?)?,
        ))
    },
)
.borrow_objects();
pub static PREFIX_FACTOR: Op = Op::function(
    "_quantity_mapper_prefix_factor",
    "sympy_bela._runtime.quantity_mapper_prefix_factor",
    &[pos("captures", Ty::Any), pos("x", Ty::Any)],
    Ty::Any,
    |c, a| attr::get(c, &a.value(1), "scale_factor"),
)
.borrow_objects();
pub static QUANTITY_FACTOR: Op = Op::function(
    "_quantity_mapper_quantity_factor",
    "sympy_bela._runtime.quantity_mapper_quantity_factor",
    &[pos("captures", Ty::Any), pos("x", Ty::Any)],
    Ty::Any,
    |c, a| {
        attr::call(
            c,
            &captured(c, a)?,
            "get_quantity_scale_factor",
            vec![a.value(1)],
        )
    },
)
.borrow_objects();
pub static QUANTITYMAPPER_SET_QUANTITY_SCALE_FACTOR: Op = Op::method(
    "_QuantityMapper.set_quantity_scale_factor",
    "sympy.physics.units.dimensions._QuantityMapper.set_quantity_scale_factor",
    "_QuantityMapper",
    &[
        pos("self", Ty::Any),
        pos("quantity", Ty::Any),
        pos("scale_factor", Ty::Any),
    ],
    Ty::Any,
    |c, a| {
        let quantity = base::global_value(
            c,
            "sympy.physics.units",
            "Quantity",
            Value::Class("Quantity".into()),
        )?;
        let prefix = base::global_value(
            c,
            "sympy.physics.units.prefixes",
            "Prefix",
            Value::Class("Prefix".into()),
        )?;
        let mut factor = c.sympify(&a.value(2))?;
        for (cls, name, replacement, capture) in [
            (prefix, "Prefix", &PREFIX_FACTOR, Value::None),
            (quantity, "Quantity", &QUANTITY_FACTOR, a.value(0)),
        ] {
            let names: &'static [&'static str] = if name == "Prefix" {
                &["Prefix"]
            } else {
                &["Quantity"]
            };
            let predicate = lambda(
                &PREDICATE,
                cls,
                names,
                "_QuantityMapper.set_quantity_scale_factor.<locals>.<lambda>",
            );
            let replace = lambda(
                replacement,
                capture,
                if name == "Prefix" { &[] } else { &["self"] },
                "_QuantityMapper.set_quantity_scale_factor.<locals>.<lambda>",
            );
            factor = attr::call(c, &factor, "replace", vec![predicate, replace])?;
        }
        slot::set_item(
            c,
            &attr::get(c, &a.value(0), "_quantity_scale_factors")?,
            a.value(1),
            factor,
        )?;
        Ok(Value::None)
    },
)
.borrow_objects();
// Recursion through live registries crosses Rust and the host method
// dispatcher. Limit it on the native stack too: the interpreter's own
// recursion check can be too late for these deeper Rust frames.
fn recursive_query(c: &Ctx<'_>, owner: &Value, method: &str, quantity: Value) -> Result<Value> {
    bela_core::recursion::nested_n(16, || attr::call(c, owner, method, vec![quantity]))?
}

pub static QUANTITYMAPPER_GET_QUANTITY_DIMENSION: Op = Op::method(
    "_QuantityMapper.get_quantity_dimension",
    "sympy.physics.units.dimensions._QuantityMapper.get_quantity_dimension",
    "_QuantityMapper",
    &[pos("self", Ty::Any), pos("unit", Ty::Any)],
    Ty::Any,
    |c, a| {
        let quantity = base::global_value(
            c,
            "sympy.physics.units",
            "Quantity",
            Value::Class("Quantity".into()),
        )?;
        let owner = a.value(0);
        let unit = a.value(1);
        for name in ["_quantity_dimension_map", "_quantity_dimension_global"] {
            if slot::contains(c, &attr::get(c, &owner, name)?, &unit)? {
                return slot::get_item(c, &attr::get(c, &owner, name)?, &unit);
            }
        }
        let name = "_quantity_dimensional_equivalence_map_global";
        if slot::contains(c, &attr::get(c, &owner, name)?, &unit)? {
            let dep = slot::get_item(c, &attr::get(c, &owner, name)?, &unit)?;
            if c.host.instance_of(&dep, &quantity)? {
                return recursive_query(c, &owner, "get_quantity_dimension", dep);
            }
            return dimension(c, recursive_query(c, &owner, "get_dimensional_expr", dep)?);
        }
        if c.host.instance_of(&unit, &quantity)? {
            dimension(c, attr::get(c, &unit, "name")?)
        } else {
            dimension(c, Value::int(1))
        }
    },
)
.borrow_objects();
pub static QUANTITYMAPPER_GET_QUANTITY_SCALE_FACTOR: Op = Op::method(
    "_QuantityMapper.get_quantity_scale_factor",
    "sympy.physics.units.dimensions._QuantityMapper.get_quantity_scale_factor",
    "_QuantityMapper",
    &[pos("self", Ty::Any), pos("unit", Ty::Any)],
    Ty::Any,
    |c, a| {
        let owner = a.value(0);
        let unit = a.value(1);
        if let Some(scale) = super::unit_queries7::composite_scale(c, &owner, &unit)? {
            return Ok(scale);
        }
        let name = "_quantity_scale_factors";
        if slot::contains(c, &attr::get(c, &owner, name)?, &unit)? {
            return slot::get_item(c, &attr::get(c, &owner, name)?, &unit);
        }
        let name = "_quantity_scale_factors_global";
        if slot::contains(c, &attr::get(c, &owner, name)?, &unit)? {
            let pair = slot::get_item(c, &attr::get(c, &owner, name)?, &unit)?;
            let values = c.host.unpack_iterator(&pair)?;
            let mul = c.host.next_object(&values)?.ok_or_else(|| {
                Error::InvalidArgument("not enough values to unpack (expected 2, got 0)".into())
            })?;
            let other = c.host.next_object(&values)?.ok_or_else(|| {
                Error::InvalidArgument("not enough values to unpack (expected 2, got 1)".into())
            })?;
            if c.host.next_object(&values)?.is_some() {
                let suffix = c
                    .host
                    .exact_unpack_items(&pair)?
                    .map_or_else(String::new, |v| format!(", got {}", v.len()));
                return Err(Error::InvalidArgument(format!(
                    "too many values to unpack (expected 2{suffix})"
                ))
                .into());
            }
            return raw_ops::binary(
                c,
                Arith::Mul,
                &mul,
                &recursive_query(c, &owner, "get_quantity_scale_factor", other)?,
            );
        }
        Ok(Value::Expr(c.core.one()))
    },
)
.borrow_objects();
