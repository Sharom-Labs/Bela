//! Cable support mutation, correcting source iteration over labels as coordinates.
use crate::object::{attr, base, dict, iter, list, slot};
use crate::op::{Op, Ty, pos};
use crate::{Args, Arith, Ctx, Result, Value, raw_ops};
const HOME: &str = "sympy.physics.continuum_mechanics.cable";
/// Live module function with the existing scalar sympifier as native default.
fn sympify(c: &Ctx<'_>, v: Value) -> Result<Value> {
    let f = base::global_value(c, HOME, "sympify", Value::Builtin("_cable_sympify42"))?;
    if matches!(f, Value::Builtin("_cable_sympify42")) {
        c.sympify(&v)
    } else {
        base::construct(c, &f, vec![v], vec![])
    }
}
/// Source min/max over two operands; preserve live module overrides.
fn bound(c: &Ctx<'_>, name: &str, a: &Value, b: &Value) -> Result<Value> {
    let f = base::global_value(c, HOME, name, Value::Builtin("_cable_bound42"))?;
    if !matches!(f, Value::Builtin("_cable_bound42")) {
        return base::construct(c, &f, vec![a.clone(), b.clone()], vec![]);
    }
    if c.host
        .compare(if name == "max" { ">" } else { "<" }, b, a)?
    {
        Ok(b.clone())
    } else {
        Ok(a.clone())
    }
}
/// Source mapping pop, retaining native owner mutation and hosted overrides.
fn pop(c: &Ctx<'_>, v: &Value, key: Value) -> Result<Value> {
    if !c.host.exports_containers()
        && let Some(state) = dict::of(v)
    {
        return dict::pop(c, &state, &key, None);
    }
    attr::call(c, v, "pop", vec![key])
}
fn change(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let label = a.value(1);
    let new = a.value(2);
    if !slot::contains(c, &attr::get(c, &this, "_supports")?, &label)? {
        return Err(bela_core::Error::InvalidArgument(
            "No support exists with the given label".into(),
        )
        .into());
    }
    let i = attr::call(
        c,
        &attr::get(c, &this, "_support_labels")?,
        "index",
        vec![label.clone()],
    )?;
    let labels = attr::get(c, &this, "_support_labels")?;
    let i = raw_ops::binary(c, Arith::Add, &i, &Value::int(1))?;
    let i = raw_ops::remainder(c, &i, &Value::int(2))?;
    let remaining = slot::get_item(c, &labels, &i)?;
    let old = slot::get_item(c, &attr::get(c, &this, "_supports")?, &remaining)?;
    let x1 = slot::get_item(c, &old, &Value::int(0))?;
    let old = slot::get_item(c, &attr::get(c, &this, "_supports")?, &remaining)?;
    let y1 = slot::get_item(c, &old, &Value::int(1))?;
    let x = sympify(c, slot::get_item(c, &new, &Value::int(1))?)?;
    let y = sympify(c, slot::get_item(c, &new, &Value::int(2))?)?;
    // Values, not source's label keys: a load label is not a coordinate pair.
    let values = attr::call(
        c,
        &attr::get(c, &this, "_loads_position")?,
        "values",
        vec![],
    )?;
    let iterator = iter::of(c, &values)?;
    while let Some(load) = c.host.next_item(&iterator)? {
        let lx = slot::get_item(c, &load, &Value::int(0))?;
        let hi = bound(c, "max", &x, &x1)?;
        let above = c.host.compare(">=", &lx, &hi)?;
        let outside = if above {
            true
        } else {
            let lx = slot::get_item(c, &load, &Value::int(0))?;
            let lo = bound(c, "min", &x, &x1)?;
            c.host.compare("<=", &lx, &lo)?
        };
        if outside {
            return Err(bela_core::Error::InvalidArgument(
                "The change in support will throw an existing load out of range".into(),
            )
            .into());
        }
    }
    pop(c, &attr::get(c, &this, "_supports")?, label.clone())?;
    attr::call(c, &attr::get(c, &this, "_left_support")?, "clear", vec![])?;
    attr::call(c, &attr::get(c, &this, "_right_support")?, "clear", vec![])?;
    attr::call(c, &attr::get(c, &this, "_reaction_loads")?, "clear", vec![])?;
    attr::call(
        c,
        &attr::get(c, &this, "_support_labels")?,
        "remove",
        vec![label],
    )?;
    let pair = Value::Shared(list::new(vec![x.clone(), y.clone()]).object());
    let supports = attr::get(c, &this, "_supports")?;
    let key = slot::get_item(c, &new, &Value::int(0))?;
    slot::set_item(c, &supports, key, pair)?;
    let right = c.host.compare("<", &x1, &x)?;
    for (field, values) in if right {
        [
            ("_left_support", [x1.clone(), y1.clone()]),
            ("_right_support", [x.clone(), y.clone()]),
        ]
    } else {
        [
            ("_left_support", [x.clone(), y.clone()]),
            ("_right_support", [x1.clone(), y1.clone()]),
        ]
    } {
        for value in values {
            attr::call(c, &attr::get(c, &this, field)?, "append", vec![value])?;
        }
    }
    let labels = attr::get(c, &this, "_support_labels")?;
    if !c.host.exports_containers()
        && let Some(owner) = list::of(&labels)
    {
        let key = slot::get_item(c, &new, &Value::int(0))?;
        if right {
            list::append(&owner, key)?;
        } else {
            list::insert(&owner, 0, key)?;
        }
    } else {
        let method = attr::get(c, &labels, if right { "append" } else { "insert" })?;
        let key = slot::get_item(c, &new, &Value::int(0))?;
        base::construct(
            c,
            &method,
            if right {
                vec![key]
            } else {
                vec![Value::int(0), key]
            },
            vec![],
        )?;
    }
    let labels = iter::of(c, &attr::get(c, &this, "_support_labels")?)?;
    while let Some(label) = c.host.next_item(&labels)? {
        for axis in ["_x", "_y"] {
            let reactions = attr::get(c, &this, "_reaction_loads")?;
            let f = base::global_value(c, HOME, "Symbol", Value::Builtin("_cable_symbol42"))?;
            let name = raw_ops::binary(c, Arith::Add, &Value::str("R_"), &label)?;
            let name = raw_ops::binary(c, Arith::Add, &name, &Value::str(axis))?;
            let key = if matches!(f, Value::Builtin("_cable_symbol42")) {
                Value::Expr(c.core.symbol(&c.host.to_str(&name)?))
            } else {
                base::construct(c, &f, vec![name], vec![])?
            };
            slot::set_item(c, &reactions, key, Value::int(0))?;
        }
    }
    Ok(Value::None)
}
pub static CHANGE: Op = Op::method(
    "Cable.change_support",
    "sympy.physics.continuum_mechanics.cable.Cable.change_support",
    "Cable",
    &[
        pos("self", Ty::Any),
        pos("label", Ty::Any),
        pos("new_support", Ty::Any),
    ],
    Ty::Any,
    change,
)
.borrow_objects();
crate::register_ops! {CHANGE}
