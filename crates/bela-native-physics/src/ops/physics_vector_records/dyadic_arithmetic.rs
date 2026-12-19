//! Scalar and container protocols for ordered Dyadic terms.
use super::{dyadic_state, kinematics::item};
use crate::object::{attr, iter, list, set};
use crate::op::{Op, Ty, pos};
use crate::{Arith, Ctx, Result, Value, raw_ops};
use bela_core::Error;

pub fn check(c: &Ctx<'_>, value: &Value) -> Result<()> {
    if !c.host.instance_of(value, &dyadic_state::class(c)?)? {
        return Err(Error::Type("A Dyadic must be supplied".into()).into());
    }
    Ok(())
}
pub fn add(c: &Ctx<'_>, this: &Value, other: &Value) -> Result<Value> {
    check(c, other)?;
    let left = attr::get(c, this, "args")?;
    let right = attr::get(c, other, "args")?;
    let args = raw_ops::binary(c, Arith::Add, &left, &right)?;
    dyadic_state::make(c, args)
}
pub fn mul(c: &Ctx<'_>, this: &Value, other: &Value) -> Result<Value> {
    let scalar = c.sympify(other)?;
    let args = iter::of(c, &attr::get(c, this, "args")?)?;
    let out = list::new(Vec::new());
    while let Some(term) = c.host.next_object(&args)? {
        let coefficient = raw_ops::binary(c, Arith::Mul, &scalar, &item(c, &term, 0)?)?;
        let tuple = Value::Tuple(vec![coefficient, item(c, &term, 1)?, item(c, &term, 2)?]);
        list::append(&out, tuple)?;
    }
    dyadic_state::make(c, Value::Shared(out.object()))
}
pub fn div(c: &Ctx<'_>, this: &Value, other: &Value) -> Result<Value> {
    let inverse = raw_ops::true_divide(c, &Value::int(1), other)?;
    attr::call(c, this, "__mul__", vec![inverse])
}
pub fn equal(c: &Ctx<'_>, this: &Value, other: &Value) -> Result<Value> {
    let other = if dyadic_state::eq_zero(c, other)? {
        dyadic_state::make(c, Value::int(0))?
    } else {
        other.clone()
    };
    check(c, &other)?;
    let a = attr::get(c, this, "args")?;
    let b = attr::get(c, &other, "args")?;
    let same = if c.host.len_object(&a)? == 0 && c.host.len_object(&b)? == 0 {
        true
    } else if c.host.len_object(&a)? == 0 || c.host.len_object(&b)? == 0 {
        false
    } else {
        let a = set::from_items(c, set::Flavor::Set, iter::items(c, &a)?)?;
        let b = set::from_items(c, set::Flavor::Set, iter::items(c, &b)?)?;
        set::equal(c, &a, &b)?
    };
    Ok(Value::Bool(same))
}
macro_rules! binary {
    ($id:ident, $name:literal, $kernel:ident) => {
        pub static $id: Op = Op::method(
            concat!("PhysicsDyadic.", $name),
            concat!("sympy.physics.vector.dyadic.Dyadic.", $name),
            "PhysicsDyadic",
            &[pos("self", Ty::Any), pos("other", Ty::Any)],
            Ty::Any,
            |c, a| $kernel(c, &a.value(0), &a.value(1)),
        )
        .source_frame();
    };
}
binary!(ADD, "__add__", add);
binary!(MUL, "__mul__", mul);
binary!(DIV, "__truediv__", div);
binary!(EQ, "__eq__", equal);
pub static CHECK: Op = Op::function(
    "_slim_ph4_dyadic_check",
    "sympy_bela._sympy_bela._slim_ph4_dyadic_check",
    &[pos("value", Ty::Any)],
    Ty::Any,
    |c, a| {
        let value = a.value(0);
        check(c, &value)?;
        Ok(value)
    },
)
.borrow_objects();

pub static RADD: Op = Op::alias(
    &ADD,
    "PhysicsDyadic.__radd__",
    "sympy.physics.vector.dyadic.Dyadic.__radd__",
    "PhysicsDyadic",
);
pub static RMUL: Op = Op::alias(
    &MUL,
    "PhysicsDyadic.__rmul__",
    "sympy.physics.vector.dyadic.Dyadic.__rmul__",
    "PhysicsDyadic",
);

fn subtract(c: &Ctx<'_>, this: &Value, other: &Value) -> Result<Value> {
    let negative = raw_ops::binary(c, Arith::Mul, other, &Value::int(-1))?;
    raw_ops::binary(c, Arith::Add, this, &negative)
}
fn reflected_subtract(c: &Ctx<'_>, this: &Value, other: &Value) -> Result<Value> {
    let negative = raw_ops::negate(c, this)?;
    raw_ops::binary(c, Arith::Add, &negative, other)
}
fn not_equal(c: &Ctx<'_>, this: &Value, other: &Value) -> Result<Value> {
    Ok(Value::Bool(
        !c.truthy(&c.host.rich_compare("==", this, other)?)?,
    ))
}
binary!(SUB, "__sub__", subtract);
binary!(RSUB, "__rsub__", reflected_subtract);
binary!(NE, "__ne__", not_equal);
pub static NEG: Op = Op::method(
    "PhysicsDyadic.__neg__",
    "sympy.physics.vector.dyadic.Dyadic.__neg__",
    "PhysicsDyadic",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| raw_ops::binary(c, Arith::Mul, &a.value(0), &Value::int(-1)),
)
.source_frame();

crate::register_ops! { ADD, MUL, DIV, EQ, CHECK, RADD, RMUL, SUB, RSUB, NE, NEG, }
