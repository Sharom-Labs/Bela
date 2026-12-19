//! Hyperexpand's differential-operator base, using borrowed object protocols.
use crate::object::{attr, class::ClassSpec, iter, slot};
use crate::op::{Op, Ty, pos};
use crate::{Args, Arith, Ctx, Result, Value, raw_ops};

crate::register_ops! { OPERATOR_APPLY, }
crate::register_classes! { CLASS, }

/// `apply(self, obj, op)`
pub static OPERATOR_APPLY: Op = Op::method(
    "Operator.apply",
    "sympy.simplify.hyperexpand.Operator.apply",
    "Operator",
    &[
        pos("self", Ty::Any),
        pos("obj", Ty::Any),
        pos("op", Ty::Any),
    ],
    Ty::Any,
    apply,
)
.borrow_objects();

pub fn tail(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    let key = Value::Slice(std::sync::Arc::new(crate::slice::Slice {
        start: Value::int(1),
        stop: Value::None,
        step: Value::None,
        original: None,
    }));
    if c.host.exports_containers() {
        return c.host.item_object(c, value, &key);
    }
    // The shared indexed primitive implements slices of exact native lists;
    // other objects retain their own __getitem__ protocol.
    if let Some(state) = crate::object::list::of(value) {
        let Value::List(items) =
            crate::indexed::item(c, &Value::List(crate::object::list::items(&state)?), &key)?
        else {
            unreachable!("list slice returns a list")
        };
        return Ok(Value::Shared(crate::object::list::new(items).object()));
    }
    slot::get_item(c, value, &key)
}
pub fn apply(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let poly = attr::get(c, &a.value(0), "_poly")?;
    let coeffs = attr::call(c, &poly, "all_coeffs", vec![])?;
    attr::call(c, &coeffs, "reverse", vec![])?;
    let mut diffs = vec![a.value(1)];
    let it = iter::of(c, &tail(c, &coeffs)?)?;
    while c.host.next_object(&it)?.is_some() {
        let next = c.call_value(&a.value(2), vec![diffs.last().unwrap().clone()])?;
        diffs.push(next);
    }
    let first = slot::get_item(c, &coeffs, &Value::int(0))?;
    let mut r = raw_ops::binary(c, Arith::Mul, &first, &diffs[0])?;
    let it = iter::of(c, &tail(c, &coeffs)?)?;
    let mut index = 1;
    while let Some(coeff) = c.host.next_object(&it)? {
        let Some(diff) = diffs.get(index) else {
            break;
        };
        let term = raw_ops::binary(c, Arith::Mul, &coeff, diff)?;
        r = match c.host.inplace_operator("+", &r, &term)? {
            Some(value) => value,
            None => raw_ops::binary(c, Arith::Add, &r, &term)?,
        };
        index += 1;
    }
    Ok(r)
}

pub static CLASS: ClassSpec = ClassSpec {
    key: "sympy.simplify.hyperexpand.Operator",
    name: "Operator",
    module: "sympy.simplify.hyperexpand",
    properties: &[],
    methods: &[&OPERATOR_APPLY],
};
