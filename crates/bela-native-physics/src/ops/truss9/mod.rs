//! Shared-table operations of `sympy.physics.continuum_mechanics.truss` and related.
//!
//! Scaffolded by `just new-op`; registered by `register_ops!` below.

#![allow(clippy::unnecessary_wraps)]
use bela_matrix::prelude::FunctionsContext as _;
#[allow(unused_imports)]
use bela_matrix::prelude::*;

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::op::{Op, Ty, pos, varargs};
use crate::value::Value;
use bela_core::Error;

use crate::object::class::{ClassSpec, Property};
use crate::object::{attr, dict, iter, list, slot};
fn li(v: Vec<Value>) -> Value {
    Value::Shared(list::new(v).object())
}
fn di() -> Value {
    Value::Shared(dict::new(dict::Flavor::Dict).object())
}
fn at(c: &Ctx<'_>, v: &Value, n: i64) -> Result<Value> {
    slot::get_item(c, v, &Value::int(n))
}
fn field(c: &Ctx<'_>, t: &Value, n: &str) -> Result<Value> {
    attr::get(c, t, n)
}
fn get(c: &Ctx<'_>, t: &Value, n: &str, k: &Value) -> Result<Value> {
    slot::get_item(c, &field(c, t, n)?, k)
}
fn has(c: &Ctx<'_>, t: &Value, n: &str, k: &Value) -> Result<bool> {
    slot::contains(c, &field(c, t, n)?, k)
}
fn put(c: &Ctx<'_>, t: &Value, n: &str, k: Value, v: Value) -> Result<()> {
    slot::set_item(c, &field(c, t, n)?, k, v)
}
fn meth(c: &Ctx<'_>, t: &Value, n: &str, m: &str, a: Vec<Value>) -> Result<Value> {
    attr::call(c, &field(c, t, n)?, m, a)
}
fn eq(c: &Ctx<'_>, a: &Value, b: &Value) -> Result<bool> {
    c.host.eq(a, b)
}
fn bad(s: &str) -> crate::NativeError {
    Error::InvalidArgument(s.into()).into()
}
fn reaction(c: &Ctx<'_>, l: &Value, axis: &str) -> Result<Value> {
    Ok(Value::Expr(c.core.symbol(&format!(
        "R_{}_{}",
        c.host.to_str(l)?,
        axis
    ))))
}
fn sub(c: &Ctx<'_>, x: &Value, y: &Value) -> Result<Value> {
    crate::ops::polys::elements::operators::binary(
        c,
        crate::ops::polys::elements::operators::Arith::Sub,
        x,
        y,
    )
}

/// `__init__(self)`
pub static TRUSS_INIT: Op = Op::method(
    "Truss.__init__",
    "sympy.physics.continuum_mechanics.truss.Truss.__init__",
    "Truss",
    &[pos("self", Ty::Any)],
    Ty::Any,
    truss_init,
)
.borrow_objects();

fn truss_init(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    for n in [
        "_nodes",
        "_members",
        "_loads",
        "_supports",
        "_node_labels",
        "_node_positions",
        "_node_position_x",
        "_node_position_y",
        "_nodes_occupied",
        "_member_lengths",
        "_reaction_loads",
        "_internal_forces",
        "_node_coordinates",
    ] {
        let v = if matches!(
            n,
            "_nodes" | "_node_labels" | "_node_positions" | "_node_position_x" | "_node_position_y"
        ) {
            li(vec![])
        } else {
            di()
        };
        attr::set(c, &a.value(0), n, v)?;
    }
    Ok(Value::None)
}

/// `add_member(self, *args)`
pub static TRUSS_ADD_MEMBER: Op = Op::method(
    "Truss.add_member",
    "sympy.physics.continuum_mechanics.truss.Truss.add_member",
    "Truss",
    &[pos("self", Ty::Any), varargs("args", Ty::Any)],
    Ty::Any,
    truss_add_member,
)
.borrow_objects();

fn truss_add_member(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let t = a.value(0);
    for i in &a.varargs {
        let label = at(c, i, 0)?;
        let start = at(c, i, 1)?;
        let end = at(c, i, 2)?;
        if !has(c, &t, "_node_coordinates", &start)?
            || !has(c, &t, "_node_coordinates", &end)?
            || eq(c, &start, &end)?
        {
            return Err(bad(
                "The start and end points of the member must be unique nodes",
            ));
        }
        if has(c, &t, "_members", &label)? {
            return Err(bad(
                "A member with the same label already exists for the truss",
            ));
        }
        if c.truthy(&meth(
            c,
            &t,
            "_nodes_occupied",
            "get",
            vec![Value::Tuple(vec![start.clone(), end.clone()])],
        )?)? {
            return Err(bad("A member already exists between the two nodes"));
        }
        put(
            c,
            &t,
            "_members",
            label.clone(),
            li(vec![start.clone(), end.clone()]),
        )?;
        let dx = sub(
            c,
            &at(c, &get(c, &t, "_node_coordinates", &end)?, 0)?,
            &at(c, &get(c, &t, "_node_coordinates", &start)?, 0)?,
        )?;
        let dx = math(c, "**", &dx, &Value::int(2))?;
        let dy = sub(
            c,
            &at(c, &get(c, &t, "_node_coordinates", &end)?, 1)?,
            &at(c, &get(c, &t, "_node_coordinates", &start)?, 1)?,
        )?;
        let dy = math(c, "**", &dy, &Value::int(2))?;
        let square = math(c, "+", &dx, &dy)?;
        let length = c.core.sqrt(&c.sympify_expr(&square)?)?;
        put(c, &t, "_member_lengths", label.clone(), Value::Expr(length))?;
        put(
            c,
            &t,
            "_nodes_occupied",
            Value::Tuple(vec![start.clone(), end.clone()]),
            Value::Bool(true),
        )?;
        put(
            c,
            &t,
            "_nodes_occupied",
            Value::Tuple(vec![end, start]),
            Value::Bool(true),
        )?;
        put(c, &t, "_internal_forces", label, Value::int(0))?;
    }
    Ok(Value::None)
}

/// `add_node(self, *args)`
pub static TRUSS_ADD_NODE: Op = Op::method(
    "Truss.add_node",
    "sympy.physics.continuum_mechanics.truss.Truss.add_node",
    "Truss",
    &[pos("self", Ty::Any), varargs("args", Ty::Any)],
    Ty::Any,
    truss_add_node,
)
.borrow_objects();

fn truss_add_node(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let t = a.value(0);
    for i in &a.varargs {
        let label = at(c, i, 0)?;
        let x = c.sympify(&at(c, i, 1)?)?;
        let y = c.sympify(&at(c, i, 2)?)?;
        if has(c, &t, "_node_coordinates", &label)? {
            return Err(bad("Node needs to have a unique label"));
        }
        if slot::contains(
            c,
            &meth(c, &t, "_node_coordinates", "values", vec![])?,
            &li(vec![x.clone(), y.clone()]),
        )? {
            return Err(bad("A node already exists at the given position"));
        }
        meth(
            c,
            &t,
            "_nodes",
            "append",
            vec![Value::Tuple(vec![label.clone(), x.clone(), y.clone()])],
        )?;
        meth(c, &t, "_node_labels", "append", vec![label.clone()])?;
        meth(
            c,
            &t,
            "_node_positions",
            "append",
            vec![Value::Tuple(vec![x.clone(), y.clone()])],
        )?;
        meth(c, &t, "_node_position_x", "append", vec![x.clone()])?;
        meth(c, &t, "_node_position_y", "append", vec![y.clone()])?;
        put(c, &t, "_node_coordinates", label, li(vec![x, y]))?;
    }
    Ok(Value::None)
}

/// `apply_load(self, *args)`
pub static TRUSS_APPLY_LOAD: Op = Op::method(
    "Truss.apply_load",
    "sympy.physics.continuum_mechanics.truss.Truss.apply_load",
    "Truss",
    &[pos("self", Ty::Any), varargs("args", Ty::Any)],
    Ty::Any,
    truss_apply_load,
)
.borrow_objects();

fn truss_apply_load(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let t = a.value(0);
    for i in &a.varargs {
        let loc = at(c, i, 0)?;
        let mag = at(c, i, 1)?;
        let dir = at(c, i, 2)?;
        let mag = c.sympify(&mag)?;
        let dir = c.sympify(&dir)?;
        if !has(c, &t, "_node_coordinates", &loc)? {
            return Err(bad("Load must be applied at a known node"));
        }
        let load = li(vec![mag, dir]);
        if has(c, &t, "_loads", &loc)? {
            attr::call(c, &get(c, &t, "_loads", &loc)?, "append", vec![load])?;
        } else {
            put(c, &t, "_loads", loc, li(vec![load]))?;
        }
    }
    Ok(Value::None)
}

/// `apply_support(self, *args)`
pub static TRUSS_APPLY_SUPPORT: Op = Op::method(
    "Truss.apply_support",
    "sympy.physics.continuum_mechanics.truss.Truss.apply_support",
    "Truss",
    &[pos("self", Ty::Any), varargs("args", Ty::Any)],
    Ty::Any,
    truss_apply_support,
)
.borrow_objects();

fn truss_apply_support(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let t = a.value(0);
    for i in &a.varargs {
        let loc = at(c, i, 0)?;
        let ty = at(c, i, 1)?;
        if !has(c, &t, "_node_coordinates", &loc)? {
            return Err(bad("Support must be added on a known node"));
        }
        if !has(c, &t, "_supports", &loc)? {
            if eq(c, &ty, &Value::str("pinned"))? {
                attr::call(
                    c,
                    &t,
                    "apply_load",
                    vec![Value::Tuple(vec![
                        loc.clone(),
                        reaction(c, &loc, "x")?,
                        Value::int(0),
                    ])],
                )?;
                attr::call(
                    c,
                    &t,
                    "apply_load",
                    vec![Value::Tuple(vec![
                        loc.clone(),
                        reaction(c, &loc, "y")?,
                        Value::int(90),
                    ])],
                )?;
            } else if eq(c, &ty, &Value::str("roller"))? {
                attr::call(
                    c,
                    &t,
                    "apply_load",
                    vec![Value::Tuple(vec![
                        loc.clone(),
                        reaction(c, &loc, "y")?,
                        Value::int(90),
                    ])],
                )?;
            }
        } else if eq(c, &get(c, &t, "_supports", &loc)?, &Value::str("pinned"))? {
            if eq(c, &ty, &Value::str("roller"))? {
                attr::call(
                    c,
                    &t,
                    "remove_load",
                    vec![Value::Tuple(vec![
                        loc.clone(),
                        reaction(c, &loc, "x")?,
                        Value::int(0),
                    ])],
                )?;
            }
        } else if eq(c, &get(c, &t, "_supports", &loc)?, &Value::str("roller"))?
            && eq(c, &ty, &Value::str("pinned"))?
        {
            attr::call(
                c,
                &t,
                "apply_load",
                vec![Value::Tuple(vec![
                    loc.clone(),
                    reaction(c, &loc, "x")?,
                    Value::int(0),
                ])],
            )?;
        }
        put(c, &t, "_supports", loc, ty)?;
    }
    Ok(Value::None)
}

/// `change_member_label(self, *args)`
pub static TRUSS_CHANGE_MEMBER_LABEL: Op = Op::method(
    "Truss.change_member_label",
    "sympy.physics.continuum_mechanics.truss.Truss.change_member_label",
    "Truss",
    &[pos("self", Ty::Any), varargs("args", Ty::Any)],
    Ty::Any,
    truss_change_member_label,
)
.borrow_objects();

fn truss_change_member_label(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let t = a.value(0);
    for i in &a.varargs {
        let label = at(c, i, 0)?;
        let new_label = at(c, i, 1)?;
        if !has(c, &t, "_members", &label)? {
            return Err(bad("No such member exists for the Truss"));
        }
        let it = iter::of(c, &field(c, &t, "_members")?)?;
        let mut items = vec![];
        while let Some(x) = c.host.next_object(&it)? {
            items.push(x);
        }
        let copy = attr::call(c, &li(items), "copy", vec![])?;
        let it = iter::of(c, &copy)?;
        while let Some(member) = c.host.next_object(&it)? {
            if eq(c, &member, &label)? {
                put(
                    c,
                    &t,
                    "_members",
                    new_label.clone(),
                    li(vec![
                        at(c, &get(c, &t, "_members", &member)?, 0)?,
                        at(c, &get(c, &t, "_members", &member)?, 1)?,
                    ]),
                )?;
                meth(c, &t, "_members", "pop", vec![label.clone()])?;
                put(
                    c,
                    &t,
                    "_member_lengths",
                    new_label.clone(),
                    get(c, &t, "_member_lengths", &label)?,
                )?;
                meth(c, &t, "_member_lengths", "pop", vec![label.clone()])?;
                put(
                    c,
                    &t,
                    "_internal_forces",
                    new_label.clone(),
                    get(c, &t, "_internal_forces", &label)?,
                )?;
                meth(c, &t, "_internal_forces", "pop", vec![label.clone()])?;
            }
        }
    }
    Ok(Value::None)
}

/// `change_node_label(self, *args)`
pub static TRUSS_CHANGE_NODE_LABEL: Op = Op::method(
    "Truss.change_node_label",
    "sympy.physics.continuum_mechanics.truss.Truss.change_node_label",
    "Truss",
    &[pos("self", Ty::Any), varargs("args", Ty::Any)],
    Ty::Any,
    truss_change_node_label,
)
.borrow_objects();

fn truss_change_node_label(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let t = a.value(0);
    for i in &a.varargs {
        let label = at(c, i, 0)?;
        let new_label = at(c, i, 1)?;
        if !has(c, &t, "_node_coordinates", &label)? {
            return Err(bad("No such node exists for the Truss"));
        }
        if has(c, &t, "_node_coordinates", &new_label)? {
            return Err(bad("A node with the given label already exists"));
        }
        let it = iter::of(c, &field(c, &t, "_nodes")?)?;
        while let Some(node) = c.host.next_object(&it)? {
            if eq(c, &at(c, &node, 0)?, &label)? {
                let rhs = Value::Tuple(vec![new_label.clone(), at(c, &node, 1)?, at(c, &node, 2)?]);
                let target = field(c, &t, "_nodes")?;
                let ix = meth(
                    c,
                    &t,
                    "_nodes",
                    "index",
                    vec![Value::Tuple(vec![
                        label.clone(),
                        at(c, &node, 1)?,
                        at(c, &node, 2)?,
                    ])],
                )?;
                slot::set_item(c, &target, ix, rhs)?;
                let target = field(c, &t, "_node_labels")?;
                let ix = meth(c, &t, "_node_labels", "index", vec![at(c, &node, 0)?])?;
                slot::set_item(c, &target, ix, new_label.clone())?;
                put(
                    c,
                    &t,
                    "_node_coordinates",
                    new_label.clone(),
                    get(c, &t, "_node_coordinates", &label)?,
                )?;
                meth(c, &t, "_node_coordinates", "pop", vec![label.clone()])?;
                if has(c, &t, "_supports", &at(c, &node, 0)?)? {
                    put(
                        c,
                        &t,
                        "_supports",
                        new_label.clone(),
                        get(c, &t, "_supports", &at(c, &node, 0)?)?,
                    )?;
                    meth(c, &t, "_supports", "pop", vec![at(c, &node, 0)?])?;
                }
                if has(c, &t, "_supports", &new_label)? {
                    if eq(
                        c,
                        &get(c, &t, "_supports", &new_label)?,
                        &Value::str("pinned"),
                    )? {
                        if has(c, &t, "_reaction_loads", &reaction_key(c, &label, "x")?)?
                            && has(c, &t, "_reaction_loads", &reaction_key(c, &label, "y")?)?
                        {
                            put(
                                c,
                                &t,
                                "_reaction_loads",
                                reaction_key(c, &new_label, "x")?,
                                get(c, &t, "_reaction_loads", &reaction_key(c, &label, "x")?)?,
                            )?;
                            put(
                                c,
                                &t,
                                "_reaction_loads",
                                reaction_key(c, &new_label, "y")?,
                                get(c, &t, "_reaction_loads", &reaction_key(c, &label, "y")?)?,
                            )?;
                            meth(
                                c,
                                &t,
                                "_reaction_loads",
                                "pop",
                                vec![reaction_key(c, &label, "x")?],
                            )?;
                            meth(
                                c,
                                &t,
                                "_reaction_loads",
                                "pop",
                                vec![reaction_key(c, &label, "y")?],
                            )?;
                        }
                        put(
                            c,
                            &t,
                            "_loads",
                            new_label.clone(),
                            get(c, &t, "_loads", &label)?,
                        )?;
                        strip(c, &t, &new_label, &label, &label, 90, "y")?;
                        strip(c, &t, &new_label, &label, &label, 0, "x")?;
                        // Preserve the source's scalar-argument call, including its error.
                        attr::call(
                            c,
                            &t,
                            "apply_load",
                            vec![
                                new_label.clone(),
                                reaction(c, &new_label, "x")?,
                                Value::int(0),
                            ],
                        )?;
                        attr::call(
                            c,
                            &t,
                            "apply_load",
                            vec![
                                new_label.clone(),
                                reaction(c, &new_label, "y")?,
                                Value::int(90),
                            ],
                        )?;
                        meth(c, &t, "_loads", "pop", vec![label.clone()])?;
                    } else if eq(
                        c,
                        &get(c, &t, "_supports", &new_label)?,
                        &Value::str("roller"),
                    )? {
                        put(
                            c,
                            &t,
                            "_loads",
                            new_label.clone(),
                            get(c, &t, "_loads", &label)?,
                        )?;
                        strip(c, &t, &label, &label, &label, 90, "y")?;
                        attr::call(
                            c,
                            &t,
                            "apply_load",
                            vec![
                                new_label.clone(),
                                reaction(c, &new_label, "y")?,
                                Value::int(90),
                            ],
                        )?;
                        meth(c, &t, "_loads", "pop", vec![label.clone()])?;
                    }
                } else if has(c, &t, "_loads", &label)? {
                    put(
                        c,
                        &t,
                        "_loads",
                        new_label.clone(),
                        get(c, &t, "_loads", &label)?,
                    )?;
                    meth(c, &t, "_loads", "pop", vec![label.clone()])?;
                }
                let mit = iter::of(c, &field(c, &t, "_members")?)?;
                while let Some(member) = c.host.next_object(&mit)? {
                    let side = if eq(
                        c,
                        &at(c, &get(c, &t, "_members", &member)?, 0)?,
                        &at(c, &node, 0)?,
                    )? {
                        Some(0)
                    } else if eq(
                        c,
                        &at(c, &get(c, &t, "_members", &member)?, 1)?,
                        &at(c, &node, 0)?,
                    )? {
                        Some(1)
                    } else {
                        None
                    };
                    if let Some(side) = side {
                        slot::set_item(
                            c,
                            &get(c, &t, "_members", &member)?,
                            Value::int(side),
                            new_label.clone(),
                        )?;
                        let other = 1 - side;
                        if side == 0 {
                            put(
                                c,
                                &t,
                                "_nodes_occupied",
                                Value::Tuple(vec![
                                    new_label.clone(),
                                    at(c, &get(c, &t, "_members", &member)?, other)?,
                                ]),
                                Value::Bool(true),
                            )?;
                            put(
                                c,
                                &t,
                                "_nodes_occupied",
                                Value::Tuple(vec![
                                    at(c, &get(c, &t, "_members", &member)?, other)?,
                                    new_label.clone(),
                                ]),
                                Value::Bool(true),
                            )?;
                            meth(
                                c,
                                &t,
                                "_nodes_occupied",
                                "pop",
                                vec![Value::Tuple(vec![
                                    label.clone(),
                                    at(c, &get(c, &t, "_members", &member)?, other)?,
                                ])],
                            )?;
                            meth(
                                c,
                                &t,
                                "_nodes_occupied",
                                "pop",
                                vec![Value::Tuple(vec![
                                    at(c, &get(c, &t, "_members", &member)?, other)?,
                                    label.clone(),
                                ])],
                            )?;
                        } else {
                            put(
                                c,
                                &t,
                                "_nodes_occupied",
                                Value::Tuple(vec![
                                    at(c, &get(c, &t, "_members", &member)?, other)?,
                                    new_label.clone(),
                                ]),
                                Value::Bool(true),
                            )?;
                            put(
                                c,
                                &t,
                                "_nodes_occupied",
                                Value::Tuple(vec![
                                    new_label.clone(),
                                    at(c, &get(c, &t, "_members", &member)?, other)?,
                                ]),
                                Value::Bool(true),
                            )?;
                            meth(
                                c,
                                &t,
                                "_nodes_occupied",
                                "pop",
                                vec![Value::Tuple(vec![
                                    at(c, &get(c, &t, "_members", &member)?, other)?,
                                    label.clone(),
                                ])],
                            )?;
                            meth(
                                c,
                                &t,
                                "_nodes_occupied",
                                "pop",
                                vec![Value::Tuple(vec![
                                    label.clone(),
                                    at(c, &get(c, &t, "_members", &member)?, other)?,
                                ])],
                            )?;
                        }
                    }
                }
            }
        }
    }
    Ok(Value::None)
}

/// `remove_load(self, *args)`
pub static TRUSS_REMOVE_LOAD: Op = Op::method(
    "Truss.remove_load",
    "sympy.physics.continuum_mechanics.truss.Truss.remove_load",
    "Truss",
    &[pos("self", Ty::Any), varargs("args", Ty::Any)],
    Ty::Any,
    truss_remove_load,
)
.borrow_objects();

fn truss_remove_load(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let t = a.value(0);
    for i in &a.varargs {
        let loc = at(c, i, 0)?;
        let mag = at(c, i, 1)?;
        let dir = at(c, i, 2)?;
        let mag = c.sympify(&mag)?;
        let dir = c.sympify(&dir)?;
        if !has(c, &t, "_node_coordinates", &loc)? {
            return Err(bad("Load must be removed from a known node"));
        }
        let load = li(vec![mag, dir]);
        if !slot::contains(c, &get(c, &t, "_loads", &loc)?, &load)? {
            return Err(bad(
                "No load of this magnitude and direction has been applied at this node",
            ));
        }
        attr::call(c, &get(c, &t, "_loads", &loc)?, "remove", vec![load])?;
        if crate::object::compare::equal(c, &get(c, &t, "_loads", &loc)?, &li(vec![]))? {
            meth(c, &t, "_loads", "pop", vec![loc])?;
        }
    }
    Ok(Value::None)
}

/// `remove_member(self, *args)`
pub static TRUSS_REMOVE_MEMBER: Op = Op::method(
    "Truss.remove_member",
    "sympy.physics.continuum_mechanics.truss.Truss.remove_member",
    "Truss",
    &[pos("self", Ty::Any), varargs("args", Ty::Any)],
    Ty::Any,
    truss_remove_member,
)
.borrow_objects();

fn truss_remove_member(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let t = a.value(0);
    for label in &a.varargs {
        if !has(c, &t, "_members", label)? {
            return Err(bad("No such member exists in the Truss"));
        }
        meth(
            c,
            &t,
            "_nodes_occupied",
            "pop",
            vec![Value::Tuple(vec![
                at(c, &get(c, &t, "_members", label)?, 0)?,
                at(c, &get(c, &t, "_members", label)?, 1)?,
            ])],
        )?;
        meth(
            c,
            &t,
            "_nodes_occupied",
            "pop",
            vec![Value::Tuple(vec![
                at(c, &get(c, &t, "_members", label)?, 1)?,
                at(c, &get(c, &t, "_members", label)?, 0)?,
            ])],
        )?;
        meth(c, &t, "_members", "pop", vec![label.clone()])?;
        meth(c, &t, "_member_lengths", "pop", vec![label.clone()])?;
        meth(c, &t, "_internal_forces", "pop", vec![label.clone()])?;
    }
    Ok(Value::None)
}

/// `remove_node(self, *args)`
pub static TRUSS_REMOVE_NODE: Op = Op::method(
    "Truss.remove_node",
    "sympy.physics.continuum_mechanics.truss.Truss.remove_node",
    "Truss",
    &[pos("self", Ty::Any), varargs("args", Ty::Any)],
    Ty::Any,
    truss_remove_node,
)
.borrow_objects();

fn truss_remove_node(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let t = a.value(0);
    for label in &a.varargs {
        let (mut x, mut y) = (None, None);
        for i in 0..slot::len(c, &field(c, &t, "nodes")?)? {
            if eq(c, &at(c, &field(c, &t, "_node_labels")?, i as i64)?, label)? {
                x = Some(at(c, &field(c, &t, "_node_position_x")?, i as i64)?);
                y = Some(at(c, &field(c, &t, "_node_position_y")?, i as i64)?);
            }
        }
        if !has(c, &t, "_node_coordinates", label)? {
            return Err(bad("No such node exists in the truss"));
        }
        let copy = meth(c, &t, "_members", "copy", vec![])?;
        let it = iter::of(c, &copy)?;
        while let Some(member) = c.host.next_object(&it)? {
            if eq(c, label, &at(c, &get(c, &t, "_members", &member)?, 0)?)?
                || eq(c, label, &at(c, &get(c, &t, "_members", &member)?, 1)?)?
            {
                return Err(bad("The given node already has member attached to it"));
            }
        }
        let x = x.ok_or_else(|| {
            Error::UnboundLocal(
                "cannot access local variable 'x' where it is not associated with a value".into(),
            )
        })?;
        let y = y.ok_or_else(|| {
            Error::UnboundLocal(
                "cannot access local variable 'y' where it is not associated with a value".into(),
            )
        })?;
        meth(
            c,
            &t,
            "_nodes",
            "remove",
            vec![Value::Tuple(vec![label.clone(), x.clone(), y.clone()])],
        )?;
        meth(c, &t, "_node_labels", "remove", vec![label.clone()])?;
        meth(
            c,
            &t,
            "_node_positions",
            "remove",
            vec![Value::Tuple(vec![x.clone(), y.clone()])],
        )?;
        meth(c, &t, "_node_position_x", "remove", vec![x])?;
        meth(c, &t, "_node_position_y", "remove", vec![y])?;
        if has(c, &t, "_loads", label)? {
            meth(c, &t, "_loads", "pop", vec![label.clone()])?;
        }
        if has(c, &t, "_supports", label)? {
            meth(c, &t, "_supports", "pop", vec![label.clone()])?;
        }
        meth(c, &t, "_node_coordinates", "pop", vec![label.clone()])?;
    }
    Ok(Value::None)
}

/// `remove_support(self, *args)`
pub static TRUSS_REMOVE_SUPPORT: Op = Op::method(
    "Truss.remove_support",
    "sympy.physics.continuum_mechanics.truss.Truss.remove_support",
    "Truss",
    &[pos("self", Ty::Any), varargs("args", Ty::Any)],
    Ty::Any,
    truss_remove_support,
)
.borrow_objects();

fn truss_remove_support(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let t = a.value(0);
    for loc in &a.varargs {
        if !has(c, &t, "_node_coordinates", loc)? {
            return Err(bad("No such node exists in the Truss"));
        }
        if !has(c, &t, "_supports", loc)? {
            return Err(bad("No support has been added to the given node"));
        }
        if eq(c, &get(c, &t, "_supports", loc)?, &Value::str("pinned"))? {
            attr::call(
                c,
                &t,
                "remove_load",
                vec![Value::Tuple(vec![
                    loc.clone(),
                    reaction(c, loc, "x")?,
                    Value::int(0),
                ])],
            )?;
            attr::call(
                c,
                &t,
                "remove_load",
                vec![Value::Tuple(vec![
                    loc.clone(),
                    reaction(c, loc, "y")?,
                    Value::int(90),
                ])],
            )?;
        } else if eq(c, &get(c, &t, "_supports", loc)?, &Value::str("roller"))? {
            attr::call(
                c,
                &t,
                "remove_load",
                vec![Value::Tuple(vec![
                    loc.clone(),
                    reaction(c, loc, "y")?,
                    Value::int(90),
                ])],
            )?;
        }
        meth(c, &t, "_supports", "pop", vec![loc.clone()])?;
    }
    Ok(Value::None)
}

/// `solve(self)`
pub static TRUSS_SOLVE: Op = Op::method(
    "Truss.solve",
    "sympy.physics.continuum_mechanics.truss.Truss.solve",
    "Truss",
    &[pos("self", Ty::Any)],
    Ty::Any,
    truss_solve,
)
.borrow_objects();

fn truss_solve(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let t = a.value(0);
    let mut count = 0;
    let it = iter::of(c, &field(c, &t, "_nodes")?)?;
    while let Some(node) = c.host.next_object(&it)? {
        if has(c, &t, "_supports", &at(c, &node, 0)?)? {
            if eq(
                c,
                &get(c, &t, "_supports", &at(c, &node, 0)?)?,
                &Value::str("pinned"),
            )? {
                count += 2;
            } else if eq(
                c,
                &get(c, &t, "_supports", &at(c, &node, 0)?)?,
                &Value::str("roller"),
            )? {
                count += 1;
            }
        }
    }
    if 2 * slot::len(c, &field(c, &t, "_nodes")?)?
        != slot::len(c, &field(c, &t, "_members")?)? + count
    {
        return Err(bad("The given truss cannot be solved"));
    }
    let rows = 2 * slot::len(c, &field(c, &t, "_nodes")?)?;
    let mut coefficient_rows = vec![];
    for _ in 0..rows {
        let columns = 2 * slot::len(c, &field(c, &t, "_nodes")?)?;
        coefficient_rows.push(li(vec![Value::int(0); columns]));
    }
    let coefficients = li(coefficient_rows);
    let zero = c.sympify_expr(&Value::int(0))?;
    let mut loads = vec![zero.clone(); 2 * slot::len(c, &field(c, &t, "nodes")?)?];
    let mut row = 0;
    let it = iter::of(c, &field(c, &t, "_nodes")?)?;
    while let Some(node) = c.host.next_object(&it)? {
        if has(c, &t, "_loads", &at(c, &node, 0)?)? {
            let lit = iter::of(c, &get(c, &t, "_loads", &at(c, &node, 0)?)?)?;
            while let Some(load) = c.host.next_object(&lit)? {
                if !eq(c, &at(c, &load, 0)?, &reaction(c, &at(c, &node, 0)?, "x")?)?
                    && !eq(c, &at(c, &load, 0)?, &reaction(c, &at(c, &node, 0)?, "y")?)?
                {
                    for (offset, func) in [(0, bela_core::Func::Cos), (1, bela_core::Func::Sin)] {
                        let magnitude = at(c, &load, 0)?;
                        let angle = math(
                            c,
                            "*",
                            &Value::Expr(c.core.special(bela_core::Special::Pi)),
                            &at(c, &load, 1)?,
                        )?;
                        let angle = math(c, "/", &angle, &Value::int(180))?;
                        let trig = Value::Expr(c.core.func(func, &[c.sympify_expr(&angle)?])?);
                        let product = math(c, "*", &magnitude, &trig)?;
                        let value = sub(c, &Value::Expr(loads[row + offset].clone()), &product)?;
                        loads[row + offset] = c.sympify_expr(&value)?;
                    }
                }
            }
        }
        row += 2;
    }
    let (mut cols, mut row) = (0, 0);
    let it = iter::of(c, &field(c, &t, "_nodes")?)?;
    while let Some(node) = c.host.next_object(&it)? {
        if has(c, &t, "_supports", &at(c, &node, 0)?)? {
            if eq(
                c,
                &get(c, &t, "_supports", &at(c, &node, 0)?)?,
                &Value::str("pinned"),
            )? {
                coefficient_add(c, &coefficients, Value::int(row), cols, Value::int(1))?;
                coefficient_add(
                    c,
                    &coefficients,
                    Value::int(row + 1),
                    cols + 1,
                    Value::int(1),
                )?;
                cols += 2;
            } else if eq(
                c,
                &get(c, &t, "_supports", &at(c, &node, 0)?)?,
                &Value::str("roller"),
            )? {
                coefficient_add(c, &coefficients, Value::int(row + 1), cols, Value::int(1))?;
                cols += 1;
            }
        }
        row += 2;
    }
    let it = iter::of(c, &field(c, &t, "_members")?)?;
    while let Some(member) = c.host.next_object(&it)? {
        let start = at(c, &get(c, &t, "_members", &member)?, 0)?;
        let end = at(c, &get(c, &t, "_members", &member)?, 1)?;
        let dx = coordinate_difference(c, &t, &start, &end, 0)?;
        let dx = math(c, "**", &dx, &Value::int(2))?;
        let dy = coordinate_difference(c, &t, &start, &end, 1)?;
        let dy = math(c, "**", &dy, &Value::int(2))?;
        let square = math(c, "+", &dx, &dy)?;
        let length = Value::Expr(c.core.sqrt(&c.sympify_expr(&square)?)?);
        let si = meth(c, &t, "_node_labels", "index", vec![start.clone()])?;
        let ei = meth(c, &t, "_node_labels", "index", vec![end.clone()])?;
        let hs = math(
            c,
            "/",
            &coordinate_difference(c, &t, &end, &start, 0)?,
            &length,
        )?;
        let vs = math(
            c,
            "/",
            &coordinate_difference(c, &t, &end, &start, 1)?,
            &length,
        )?;
        let he = math(
            c,
            "/",
            &coordinate_difference(c, &t, &start, &end, 0)?,
            &length,
        )?;
        let ve = math(
            c,
            "/",
            &coordinate_difference(c, &t, &start, &end, 1)?,
            &length,
        )?;
        coefficient_add(
            c,
            &coefficients,
            math(c, "*", &si, &Value::int(2))?,
            cols,
            hs,
        )?;
        coefficient_add(
            c,
            &coefficients,
            math(c, "+", &math(c, "*", &si, &Value::int(2))?, &Value::int(1))?,
            cols,
            vs,
        )?;
        coefficient_add(
            c,
            &coefficients,
            math(c, "*", &ei, &Value::int(2))?,
            cols,
            he,
        )?;
        coefficient_add(
            c,
            &coefficients,
            math(c, "+", &math(c, "*", &ei, &Value::int(2))?, &Value::int(1))?,
            cols,
            ve,
        )?;
        cols += 1;
    }
    // Matrix(coefficients)**-1 * load_matrix: only fresh local arrays enter
    // the existing engine matrix kernel, never a snapshot of receiver state.
    let n = slot::len(c, &coefficients)?;
    let mut data = vec![];
    for r in 0..n {
        let row = at(c, &coefficients, r as i64)?;
        for col in 0..slot::len(c, &row)? {
            data.push(c.sympify_expr(&at(c, &row, col as i64)?)?);
        }
    }
    let matrix = bela_core::matrix_data::Matrix::new(n, n, data);
    let inverse = match c
        .core
        .matrix_pow_expr(&matrix, &c.sympify_expr(&Value::int(-1))?, None)?
    {
        bela_matrix::MatrixPow::Matrix(v) => v,
        _ => return Err(Error::Unsupported("unevaluated truss inverse".into()).into()),
    };
    let column = bela_core::matrix_data::Matrix::new(loads.len(), 1, loads);
    let mut forces = c.core.matrix_multiply(&inverse, &column, None).data;
    attr::set(c, &t, "_reaction_loads", di())?;
    let mut min_load = Value::Float(f64::INFINITY);
    let it = iter::of(c, &field(c, &t, "_nodes")?)?;
    while let Some(node) = c.host.next_object(&it)? {
        if has(c, &t, "_loads", &at(c, &node, 0)?)? {
            let lit = iter::of(c, &get(c, &t, "_loads", &at(c, &node, 0)?)?)?;
            while let Some(load) = c.host.next_object(&lit)? {
                if !symbolic_type(c, &at(c, &load, 0)?)? {
                    let candidate = at(c, &load, 0)?;
                    if c.host.compare("<", &candidate, &min_load)? {
                        min_load = candidate;
                    }
                }
            }
        }
    }
    for force in &mut forces {
        if !matches!(
            bela_core::order::class_name(force),
            "Symbol" | "Mul" | "Add"
        ) {
            let ratio = math(c, "/", &Value::Expr(force.clone()), &min_load)?;
            let abs = Value::Expr(
                c.core
                    .func(bela_core::Func::Abs, &[c.sympify_expr(&ratio)?])?,
            );
            if c.host.compare("<", &abs, &Value::Float(1e-10))? {
                *force = zero.clone();
            }
        }
    }
    let mut i = 0;
    let it = iter::of(c, &field(c, &t, "_nodes")?)?;
    while let Some(node) = c.host.next_object(&it)? {
        if has(c, &t, "_supports", &at(c, &node, 0)?)? {
            if eq(
                c,
                &get(c, &t, "_supports", &at(c, &node, 0)?)?,
                &Value::str("pinned"),
            )? {
                put(
                    c,
                    &t,
                    "_reaction_loads",
                    reaction_key(c, &at(c, &node, 0)?, "x")?,
                    Value::Expr(forces[i].clone()),
                )?;
                put(
                    c,
                    &t,
                    "_reaction_loads",
                    reaction_key(c, &at(c, &node, 0)?, "y")?,
                    Value::Expr(forces[i + 1].clone()),
                )?;
                i += 2;
            } else if eq(
                c,
                &get(c, &t, "_supports", &at(c, &node, 0)?)?,
                &Value::str("roller"),
            )? {
                put(
                    c,
                    &t,
                    "_reaction_loads",
                    reaction_key(c, &at(c, &node, 0)?, "y")?,
                    Value::Expr(forces[i].clone()),
                )?;
                i += 1;
            }
        }
    }
    let it = iter::of(c, &field(c, &t, "_members")?)?;
    while let Some(member) = c.host.next_object(&it)? {
        put(
            c,
            &t,
            "_internal_forces",
            member,
            Value::Expr(forces[i].clone()),
        )?;
        i += 1;
    }
    Ok(Value::None)
}

crate::register_ops! {
    TRUSS_INIT,
    TRUSS_ADD_MEMBER,
    TRUSS_ADD_NODE,
    TRUSS_APPLY_LOAD,
    TRUSS_APPLY_SUPPORT,
    TRUSS_CHANGE_MEMBER_LABEL,
    TRUSS_CHANGE_NODE_LABEL,
    TRUSS_REMOVE_LOAD,
    TRUSS_REMOVE_MEMBER,
    TRUSS_REMOVE_NODE,
    TRUSS_REMOVE_SUPPORT,
    TRUSS_SOLVE,
}

fn reaction_key(c: &Ctx<'_>, l: &Value, axis: &str) -> Result<Value> {
    Ok(Value::str(&format!("R_{}_{}", c.host.to_str(l)?, axis)))
}
fn strip(
    c: &Ctx<'_>,
    t: &Value,
    from: &Value,
    owner: &Value,
    label: &Value,
    direction: i64,
    axis: &str,
) -> Result<()> {
    let it = iter::of(c, &get(c, t, "_loads", from)?)?;
    while let Some(load) = c.host.next_object(&it)? {
        if eq(c, &at(c, &load, 1)?, &Value::int(direction))? {
            let old = at(c, &load, 0)?;
            let rhs = reaction(c, label, axis)?;
            let value = match c.host.inplace_operator("-", &old, &rhs)? {
                Some(v) => v,
                None => sub(c, &old, &rhs)?,
            };
            slot::set_item(c, &load, Value::int(0), value)?;
            if eq(c, &at(c, &load, 0)?, &Value::int(0))? {
                attr::call(c, &get(c, t, "_loads", owner)?, "remove", vec![load])?;
            }
            break;
        }
    }
    Ok(())
}

pub static CLASS: ClassSpec = ClassSpec {
    key: "sympy.physics.continuum_mechanics.truss.Truss",
    name: "Truss",
    module: "sympy.physics.continuum_mechanics.truss",
    properties: &[
        Property {
            name: "nodes",
            get: prop_nodes,
            set: None,
        },
        Property {
            name: "node_labels",
            get: prop_node_labels,
            set: None,
        },
        Property {
            name: "node_positions",
            get: prop_node_positions,
            set: None,
        },
        Property {
            name: "members",
            get: prop_members,
            set: None,
        },
        Property {
            name: "member_lengths",
            get: prop_member_lengths,
            set: None,
        },
        Property {
            name: "supports",
            get: prop_supports,
            set: None,
        },
        Property {
            name: "loads",
            get: prop_loads,
            set: None,
        },
        Property {
            name: "reaction_loads",
            get: prop_reaction_loads,
            set: None,
        },
        Property {
            name: "internal_forces",
            get: prop_internal_forces,
            set: None,
        },
    ],
    methods: &[
        &super::slim_ph3_draw_policy::truss::METHOD,
        &TRUSS_INIT,
        &TRUSS_ADD_MEMBER,
        &TRUSS_ADD_NODE,
        &TRUSS_APPLY_LOAD,
        &TRUSS_APPLY_SUPPORT,
        &TRUSS_CHANGE_MEMBER_LABEL,
        &TRUSS_CHANGE_NODE_LABEL,
        &TRUSS_REMOVE_LOAD,
        &TRUSS_REMOVE_MEMBER,
        &TRUSS_REMOVE_NODE,
        &TRUSS_REMOVE_SUPPORT,
        &TRUSS_SOLVE,
    ],
};
fn prop_nodes(c: &Ctx<'_>, t: &Value) -> Result<Value> {
    field(c, t, "_nodes")
}
fn prop_node_labels(c: &Ctx<'_>, t: &Value) -> Result<Value> {
    field(c, t, "_node_labels")
}
fn prop_node_positions(c: &Ctx<'_>, t: &Value) -> Result<Value> {
    field(c, t, "_node_positions")
}
fn prop_members(c: &Ctx<'_>, t: &Value) -> Result<Value> {
    field(c, t, "_members")
}
fn prop_member_lengths(c: &Ctx<'_>, t: &Value) -> Result<Value> {
    field(c, t, "_member_lengths")
}
fn prop_supports(c: &Ctx<'_>, t: &Value) -> Result<Value> {
    field(c, t, "_supports")
}
fn prop_loads(c: &Ctx<'_>, t: &Value) -> Result<Value> {
    field(c, t, "_loads")
}
fn prop_reaction_loads(c: &Ctx<'_>, t: &Value) -> Result<Value> {
    field(c, t, "_reaction_loads")
}
fn prop_internal_forces(c: &Ctx<'_>, t: &Value) -> Result<Value> {
    field(c, t, "_internal_forces")
}

fn coordinate_difference(c: &Ctx<'_>, t: &Value, a: &Value, b: &Value, axis: i64) -> Result<Value> {
    sub(
        c,
        &at(c, &get(c, t, "_node_coordinates", a)?, axis)?,
        &at(c, &get(c, t, "_node_coordinates", b)?, axis)?,
    )
}
fn coefficient_add(
    c: &Ctx<'_>,
    coefficients: &Value,
    row: Value,
    col: i64,
    value: Value,
) -> Result<()> {
    let target = slot::get_item(c, coefficients, &row)?;
    let old = at(c, &target, col)?;
    let sum = match c.host.inplace_operator("+", &old, &value)? {
        Some(v) => v,
        None => math(c, "+", &old, &value)?,
    };
    slot::set_item(c, &target, Value::int(col), sum)
}
fn math(c: &Ctx<'_>, op: &str, a: &Value, b: &Value) -> Result<Value> {
    use crate::ops::polys::elements::operators::{Arith, binary};
    match op {
        "+" => return binary(c, Arith::Add, a, b),
        "-" => return binary(c, Arith::Sub, a, b),
        "*" => return binary(c, Arith::Mul, a, b),
        _ => {}
    }
    if let Some(value) = c.host.binary_operator(op, a, b)? {
        return Ok(value);
    }
    let (a, b) = (c.sympify_expr(a)?, c.sympify_expr(b)?);
    Ok(Value::Expr(match op {
        "/" => c.core.div(&a, &b)?,
        "**" => c.core.pow(&a, &b)?,
        _ => unreachable!(),
    }))
}

fn symbolic_type(c: &Ctx<'_>, value: &Value) -> Result<bool> {
    let class = c.host.class_of(value)?;
    for name in ["Symbol", "Mul", "Add"] {
        let canonical = Value::Class(name.into());
        if c.host.same_object(&class, &canonical) || c.host.eq(&class, &canonical)? {
            return Ok(true);
        }
    }
    Ok(false)
}
