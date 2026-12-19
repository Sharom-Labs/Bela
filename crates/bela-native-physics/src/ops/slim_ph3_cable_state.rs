//! Cable initialization and plot argument policy on the general A7 owner.
use crate::object::class::{ClassSpec, Property};
use crate::object::{attr, base, dict, iter, list, slot};
use crate::op::pos;
use crate::{Args, Ctx, Op, Result, Ty, Value};
fn array(items: Vec<Value>) -> Value {
    Value::Shared(list::new(items).object())
}
fn mapping() -> Value {
    Value::Shared(dict::new(dict::Flavor::Dict).object())
}
fn at(c: &Ctx<'_>, value: &Value, index: i64) -> Result<Value> {
    slot::get_item(c, value, &Value::int(index))
}
fn sympify(c: &Ctx<'_>, value: Value) -> Result<Value> {
    crate::object::base::call_global(c, "sympy", "sympify", vec![value], vec![], |c, args| {
        c.sympify(&args[0])
    })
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
fn initialize(c: &Ctx<'_>, this: &Value, s1: &Value, s2: &Value) -> Result<Value> {
    let left = array(vec![]);
    let right = array(vec![]);
    let supports = mapping();
    let labels = array(vec![]);
    let loads = mapping();
    slot::set_item(c, &loads, Value::str("distributed"), mapping())?;
    slot::set_item(c, &loads, Value::str("point_load"), mapping())?;
    for (name, value) in [
        ("_left_support", left.clone()),
        ("_right_support", right.clone()),
        ("_supports", supports.clone()),
        ("_support_labels", labels.clone()),
        ("_loads", loads),
        ("_loads_position", mapping()),
        ("_length", Value::int(0)),
        ("_reaction_loads", mapping()),
        ("_tension", mapping()),
    ] {
        attr::set(c, this, name, value)?;
    }
    for name in ["_lowest_x_global", "_lowest_y_global"] {
        attr::set(
            c,
            this,
            name,
            base::call_global(
                c,
                "sympy",
                "Integer",
                vec![Value::int(0)],
                vec![],
                |c, _| Ok(Value::Expr(c.core.zero())),
            )?,
        )?;
    }
    attr::set(c, this, "_cable_eqn", Value::None)?;
    attr::set(c, this, "_tension_func", Value::None)?;
    if c.host.eq(&at(c, s1, 0)?, &at(c, s2, 0)?)? {
        return Err(bela_core::Error::InvalidArgument(
            "Supports can not have the same label".into(),
        )
        .into());
    } else if c.host.eq(&at(c, s1, 1)?, &at(c, s2, 1)?)? {
        return Err(bela_core::Error::InvalidArgument(
            "Supports can not be at the same location".into(),
        )
        .into());
    }
    let x1 = sympify(c, at(c, s1, 1)?)?;
    let y1 = sympify(c, at(c, s1, 2)?)?;
    slot::set_item(
        c,
        &supports,
        at(c, s1, 0)?,
        array(vec![x1.clone(), y1.clone()]),
    )?;
    let x2 = sympify(c, at(c, s2, 1)?)?;
    let y2 = sympify(c, at(c, s2, 2)?)?;
    slot::set_item(
        c,
        &supports,
        at(c, s2, 0)?,
        array(vec![x2.clone(), y2.clone()]),
    )?;
    let (a, b) = if c.host.compare("<", &at(c, s1, 1)?, &at(c, s2, 1)?)? {
        ((x1, y1, s1), (x2, y2, s2))
    } else {
        ((x2, y2, s2), (x1, y1, s1))
    };
    attr::call(c, &left, "append", vec![a.0])?;
    attr::call(c, &left, "append", vec![a.1])?;
    attr::call(c, &right, "append", vec![b.0])?;
    attr::call(c, &right, "append", vec![b.1])?;
    attr::call(c, &labels, "append", vec![at(c, a.2, 0)?])?;
    attr::call(c, &labels, "append", vec![at(c, b.2, 0)?])?;
    let reactions = attr::get(c, this, "_reaction_loads")?;
    let iterator = iter::of(c, &attr::get(c, this, "_support_labels")?)?;
    while let Some(label) = c.host.next_slot_object(&iterator)? {
        let label = c.host.to_str(&label)?;
        for axis in ["x", "y"] {
            let symbol = symbol(c, &format!("R_{label}_{axis}"))?;
            slot::set_item(c, &reactions, symbol, Value::int(0))?;
        }
    }
    Ok(Value::None)
}
fn init(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    initialize(c, &a.value(0), &a.value(1), &a.value(2))
}
static INIT: Op = Op::function(
    "_slim_ph3_cable_init",
    "sympy_bela._runtime._slim_ph3_cable_init",
    &[
        pos("self", Ty::Any),
        pos("support_1", Ty::Any),
        pos("support_2", Ty::Any),
    ],
    Ty::Any,
    init,
)
.borrow_objects();
static CONSTRUCT: Op = Op::method(
    "Cable.__init__",
    "sympy.physics.continuum_mechanics.cable.Cable.__init__",
    "Cable",
    &[
        pos("self", Ty::Any),
        pos("support_1", Ty::Any),
        pos("support_2", Ty::Any),
    ],
    Ty::Any,
    init,
)
.borrow_objects();
static PLOT_PLAN: Op = Op::function(
    "_slim_ph3_cable_plot_tension_plan",
    "sympy_bela._runtime._slim_ph3_cable_plot_tension_plan",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| {
        let this = a.value(0);
        let point = slot::len(c, &attr::get(c, &this, "_loads_position")?)? != 0;
        let (variable, expression) = if point {
            (symbol(c, "x")?, attr::get(c, &this, "_tension_func")?)
        } else {
            (
                symbol(c, "X")?,
                slot::get_item(
                    c,
                    &attr::get(c, &this, "_tension")?,
                    &Value::str("distributed"),
                )?,
            )
        };
        Ok(Value::Tuple(vec![
            expression,
            Value::Tuple(vec![
                variable,
                at(c, &attr::get(c, &this, "_left_support")?, 0)?,
                at(c, &attr::get(c, &this, "_right_support")?, 0)?,
            ]),
        ]))
    },
)
.borrow_objects();
macro_rules! field {
    ($name:literal, $field:literal) => {
        Property {
            name: $name,
            get: |c, this| attr::get(c, this, $field),
            set: None,
        }
    };
}
pub static CLASS: ClassSpec = ClassSpec {
    key: "sympy.physics.continuum_mechanics.cable.Cable",
    name: "Cable",
    module: "sympy.physics.continuum_mechanics.cable",
    methods: &[&super::slim_ph3_draw_policy::cable::METHOD, &CONSTRUCT],
    properties: &[
        field!("supports", "_supports"),
        field!("left_support", "_left_support"),
        field!("right_support", "_right_support"),
        field!("loads", "_loads"),
        field!("loads_position", "_loads_position"),
        field!("length", "_length"),
        field!("reaction_loads", "_reaction_loads"),
        field!("tension", "_tension"),
    ],
};
crate::register_ops! { INIT, PLOT_PLAN }
crate::register_classes! { CLASS }
