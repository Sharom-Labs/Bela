//! Ordered contractions and products over canonical component owners.
use super::{dyadic_state, kinematics::item, vector_native};
use crate::object::{attr, base, iter, list};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::{Arith, Ctx, Result, Value, raw_ops};

fn mul(c: &Ctx<'_>, left: Value, right: Value) -> Result<Value> {
    raw_ops::binary(c, Arith::Mul, &left, &right)
}
fn add(c: &Ctx<'_>, left: Value, right: Value) -> Result<Value> {
    raw_ops::binary(c, Arith::Add, &left, &right)
}
fn vector_zero(c: &Ctx<'_>) -> Result<Value> {
    let class = match c
        .host
        .native_class_object(&crate::ops::physics_vector_owner108::CLASS)?
    {
        Some(class) => class,
        None => Value::ClassIdentity(crate::ops::physics_vector_owner108::CLASS.identity()),
    };
    base::construct(c, &class, vec![Value::int(0)], vec![])
}
fn zero(c: &Ctx<'_>) -> Result<Value> {
    dyadic_state::make(c, Value::int(0))
}
fn make_one(c: &Ctx<'_>, coefficient: Value, left: Value, right: Value) -> Result<Value> {
    let tuple = Value::Tuple(vec![coefficient, left, right]);
    dyadic_state::make(c, Value::Shared(list::new(vec![tuple]).object()))
}
pub(super) fn from_distinct(c: &Ctx<'_>, terms: &[Value]) -> Result<Option<Value>> {
    let Some(args) = dyadic_state::distinct(c, terms)? else {
        return Ok(None);
    };
    let class = dyadic_state::class(c)?;
    let new = attr::get(c, &class, "__new__")?;
    let object = base::construct(c, &new, vec![class], vec![])?;
    attr::set(c, &object, "args", args)?;
    Ok(Some(object))
}
fn axes(c: &Ctx<'_>, frame: &Value) -> Result<Vec<Value>> {
    ["x", "y", "z"]
        .iter()
        .map(|axis| attr::get(c, frame, axis))
        .collect()
}
pub fn outer(c: &Ctx<'_>, this: &Value, other: &Value) -> Result<Value> {
    super::check_vector(c, other)?;
    if let (Some(xs), Some(ys)) = (
        vector_native::terms(c, this)?,
        vector_native::terms(c, other)?,
    ) {
        let mut terms = Vec::new();
        for a in &xs {
            let ea = axes(c, &a.frame)?;
            for b in &ys {
                let eb = axes(c, &b.frame)?;
                for (i, ei) in ea.iter().enumerate() {
                    for (j, ej) in eb.iter().enumerate() {
                        let coefficient = mul(
                            c,
                            Value::Expr(a.col[i].clone()),
                            Value::Expr(b.col[j].clone()),
                        )?;
                        terms.push(Value::Tuple(vec![coefficient, ei.clone(), ej.clone()]));
                    }
                }
            }
        }
        if let Some(value) = from_distinct(c, &terms)? {
            return Ok(value);
        }
    }
    let mut out = zero(c)?;
    let cursor_a = iter::of(c, &attr::get(c, this, "args")?)?;
    while let Some(a) = c.host.next_object(&cursor_a)? {
        let cursor_b = iter::of(c, &attr::get(c, other, "args")?)?;
        while let Some(b) = c.host.next_object(&cursor_b)? {
            for (i, x) in ["x", "y", "z"].iter().enumerate() {
                for (j, y) in ["x", "y", "z"].iter().enumerate() {
                    let coefficient = mul(
                        c,
                        item(c, &item(c, &a, 0)?, i)?,
                        item(c, &item(c, &b, 0)?, j)?,
                    )?;
                    let left = attr::get(c, &item(c, &a, 1)?, x)?;
                    let right = attr::get(c, &item(c, &b, 1)?, y)?;
                    out = add(c, out, make_one(c, coefficient, left, right)?)?;
                }
            }
        }
    }
    Ok(out)
}
pub fn product(c: &Ctx<'_>, this: &Value, other: &Value, op: &str) -> Result<Value> {
    if op == "dot" && c.host.instance_of(other, &dyadic_state::class(c)?)? {
        let mut out = zero(c)?;
        let cursor_a = iter::of(c, &attr::get(c, this, "args")?)?;
        while let Some(a) = c.host.next_object(&cursor_a)? {
            let cursor_b = iter::of(c, &attr::get(c, other, "args")?)?;
            while let Some(b) = c.host.next_object(&cursor_b)? {
                let coefficient = mul(c, item(c, &a, 0)?, item(c, &b, 0)?)?;
                let dot = attr::call(c, &item(c, &a, 2)?, "dot", vec![item(c, &b, 1)?])?;
                let coefficient = mul(c, coefficient, dot)?;
                let outer = attr::call(c, &item(c, &a, 1)?, "outer", vec![item(c, &b, 2)?])?;
                out = add(c, out, mul(c, coefficient, outer)?)?;
            }
        }
        Ok(out)
    } else {
        super::check_vector(c, other)?;
        let mut out = if op == "dot" {
            vector_zero(c)?
        } else {
            zero(c)?
        };
        let cursor_term = iter::of(c, &attr::get(c, this, "args")?)?;
        while let Some(term) = c.host.next_object(&cursor_term)? {
            let value = if op == "dot" {
                let left = mul(c, item(c, &term, 0)?, item(c, &term, 1)?)?;
                let dot = attr::call(c, &item(c, &term, 2)?, "dot", vec![other.clone()])?;
                mul(c, left, dot)?
            } else {
                let coefficient = item(c, &term, 0)?;
                let left = item(c, &term, 1)?;
                let cross = attr::call(c, &item(c, &term, 2)?, "cross", vec![other.clone()])?;
                mul(c, coefficient, attr::call(c, &left, "outer", vec![cross])?)?
            };
            out = add(c, out, value)?;
        }
        Ok(out)
    }
}
pub fn vector(c: &Ctx<'_>, this: &Value, other: &Value, op: &str) -> Result<Value> {
    let mut out = if op == "dot" {
        vector_zero(c)?
    } else {
        zero(c)?
    };
    let cursor_term = iter::of(c, &attr::get(c, other, "args")?)?;
    while let Some(term) = c.host.next_object(&cursor_term)? {
        let value = if op == "dot" {
            let coefficient = mul(c, item(c, &term, 0)?, item(c, &term, 2)?)?;
            let dot = attr::call(c, &item(c, &term, 1)?, "dot", vec![this.clone()])?;
            mul(c, coefficient, dot)?
        } else {
            let coefficient = item(c, &term, 0)?;
            let cross = attr::call(c, this, "cross", vec![item(c, &term, 1)?])?;
            mul(
                c,
                coefficient,
                attr::call(c, &cross, "outer", vec![item(c, &term, 2)?])?,
            )?
        };
        out = add(c, out, value)?;
    }
    Ok(out)
}
pub fn matrix(c: &Ctx<'_>, this: &Value, frame: &Value, second: &Value) -> Result<Value> {
    let second = if second.is_none() || c.host.same_object(second, &Value::None) {
        frame
    } else {
        second
    };
    let mut entries = Vec::new();
    let cursor_i = iter::of(c, frame)?;
    while let Some(i) = c.host.next_object(&cursor_i)? {
        let cursor_j = iter::of(c, second)?;
        loop {
            let next = c.host.next_object(&cursor_j);
            if matches!(next, Ok(None)) {
                break;
            }
            let left = attr::call(c, &i, "dot", vec![this.clone()])?;
            let j = next?.expect("non-exhausted iterator");
            entries.push(attr::call(c, &left, "dot", vec![j])?);
        }
    }
    let constructor = base::global_value(
        c,
        "sympy",
        "ImmutableMatrix",
        Value::Builtin("ImmutableMatrix"),
    )?;
    let entries = Value::Shared(list::new(entries).object());
    let value = base::construct(c, &constructor, vec![entries], vec![])?;
    attr::call(c, &value, "reshape", vec![Value::int(3), Value::int(3)])
}

pub static OUTER: Op = Op::method(
    "PhysicsVector.outer",
    "sympy.physics.vector.vector.Vector.outer",
    "PhysicsVector",
    &[pos("self", Ty::Any), pos("other", Ty::Any)],
    Ty::Any,
    |c, a| outer(c, &a.value(0), &a.value(1)),
)
.source_frame();
pub static DOT: Op = Op::method(
    "PhysicsDyadic.dot",
    "sympy.physics.vector.dyadic.Dyadic.dot",
    "PhysicsDyadic",
    &[pos("self", Ty::Any), pos("other", Ty::Any)],
    Ty::Any,
    |c, a| product(c, &a.value(0), &a.value(1), "dot"),
)
.source_frame();
pub static CROSS: Op = Op::method(
    "PhysicsDyadic.cross",
    "sympy.physics.vector.dyadic.Dyadic.cross",
    "PhysicsDyadic",
    &[pos("self", Ty::Any), pos("other", Ty::Any)],
    Ty::Any,
    |c, a| product(c, &a.value(0), &a.value(1), "cross"),
)
.source_frame();
pub static MATRIX: Op = Op::method(
    "PhysicsDyadic.to_matrix",
    "sympy.physics.vector.dyadic.Dyadic.to_matrix",
    "PhysicsDyadic",
    &[
        pos("self", Ty::Any),
        pos("reference_frame", Ty::Any),
        opt("second_reference_frame", Ty::Any, Lit::None),
    ],
    Ty::Any,
    |c, a| matrix(c, &a.value(0), &a.value(1), &a.value(2)),
)
.source_frame();
pub static VECTOR: Op = Op::function(
    "_slim_ph4_vector_dyadic_product",
    "sympy_bela._sympy_bela._slim_ph4_vector_dyadic_product",
    &[
        pos("self", Ty::Any),
        pos("other", Ty::Any),
        pos("op", Ty::Str),
    ],
    Ty::Any,
    |c, a| vector(c, &a.value(0), &a.value(1), &c.string(&a.value(2), "op")?),
)
.borrow_objects();
pub static OR: Op = Op::alias(
    &OUTER,
    "PhysicsVector.__or__",
    "sympy.physics.vector.vector.Vector.__or__",
    "PhysicsVector",
);
pub static AND: Op = Op::alias(
    &DOT,
    "PhysicsDyadic.__and__",
    "sympy.physics.vector.dyadic.Dyadic.__and__",
    "PhysicsDyadic",
);
pub static XOR: Op = Op::alias(
    &CROSS,
    "PhysicsDyadic.__xor__",
    "sympy.physics.vector.dyadic.Dyadic.__xor__",
    "PhysicsDyadic",
);
crate::register_ops! { OUTER, DOT, CROSS, MATRIX, VECTOR, OR, AND, XOR, }
