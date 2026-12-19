//! UnitSystem's source methods over ordinary, aliased instance/class state.
//! Scaffolded with `just new-op --class`; four existing descriptors are reused.
use crate::object::{
    attr,
    base::{self, Base},
    callable,
    class::{ClassAttrs, ClassSpec, Layout, Property, Shape},
    dict, iter, set, slot,
};
use crate::op::{Lit, opt, pos};
use crate::{Arith, Ctx, Op, Result, Value, raw_ops};
use bela_core::Error;
#[allow(unused_imports)]
use bela_physics::prelude::*;
pub const MODULE: &str = "sympy.physics.units.unitsystem";

pub static CLASS: ClassSpec = ClassSpec {
    key: "sympy.physics.units.unitsystem.UnitSystem",
    name: "UnitSystem",
    module: MODULE,
    properties: &[
        Property {
            name: "dim",
            get: |c, v| {
                Ok(Value::int(
                    slot::len(c, &attr::get(c, v, "_base_units")?)? as i64
                ))
            },
            set: None,
        },
        Property {
            name: "is_consistent",
            get: |c, v| {
                attr::get(
                    c,
                    &attr::call(c, v, "get_dimension_system", vec![])?,
                    "is_consistent",
                )
            },
            set: None,
        },
        Property {
            name: "derived_units",
            get: |c, v| attr::get(c, v, "_derived_units"),
            set: None,
        },
    ],
    methods: &[
        &INIT,
        &STR,
        &REPR,
        &EXTEND,
        &GET_SYSTEM,
        &GET_DEFAULT,
        &COLLECT,
        &NON_PREFIXED,
        &super::unit_state7::DIMENSION_SYSTEM,
        &super::unit_queries7::DIMENSION,
        &super::unit_queries7::SCALE,
        &super::unit_queries7::DIMENSIONAL,
    ],
};
pub static SHAPE: Shape = Shape {
    class: &CLASS,
    mro: &[&super::quantity_mapper10::CLASS],
    layout: Layout::Dict,
};
pub fn registry_default() -> Value {
    Value::Shared(dict::new(dict::Flavor::Dict).object())
}
pub static ATTRS: ClassAttrs = ClassAttrs {
    class: &CLASS,
    attrs: &[("_unit_systems", registry_default)],
};
crate::register_classes! { CLASS, }
crate::register_shapes! { SHAPE, }
crate::register_class_attrs! { ATTRS, }
crate::register_ops! { INIT, STR, REPR, EXTEND, GET_SYSTEM, GET_DEFAULT, COLLECT, NON_PREFIXED, PREDICATE, }

pub fn global_class(c: &Ctx<'_>) -> Result<Value> {
    base::global_value(
        c,
        MODULE,
        "UnitSystem",
        Value::ClassIdentity(CLASS.identity()),
    )
}
pub fn registry(c: &Ctx<'_>) -> Result<Value> {
    attr::get(c, &global_class(c)?, "_unit_systems")
}
// Python module globals include builtins by fallback, not frozen constructors.
pub fn builtin(
    c: &Ctx<'_>,
    name: &'static str,
    args: Vec<Value>,
    native: impl FnOnce(&Ctx<'_>, Vec<Value>) -> Result<Value>,
) -> Result<Value> {
    let function = base::global_value(c, MODULE, name, Value::Builtin(name))?;
    if matches!(function, Value::Builtin(_)) {
        native(c, args)
    } else {
        c.host.call_kw_preserving(&function, args, vec![])
    }
}
pub fn tuple(c: &Ctx<'_>, value: Value) -> Result<Value> {
    builtin(c, "tuple", vec![value], |c, args| {
        c.host.tuple_value(&args[0])
    })
}
pub fn source_set(c: &Ctx<'_>, value: Value) -> Result<Value> {
    builtin(c, "set", vec![value], |c, args| {
        Ok(Value::Shared(
            set::from_iterable(c, set::Flavor::Set, &args[0])?.object(),
        ))
    })
}
pub fn text(c: &Ctx<'_>, value: Value) -> Result<Value> {
    builtin(c, "str", vec![value], |c, args| {
        Ok(Value::str(&c.host.to_str(&args[0])?))
    })
}
pub fn join(c: &Ctx<'_>, values: Value) -> Result<Value> {
    if c.host.exports_containers() {
        return attr::call(c, &Value::str(", "), "join", vec![values]);
    }
    let mut parts = Vec::new();
    for (index, value) in iter::items(c, &values)?.into_iter().enumerate() {
        let Value::Str(text) = &value else {
            return Err(Error::Type(format!(
                "sequence item {index}: expected str instance, {} found",
                c.host.type_name(&value)
            ))
            .into());
        };
        parts.push(text.to_string());
    }
    Ok(Value::str(&parts.join(", ")))
}
pub fn repr(c: &Ctx<'_>, value: Value) -> Result<Value> {
    builtin(c, "repr", vec![value], |c, args| {
        Ok(Value::str(&crate::object::repr::of(c, &args[0])?))
    })
}
pub fn one(c: &Ctx<'_>) -> Result<Value> {
    if c.host.exports_containers() {
        attr::get(c, &base::global_value(c, MODULE, "S", Value::None)?, "One")
    } else {
        Ok(Value::Expr(c.core.one()))
    }
}
/// Exact intrinsic quantities carry constructor flags in their math payload.
/// Hosted values use their actual descriptors and mutable instance state.
pub fn unit_flag(c: &Ctx<'_>, unit: &Value, name: &str) -> Result<Value> {
    if !c.host.exports_containers()
        && let Value::Expr(expression) = unit
        && bela_physics::units::is_quantity(expression)
    {
        return Ok(match name {
            "is_prefixed" => {
                let bela_core::Node::Compound(_, storage) = expression.node() else {
                    unreachable!("validated intrinsic quantity")
                };
                Value::Expr(storage[6].clone())
            }
            "is_physical_constant" => {
                Value::Bool(bela_core::order::class_name(expression) == "PhysicalConstant")
            }
            _ => unreachable!(),
        });
    }
    attr::get(c, unit, name)
}

/// Quantity's dimension/scale properties query the current default system,
/// not the receiver UnitSystem of the surrounding collector.
pub fn quantity_field(c: &Ctx<'_>, unit: &Value, name: &str) -> Result<Value> {
    if !c.host.exports_containers()
        && let Value::Expr(expression) = unit
        && bela_physics::units::is_quantity(expression)
    {
        let system = GET_DEFAULT.run(c, &crate::bind::<String>(&GET_DEFAULT, vec![], vec![])?)?;
        return attr::call(
            c,
            &system,
            if name == "dimension" {
                "get_quantity_dimension"
            } else {
                "get_quantity_scale_factor"
            },
            vec![unit.clone()],
        );
    }
    attr::get(c, unit, name)
}

pub fn dimension(c: &Ctx<'_>, name: Value) -> Result<Value> {
    base::call_global(c, MODULE, "Dimension", vec![name], vec![], |c, args| {
        Ok(Value::Expr(
            c.core.unit_dimension(&c.sympify_expr(&args[0])?, None)?,
        ))
    })
}
pub fn is(c: &Ctx<'_>, value: &Value, name: &str) -> Result<bool> {
    let module = match name {
        "Quantity" => "sympy.physics.units",
        "Application" => "sympy.core.function",
        _ => MODULE,
    };
    let cls = base::global_value(c, module, name, Value::Class(name.into()))?;
    c.host.instance_of(value, &cls)
}
pub fn math(c: &Ctx<'_>, op: &str, a: &Value, b: &Value) -> Result<Value> {
    if let Some(value) = c.host.binary_operator(op, a, b)? {
        return Ok(value);
    }
    // Dimension's intrinsic number slots operate on its name, not on a raw
    // product/power of Dimension nodes. Runtime replacements already ran above.
    let is_dimension =
        |v: &Value| matches!(v, Value::Expr(e) if bela_core::order::class_name(e) == "Dimension");
    let operation = match op {
        "+" => "add",
        "*" => "mul",
        "/" => "div",
        "**" => "pow",
        _ => unreachable!(),
    };
    if is_dimension(a) {
        return Ok(Value::Expr(c.core.unit_dimension_binary(
            operation,
            &c.sympify_expr(a)?,
            Some(&c.sympify_expr(b)?),
        )?));
    }
    if is_dimension(b) && op != "**" {
        let operation = if op == "/" { "rdiv" } else { operation };
        return Ok(Value::Expr(c.core.unit_dimension_binary(
            operation,
            &c.sympify_expr(b)?,
            Some(&c.sympify_expr(a)?),
        )?));
    }
    match op {
        "+" => return raw_ops::binary(c, Arith::Add, a, b),
        "*" => return raw_ops::binary(c, Arith::Mul, a, b),
        _ => {}
    }
    let (a, b) = (c.sympify_expr(a)?, c.sympify_expr(b)?);
    Ok(Value::Expr(match op {
        "/" => c.core.div(&a, &b)?,
        "**" => c.core.pow(&a, &b)?,
        _ => unreachable!(),
    }))
}
pub fn inplace(c: &Ctx<'_>, op: &str, a: &Value, b: &Value) -> Result<Value> {
    match c.host.inplace_operator(op, a, b)? {
        Some(v) => Ok(v),
        None => math(c, op, a, b),
    }
}
pub fn pair(c: &Ctx<'_>, value: Value) -> Result<(Value, Value)> {
    let it = c.host.unpack_iterator(&value)?;
    let a = c.host.next_object(&it)?.ok_or_else(|| {
        Error::InvalidArgument("not enough values to unpack (expected 2, got 0)".into())
    })?;
    let b = c.host.next_object(&it)?.ok_or_else(|| {
        Error::InvalidArgument("not enough values to unpack (expected 2, got 1)".into())
    })?;
    if c.host.next_object(&it)?.is_some() {
        let suffix = c
            .host
            .exact_unpack_items(&value)?
            .map_or_else(String::new, |v| format!(", got {}", v.len()));
        return Err(Error::InvalidArgument(format!(
            "too many values to unpack (expected 2{suffix})"
        ))
        .into());
    }
    Ok((a, b))
}

pub static INIT: Op = Op::method(
    "UnitSystem.__init__",
    "sympy.physics.units.unitsystem.UnitSystem.__init__",
    "UnitSystem",
    &[
        pos("self", TyAny),
        pos("base_units", TyAny),
        opt("units", TyAny, Lit::EmptyTuple),
        opt("name", TyAny, Lit::Str("")),
        opt("descr", TyAny, Lit::Str("")),
        opt("dimension_system", TyAny, Lit::None),
        opt(
            "derived_units",
            TyAny,
            Lit::SharedDict("UnitSystem.__init__.derived_units"),
        ),
    ],
    TyAny,
    |c, a| {
        let this = a.value(0);
        slot::set_item(c, &registry(c)?, a.value(3), this.clone())?;
        for (field, index) in [
            ("name", 3),
            ("descr", 4),
            ("_base_units", 1),
            ("_dimension_system", 5),
        ] {
            attr::set(c, &this, field, a.value(index))?;
        }
        // Python resolves the outer callable before evaluating its arguments;
        // set/hash/union callbacks may rebind tuple while they run.
        let constructor = base::global_value(c, MODULE, "tuple", Value::Builtin("tuple"))?;
        let base = source_set(c, a.value(1))?;
        let units = source_set(c, a.value(2))?;
        let union = if c.host.exports_containers() {
            c.host
                .binary_operator("|", &base, &units)?
                .ok_or_else(|| Error::Unsupported("set union numeric protocol".into()))?
        } else {
            let state = set::of(&base).ok_or_else(|| Error::Type("expected set".into()))?;
            set::combine(c, &state, "union", &[units])?
        };
        let units = if matches!(constructor, Value::Builtin("tuple")) {
            c.host.tuple_value(&union)?
        } else {
            c.host
                .call_kw_preserving(&constructor, vec![union], vec![])?
        };
        attr::set(c, &this, "_units", units)?;
        attr::set(c, &this, "_base_units", tuple(c, a.value(1))?)?;
        attr::set(c, &this, "_derived_units", a.value(6))?;
        base::call_super(c, &this, Base::Native(&CLASS), "__init__", vec![], vec![])?;
        Ok(Value::None)
    },
)
.borrow_objects()
.annotations(&[("derived_units", "dict[Dimension, Quantity]")])
.runtime_class(MODULE, "UnitSystem");
use crate::Ty::Any as TyAny;

pub static STR: Op = Op::method(
    "UnitSystem.__str__",
    "sympy.physics.units.unitsystem.UnitSystem.__str__",
    "UnitSystem",
    &[pos("self", TyAny)],
    TyAny,
    |c, a| {
        let name = attr::get(c, &a.value(0), "name")?;
        if c.truthy(&c.host.rich_compare("!=", &name, &Value::str(""))?)? {
            return attr::get(c, &a.value(0), "name");
        }
        let base = attr::get(c, &a.value(0), "_base_units")?;
        let it = iter::of(c, &base)?;
        let mut names = Vec::new();
        while let Some(unit) = c.host.next_object(&it)? {
            names.push(text(c, unit)?);
        }
        let joined = join(c, Value::List(names))?;
        Ok(Value::str(&format!(
            "UnitSystem(({}))",
            c.host.to_str(&joined)?
        )))
    },
)
.borrow_objects()
.runtime_class(MODULE, "UnitSystem");
pub static REPR: Op = Op::method(
    "UnitSystem.__repr__",
    "sympy.physics.units.unitsystem.UnitSystem.__repr__",
    "UnitSystem",
    &[pos("self", TyAny)],
    TyAny,
    |c, a| {
        let base = attr::get(c, &a.value(0), "_base_units")?;
        Ok(Value::str(&format!(
            "<UnitSystem: {}>",
            c.host.to_str(&repr(c, base)?)?
        )))
    },
)
.borrow_objects()
.runtime_class(MODULE, "UnitSystem");

pub static EXTEND: Op = Op::method(
    "UnitSystem.extend",
    "sympy.physics.units.unitsystem.UnitSystem.extend",
    "UnitSystem",
    &[
        pos("self", TyAny),
        pos("base", TyAny),
        opt("units", TyAny, Lit::EmptyTuple),
        opt("name", TyAny, Lit::Str("")),
        opt("description", TyAny, Lit::Str("")),
        opt("dimension_system", TyAny, Lit::None),
        opt(
            "derived_units",
            TyAny,
            Lit::SharedDict("UnitSystem.extend.derived_units"),
        ),
    ],
    TyAny,
    |c, a| {
        let this = a.value(0);
        let old = attr::get(c, &this, "_base_units")?;
        let base = raw_ops::binary(c, Arith::Add, &old, &tuple(c, a.value(1))?)?;
        let old = attr::get(c, &this, "_units")?;
        let units = raw_ops::binary(c, Arith::Add, &old, &tuple(c, a.value(2))?)?;
        let class = global_class(c)?;
        let merged = Value::Shared(dict::new(dict::Flavor::Dict).object());
        // Mapping unpacking uses keys plus subscription, not an iterable of pairs.
        for mapping in [attr::get(c, &this, "_derived_units")?, a.value(6)] {
            let unpack = || -> Result<()> {
                if c.host.unpack_mapping_into(&merged, &mapping)? {
                    return Ok(());
                }
                let direct = match &mapping {
                    Value::Dict(items) => Some(items.clone()),
                    Value::Shared(owner)
                        if owner.typed::<crate::shared_map::Mapping>().is_some() =>
                    {
                        Some(crate::shared_map::items(
                            &owner.typed::<crate::shared_map::Mapping>().unwrap(),
                        )?)
                    }
                    Value::Shared(owner)
                        if owner.typed::<crate::physics_data::Container>().is_some() =>
                    {
                        match crate::physics_data::read(
                            &owner.typed::<crate::physics_data::Container>().unwrap(),
                        )? {
                            Value::Dict(items) => Some(items),
                            _ => None,
                        }
                    }
                    _ => match c.items(&mapping)? {
                        Some(crate::Items::Mapping(items)) => Some(items),
                        _ => dict::of(&mapping)
                            .map(|state| dict::items(c, &state))
                            .transpose()?,
                    },
                };
                if let Some(items) = direct {
                    for (key, value) in items {
                        slot::set_item(c, &merged, key, value)?;
                    }
                    return Ok(());
                }
                let keys = attr::call(c, &mapping, "keys", vec![])?;
                let it = iter::of(c, &keys)?;
                while let Some(key) = c.host.next_object(&it)? {
                    let value = slot::get_item(c, &mapping, &key)?;
                    slot::set_item(c, &merged, key, value)?;
                }
                Ok(())
            };
            if let Err(error) = unpack() {
                // DICT_UPDATE normalizes AttributeError from the entire merge.
                if c.host.is_attribute_error(&error) {
                    return Err(Error::Type(format!(
                        "'{}' object is not a mapping",
                        c.host.type_name(&mapping)
                    ))
                    .into());
                }
                return Err(error);
            }
        }
        base::construct(
            c,
            &class,
            vec![base, units, a.value(3), a.value(4), a.value(5), merged],
            vec![],
        )
    },
)
.borrow_objects()
.annotations(&[("derived_units", "dict[Dimension, Quantity]")])
.runtime_class(MODULE, "UnitSystem");

pub static GET_SYSTEM: Op = Op::method(
    "UnitSystem.get_unit_system",
    "sympy.physics.units.unitsystem.UnitSystem.get_unit_system",
    "UnitSystem",
    &[pos("unit_system", TyAny)],
    TyAny,
    |c, a| {
        let input = a.value(0);
        if c.host.instance_of(&input, &global_class(c)?)? {
            return Ok(input);
        }
        if !slot::contains(c, &registry(c)?, &input)? {
            let names = builtin(c, "sorted", vec![registry(c)?], |c, args| {
                crate::object::sort::sorted(c, &args[0], None, None)
            })?;
            let names = join(c, names)?;
            return Err(Error::InvalidArgument(format!(
                "Unit system is not supported. Currentlysupported unit systems are {}",
                c.host.to_str(&names)?
            ))
            .into());
        }
        slot::get_item(c, &registry(c)?, &input)
    },
)
.staticmethod()
.borrow_objects()
.runtime_class(MODULE, "UnitSystem");
pub static GET_DEFAULT: Op = Op::method(
    "UnitSystem.get_default_unit_system",
    "sympy.physics.units.unitsystem.UnitSystem.get_default_unit_system",
    "UnitSystem",
    &[],
    TyAny,
    |c, _| slot::get_item(c, &registry(c)?, &Value::str("SI")),
)
.staticmethod()
.borrow_objects()
.runtime_class(MODULE, "UnitSystem");

pub fn get_quantity(c: &Ctx<'_>, this: &Value, unit: &Value, scale: bool) -> Result<Value> {
    // A live quantity registry can refer back to this method through Python
    // dispatch. Limit the native stack independently of CPython's recursion budget.
    bela_core::recursion::nested(|| get_quantity_inner(c, this, unit, scale))?
}

fn get_quantity_inner(c: &Ctx<'_>, this: &Value, unit: &Value, scale: bool) -> Result<Value> {
    let ds = attr::call(c, this, "get_dimension_system", vec![])?;
    let map = attr::get(
        c,
        &ds,
        if scale {
            "_quantity_scale_factors"
        } else {
            "_quantity_dimension_map"
        },
    )?;
    if let Some(value) = super::unit_queries7::lookup(c, &map, unit)? {
        return Ok(value);
    }
    base::call_super(
        c,
        this,
        Base::Native(&CLASS),
        if scale {
            "get_quantity_scale_factor"
        } else {
            "get_quantity_dimension"
        },
        vec![unit.clone()],
        vec![],
    )
}
pub fn dimensional(c: &Ctx<'_>, this: &Value, expr: &Value) -> Result<Value> {
    if is(c, expr, "Mul")? {
        let mut factors = Vec::new();
        for arg in iter::items(c, &attr::get(c, expr, "args")?)? {
            factors.push(attr::call(c, this, "get_dimensional_expr", vec![arg])?);
        }
        return base::call_global(c, MODULE, "Mul", factors, vec![], |c, args| {
            let values = args
                .iter()
                .map(|v| c.sympify_expr(v))
                .collect::<Result<Vec<_>>>()?;
            Ok(Value::Expr(c.core.mul(values)?))
        });
    }
    if is(c, expr, "Pow")? {
        let dim = attr::call(
            c,
            this,
            "get_dimensional_expr",
            vec![attr::get(c, expr, "base")?],
        )?;
        return math(c, "**", &dim, &attr::get(c, expr, "exp")?);
    }
    if is(c, expr, "Add")? {
        return attr::call(
            c,
            this,
            "get_dimensional_expr",
            vec![slot::get_item(
                c,
                &attr::get(c, expr, "args")?,
                &Value::int(0),
            )?],
        );
    }
    if is(c, expr, "Derivative")? {
        let mut dim = attr::call(
            c,
            this,
            "get_dimensional_expr",
            vec![attr::get(c, expr, "expr")?],
        )?;
        let it = iter::of(c, &attr::get(c, expr, "variable_count")?)?;
        while let Some(value) = c.host.next_object(&it)? {
            let (independent, count) = pair(c, value)?;
            let dimension = attr::call(c, this, "get_dimensional_expr", vec![independent])?;
            dim = inplace(c, "/", &dim, &math(c, "**", &dimension, &count)?)?;
        }
        return Ok(dim);
    }
    if is(c, expr, "Function")? {
        let mut args = Vec::new();
        for arg in iter::items(c, &attr::get(c, expr, "args")?)? {
            args.push(attr::call(c, this, "get_dimensional_expr", vec![arg])?);
        }
        let mut all = true;
        for arg in &args {
            if !c.truthy(&c.host.rich_compare("==", arg, &Value::int(1))?)? {
                all = false;
                break;
            }
        }
        if all {
            return one(c);
        }
        return c
            .host
            .call_kw_preserving(&attr::get(c, expr, "func")?, args, vec![]);
    }
    if is(c, expr, "Quantity")? {
        return attr::get(
            c,
            &attr::call(c, this, "get_quantity_dimension", vec![expr.clone()])?,
            "name",
        );
    }
    one(c)
}
pub fn collect(c: &Ctx<'_>, this: &Value, expr: &Value) -> Result<Value> {
    if is(c, expr, "Quantity")? {
        return Ok(Value::Tuple(vec![
            quantity_field(c, expr, "scale_factor")?,
            quantity_field(c, expr, "dimension")?,
        ]));
    }
    if is(c, expr, "Mul")? {
        let mut factor = Value::int(1);
        let mut dim = dimension(c, Value::int(1))?;
        let it = iter::of(c, &attr::get(c, expr, "args")?)?;
        while let Some(arg) = c.host.next_object(&it)? {
            let (f, d) = pair(
                c,
                attr::call(c, this, "_collect_factor_and_dimension", vec![arg])?,
            )?;
            factor = inplace(c, "*", &factor, &f)?;
            dim = inplace(c, "*", &dim, &d)?;
        }
        return Ok(Value::Tuple(vec![factor, dim]));
    }
    if is(c, expr, "Pow")? {
        let (factor, dim) = pair(
            c,
            attr::call(
                c,
                this,
                "_collect_factor_and_dimension",
                vec![attr::get(c, expr, "base")?],
            )?,
        )?;
        let (ef, mut ed) = pair(
            c,
            attr::call(
                c,
                this,
                "_collect_factor_and_dimension",
                vec![attr::get(c, expr, "exp")?],
            )?,
        )?;
        let ds = attr::call(c, this, "get_dimension_system", vec![])?;
        if c.truthy(&attr::call(c, &ds, "is_dimensionless", vec![ed.clone()])?)? {
            ed = Value::int(1);
        }
        return Ok(Value::Tuple(vec![
            math(c, "**", &factor, &ef)?,
            math(c, "**", &dim, &math(c, "*", &ef, &ed)?)?,
        ]));
    }
    if is(c, expr, "Add")? {
        let args = attr::get(c, expr, "args")?;
        let (mut factor, dim) = pair(
            c,
            attr::call(
                c,
                this,
                "_collect_factor_and_dimension",
                vec![slot::get_item(c, &args, &Value::int(0))?],
            )?,
        )?;
        let tail = Value::Slice(std::sync::Arc::new(crate::slice::Slice {
            start: Value::int(1),
            stop: Value::None,
            step: Value::None,
            original: None,
        }));
        let it = iter::of(c, &slot::get_item(c, &args, &tail)?)?;
        while let Some(addend) = c.host.next_object(&it)? {
            let (f, d) = pair(
                c,
                attr::call(
                    c,
                    this,
                    "_collect_factor_and_dimension",
                    vec![addend.clone()],
                )?,
            )?;
            let ds = attr::call(c, this, "get_dimension_system", vec![])?;
            if !c.truthy(&attr::call(
                c,
                &ds,
                "equivalent_dims",
                vec![dim.clone(), d.clone()],
            )?)? {
                return Err(Error::InvalidArgument(format!(
                    "Dimension of \"{}\" is {}, but it should be {}",
                    c.host.format_object(&addend)?,
                    c.host.format_object(&d)?,
                    c.host.format_object(&dim)?
                ))
                .into());
            }
            factor = inplace(c, "+", &factor, &f)?;
        }
        return Ok(Value::Tuple(vec![factor, dim]));
    }
    if is(c, expr, "Derivative")? {
        let (mut factor, mut dim) = pair(
            c,
            attr::call(
                c,
                this,
                "_collect_factor_and_dimension",
                vec![slot::get_item(
                    c,
                    &attr::get(c, expr, "args")?,
                    &Value::int(0),
                )?],
            )?,
        )?;
        let it = iter::of(c, &attr::get(c, expr, "variable_count")?)?;
        while let Some(value) = c.host.next_object(&it)? {
            let (independent, count) = pair(c, value)?;
            let (f, d) = pair(
                c,
                attr::call(c, this, "_collect_factor_and_dimension", vec![independent])?,
            )?;
            factor = inplace(c, "/", &factor, &math(c, "**", &f, &count)?)?;
            dim = inplace(c, "/", &dim, &math(c, "**", &d, &count)?)?;
        }
        return Ok(Value::Tuple(vec![factor, dim]));
    }
    // Preserve the already-adopted #30133 correction: all Applications,
    // including Min/Max, return one validated factor/dimension pair.
    let intrinsic_application = !c.host.exports_containers()
        && matches!(expr, Value::Expr(e) if matches!(e.node(), bela_core::Node::Func(..) | bela_core::Node::Apply(..)));
    if intrinsic_application || is(c, expr, "Application")? {
        let mut fds = Vec::new();
        for arg in iter::items(c, &attr::get(c, expr, "args")?)? {
            fds.push(attr::call(
                c,
                this,
                "_collect_factor_and_dimension",
                vec![arg],
            )?);
        }
        let mut dims = Vec::new();
        for fd in &fds {
            let ds = attr::call(c, this, "get_dimension_system", vec![])?;
            let d = slot::get_item(c, fd, &Value::int(1))?;
            dims.push(
                if c.truthy(&attr::call(c, &ds, "is_dimensionless", vec![d.clone()])?)? {
                    dimension(c, Value::int(1))?
                } else {
                    d
                },
            );
        }
        let dim = if let Some(first) = dims.first() {
            first.clone()
        } else {
            dimension(c, Value::int(1))?
        };
        for other in dims.iter().skip(1) {
            let ds = attr::call(c, this, "get_dimension_system", vec![])?;
            if !c.truthy(&attr::call(
                c,
                &ds,
                "equivalent_dims",
                vec![dim.clone(), other.clone()],
            )?)? {
                return Err(Error::InvalidArgument(format!(
                    "Dimension of \"{}\" is {}, but it should be {}",
                    c.host.format_object(expr)?,
                    c.host.format_object(other)?,
                    c.host.format_object(&dim)?
                ))
                .into());
            }
        }
        let func = attr::get(c, expr, "func")?;
        let factors = fds
            .iter()
            .map(|fd| slot::get_item(c, fd, &Value::int(0)))
            .collect::<Result<Vec<_>>>()?;
        return Ok(Value::Tuple(vec![
            c.host.call_kw_preserving(&func, factors, vec![])?,
            dim,
        ]));
    }
    if is(c, expr, "Dimension")? {
        return Ok(Value::Tuple(vec![one(c)?, expr.clone()]));
    }
    Ok(Value::Tuple(vec![
        expr.clone(),
        dimension(c, Value::int(1))?,
    ]))
}
pub static COLLECT: Op = Op::method(
    "UnitSystem._collect_factor_and_dimension",
    "sympy.physics.units.unitsystem.UnitSystem._collect_factor_and_dimension",
    "UnitSystem",
    &[pos("self", TyAny), pos("expr", TyAny)],
    TyAny,
    |c, a| collect(c, &a.value(0), &a.value(1)),
)
.borrow_objects()
.runtime_class(MODULE, "UnitSystem");
pub static NON_PREFIXED: Op = Op::method(
    "UnitSystem.get_units_non_prefixed",
    "sympy.physics.units.unitsystem.UnitSystem.get_units_non_prefixed",
    "UnitSystem",
    &[pos("self", TyAny)],
    TyAny,
    |c, a| {
        if c.host.exports_containers() {
            // Resolve the outer call before the inner call, exactly as source does.
            let set = base::global_value(c, MODULE, "set", Value::Builtin("set"))?;
            let filter = base::global_value(c, MODULE, "filter", Value::Builtin("filter"))?;
            let predicate = callable::function(callable::Function {
                op: &PREDICATE,
                captures: Value::Tuple(vec![]),
                capture_names: &[],
                defaults: vec![],
                name: "<lambda>",
                qualname: "UnitSystem.get_units_non_prefixed.<locals>.<lambda>",
                module: MODULE,
            });
            let units = attr::get(c, &a.value(0), "_units")?;
            let filtered = c
                .host
                .call_kw_preserving(&filter, vec![predicate, units], vec![])?;
            return c.host.call_kw_preserving(&set, vec![filtered], vec![]);
        }
        // Standalone builtins consume the predicate and hash each accepted unit immediately.
        let units = attr::get(c, &a.value(0), "_units")?;
        let it = iter::of(c, &units)?;
        let out = set::new(c, set::Flavor::Set)?;
        while let Some(unit) = c.host.next_object(&it)? {
            if !c.truthy(&unit_flag(c, &unit, "is_prefixed")?)?
                && !c.truthy(&unit_flag(c, &unit, "is_physical_constant")?)?
            {
                set::add(c, &out, unit)?;
            }
        }
        Ok(Value::Shared(out.object()))
    },
)
.borrow_objects()
.annotations(&[("return", "set[Quantity]")])
.runtime_class(MODULE, "UnitSystem");

pub static PREDICATE: Op = Op::function(
    "_unit_system10_nonprefixed_predicate",
    "sympy.physics.units.unitsystem.UnitSystem.get_units_non_prefixed.<locals>.<lambda>",
    &[pos("captures", TyAny), pos("u", TyAny)],
    TyAny,
    |c, a| {
        Ok(Value::Bool(
            !c.truthy(&unit_flag(c, &a.value(1), "is_prefixed")?)?
                && !c.truthy(&unit_flag(c, &a.value(1), "is_physical_constant")?)?,
        ))
    },
)
.borrow_objects()
.runtime_class(MODULE, "UnitSystem");
