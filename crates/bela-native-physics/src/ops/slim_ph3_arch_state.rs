//! Arch initialization and shape policy on the same general A7 owner as PH3.
use super::slim_ph1_protocol as protocol;
use crate::object::class::{ClassSpec, Property};
use crate::object::{attr, base, dict, set, slot};
use crate::op::{pos, varkw};
use crate::{Args, Arith, Ctx, Op, Result, Ty, Value};
fn mapping() -> Value {
    Value::Shared(dict::new(dict::Flavor::Dict).object())
}
fn at(c: &Ctx<'_>, value: &Value, index: i64) -> Result<Value> {
    slot::get_item(c, value, &Value::int(index))
}
fn call(c: &Ctx<'_>, name: &str, args: Vec<Value>) -> Result<Value> {
    protocol::call(c, "sympy", name, args)
}
fn binary(c: &Ctx<'_>, op: Arith, a: &Value, b: &Value) -> Result<Value> {
    if let Some(value) = c.host.binary_object(op.symbol(), a, b)? {
        return Ok(value);
    }
    crate::raw_ops::binary(c, op, a, b)
}
fn square(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    if c.host.exports_containers()
        && let Some(value) = c.host.binary_object("**", value, &Value::int(2))?
    {
        return Ok(value);
    }
    Ok(Value::Expr(
        c.core.pow(&c.sympify_expr(value)?, &c.core.integer(2))?,
    ))
}
fn sympify(c: &Ctx<'_>, value: Value) -> Result<Value> {
    base::call_global(c, "sympy", "sympify", vec![value], vec![], |c, a| {
        c.sympify(&a[0])
    })
}
fn pair(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    c.host.tuple_value(&Value::Tuple(vec![
        sympify(c, at(c, value, 0)?)?,
        sympify(c, at(c, value, 1)?)?,
    ]))
}
fn symbol(c: &Ctx<'_>, name: &str) -> Result<Value> {
    base::call_global(
        c,
        "sympy",
        "Symbol",
        vec![Value::str(name)],
        vec![],
        |c, _| Ok(Value::Expr(c.core.symbol(name))),
    )
}
fn xy_subs(c: &Ctx<'_>, expression: &Value, x: Value, y: Value) -> Result<Value> {
    subs(
        c,
        expression,
        vec![(symbol(c, "x")?, x), (symbol(c, "y")?, y)],
    )
}
fn not_equal(c: &Ctx<'_>, a: &Value, b: &Value) -> Result<bool> {
    if c.host.same_object(a, b) {
        return Ok(false);
    }
    c.host.truthy(&c.host.rich_compare("!=", a, b)?)
}
fn subs(c: &Ctx<'_>, expression: &Value, values: Vec<(Value, Value)>) -> Result<Value> {
    attr::call(c, expression, "subs", vec![Value::Dict(values)])
}
fn initialize(
    c: &Ctx<'_>,
    this: &Value,
    left: &Value,
    right: &Value,
    kwargs: &Value,
) -> Result<Value> {
    attr::set(c, this, "_shape_eqn", Value::None)?;
    attr::set(c, this, "_left_support", pair(c, left)?)?;
    attr::set(c, this, "_right_support", pair(c, right)?)?;
    attr::set(c, this, "_crown_x", Value::None)?;
    attr::set(c, this, "_crown_y", Value::None)?;
    for (key, field) in [("crown_x", "_crown_x"), ("crown_y", "_crown_y")] {
        // Use actual runtime/native dict objects, never portable snapshots or
        // a materialized view whose repeated export can change its identity.
        let missing = if c.host.exports_containers() {
            c.host.dictionary(vec![])?
        } else {
            mapping()
        };
        let value = attr::call(c, kwargs, "get", vec![Value::str(key), missing.clone()])?;
        if !c.host.same_object(&value, &missing) {
            attr::set(c, this, field, sympify(c, value)?)?;
        }
    }
    attr::set(c, this, "_shape_eqn", attr::get(c, this, "get_shape_eqn")?)?;
    let concentrated = mapping();
    let distributed = mapping();
    attr::set(c, this, "_conc_loads", concentrated.clone())?;
    attr::set(c, this, "_distributed_loads", distributed.clone())?;
    let loads = mapping();
    slot::set_item(c, &loads, Value::str("concentrated"), concentrated)?;
    slot::set_item(c, &loads, Value::str("distributed"), distributed)?;
    attr::set(c, this, "_loads", loads)?;
    attr::set(c, this, "_loads_applied", mapping())?;
    let supports = mapping();
    slot::set_item(c, &supports, Value::str("left"), Value::str("hinge"))?;
    slot::set_item(c, &supports, Value::str("right"), Value::str("hinge"))?;
    attr::set(c, this, "_supports", supports)?;
    attr::set(c, this, "_member", Value::None)?;
    attr::set(c, this, "_member_force", Value::None)?;
    let reactions = mapping();
    for name in ["R_A_x", "R_A_y", "R_B_x", "R_B_y"] {
        slot::set_item(c, &reactions, symbol(c, name)?, Value::int(0))?;
    }
    attr::set(c, this, "_reaction_force", reactions)?;
    for field in ["_points_disc_x", "_points_disc_y"] {
        attr::set(
            c,
            this,
            field,
            Value::Shared(set::new(c, set::Flavor::Set)?.object()),
        )?;
    }
    for field in ["_moment_x", "_moment_y", "_load_x", "_load_y"] {
        attr::set(c, this, field, mapping())?;
    }
    let integer_zero = base::call_global(
        c,
        "sympy",
        "Integer",
        vec![Value::int(0)],
        vec![],
        |c, _| Ok(Value::Expr(c.core.zero())),
    )?;
    let zero = base::call_global(
        c,
        "sympy",
        "Piecewise",
        vec![Value::Tuple(vec![integer_zero, Value::Bool(true)])],
        vec![],
        |c, _| Ok(Value::Expr(c.core.zero())),
    )?;
    for field in [
        "_moment_x_func",
        "_moment_y_func",
        "_load_x_func",
        "_load_y_func",
    ] {
        attr::set(c, this, field, zero.clone())?;
    }
    for field in ["_bending_moment", "_shear_force", "_axial_force"] {
        attr::set(c, this, field, Value::None)?;
    }
    Ok(Value::None)
}
fn shape(c: &Ctx<'_>, this: &Value) -> Result<Value> {
    let current = attr::get(c, this, "_shape_eqn")?;
    if c.truthy(&current)? {
        return Ok(current);
    }
    let x = symbol(c, "x")?;
    let y = symbol(c, "y")?;
    let constant = symbol(c, "c")?;
    let a = base::call_global(
        c,
        "sympy",
        "Symbol",
        vec![Value::str("a")],
        vec![("positive".into(), Value::Bool(false))],
        |c, _| {
            Ok(Value::Expr(c.core.symbol_with(
                "a",
                &[(bela_core::assume::Fact::Positive, false)],
            )?))
        },
    )?;
    let cx = attr::get(c, this, "_crown_x")?;
    let cy = attr::get(c, this, "_crown_y")?;
    let left = attr::get(c, this, "_left_support")?;
    let right = attr::get(c, this, "_right_support")?;
    let parabola = |factor: &Value, offset: &Value| -> Result<Value> {
        binary(
            c,
            Arith::Add,
            &binary(
                c,
                Arith::Mul,
                factor,
                &square(c, &binary(c, Arith::Sub, &x, &cx)?)?,
            )?,
            offset,
        )
    };
    if c.truthy(&cx)? && c.truthy(&cy)? {
        let eq = binary(c, Arith::Sub, &parabola(&a, &cy)?, &y)?;
        let eq1 = xy_subs(c, &eq, at(c, &left, 0)?, at(c, &left, 1)?)?;
        let solution = call(c, "solve", vec![eq1, a.clone()])?;
        let eq = parabola(&at(c, &solution, 0)?, &cy)?;
        if not_equal(
            c,
            &subs(c, &eq, vec![(x, at(c, &right, 0)?)])?,
            &at(c, &right, 1)?,
        )? {
            return Err(bela_core::Error::InvalidArgument(
                "provided coordinates of crown and supports are not consistent with parabolic arch"
                    .into(),
            )
            .into());
        }
        Ok(eq)
    } else if c.truthy(&cx)? {
        let eq = binary(c, Arith::Sub, &parabola(&a, &constant)?, &y)?;
        let mut equations = vec![];
        for support in [&left, &right] {
            equations.push(xy_subs(c, &eq, at(c, support, 0)?, at(c, support, 1)?)?);
        }
        let solution = call(
            c,
            "solve",
            vec![
                Value::Tuple(equations),
                Value::Tuple(vec![a.clone(), constant.clone()]),
            ],
        )?;
        if slot::len(c, &solution)? < 2
            || c.host
                .eq(&slot::get_item(c, &solution, &a)?, &Value::int(0))?
        {
            return Err(bela_core::Error::InvalidArgument("parabolic arch cannot be constructed with the provided coordinates, try providing crown_y".into()).into());
        }
        let eq = parabola(
            &slot::get_item(c, &solution, &a)?,
            &slot::get_item(c, &solution, &constant)?,
        )?;
        attr::set(
            c,
            this,
            "_crown_y",
            slot::get_item(c, &solution, &constant)?,
        )?;
        Ok(eq)
    } else {
        Err(bela_core::Error::Key("please provide crown_x to construct arch".into()).into())
    }
}
fn init(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    initialize(c, &a.value(0), &a.value(1), &a.value(2), &a.value(3))
}
static INIT: Op = Op::function(
    "_slim_ph3_arch_init",
    "sympy_bela._runtime._slim_ph3_arch_init",
    &[
        pos("self", Ty::Any),
        pos("left_support", Ty::Any),
        pos("right_support", Ty::Any),
        pos("kwargs", Ty::Any),
    ],
    Ty::Any,
    init,
)
.borrow_objects();
static SHAPE: Op = Op::function(
    "_slim_ph3_arch_shape",
    "sympy_bela._runtime._slim_ph3_arch_shape",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| shape(c, &a.value(0)),
)
.borrow_objects();
static CONSTRUCT: Op = Op::method(
    "Arch.__init__",
    "sympy.physics.continuum_mechanics.arch.Arch.__init__",
    "Arch",
    &[
        pos("self", Ty::Any),
        pos("left_support", Ty::Any),
        pos("right_support", Ty::Any),
        varkw("kwargs"),
    ],
    Ty::Any,
    |c, a| {
        let kwargs = if c.host.exports_containers() {
            c.host.dictionary(
                a.varkw
                    .iter()
                    .map(|(key, value)| (Value::str(key), value.clone()))
                    .collect(),
            )?
        } else {
            let kwargs = mapping();
            for (key, value) in &a.varkw {
                slot::set_item(c, &kwargs, Value::str(key), value.clone())?;
            }
            kwargs
        };
        initialize(c, &a.value(0), &a.value(1), &a.value(2), &kwargs)
    },
)
.borrow_objects();
macro_rules! field {
    ($name:literal,$field:literal) => {
        Property {
            name: $name,
            get: |c, this| attr::get(c, this, $field),
            set: None,
        }
    };
}
pub static CLASS: ClassSpec = ClassSpec {
    key: "sympy.physics.continuum_mechanics.arch.Arch",
    name: "Arch",
    module: "sympy.physics.continuum_mechanics.arch",
    methods: &[&CONSTRUCT, &super::slim_ph3_draw_policy::arch::METHOD],
    properties: &[
        Property {
            name: "get_shape_eqn",
            get: shape,
            set: None,
        },
        field!("reaction_force", "_reaction_force"),
        field!("supports", "_supports"),
        field!("left_support", "_left_support"),
        field!("right_support", "_right_support"),
        field!("get_loads", "_loads"),
    ],
};
crate::register_ops! {INIT,SHAPE}
crate::register_classes! {CLASS}
