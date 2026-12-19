//! Thin core compositions, scaffolded with `just new-op --class`.
use crate::object::attr;
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::{Args, Ctx, Result, Value};

/// `sort_key(self, order=None)`; order is deliberately unused by Number.
pub static NUMBER_SORT_KEY: Op = Op::method(
    "Number.sort_key",
    "sympy.core.numbers.Number.sort_key",
    "Number",
    &[pos("self", Ty::Any), opt("order", Ty::Any, Lit::None)],
    Ty::Any,
    number_sort_key,
)
.borrow_objects();

fn number_sort_key(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let receiver = a.value(0);
    Ok(Value::Tuple(vec![
        class_key(c, &receiver)?,
        Value::Tuple(vec![Value::int(0), Value::Tuple(vec![])]),
        Value::Tuple(vec![]),
        receiver,
    ]))
}

/// `self.class_key()` of a sort key's receiver.
fn class_key(c: &Ctx<'_>, receiver: &Value) -> Result<Value> {
    let receiver = receiver.clone();
    // Intrinsic expression metadata currently exposes table classmethods
    // bound to the expression. Rebind the resolved operation to its class;
    // hosted/custom receivers still use ordinary live instance lookup.
    let key = if !c.host.exports_containers() && matches!(receiver, Value::Expr(_)) {
        let function = attr::get(c, &receiver, "class_key")?;
        if let Some((_, op)) = crate::object::callable::of(&function)
            && op.classmethod
        {
            let class = attr::get(c, &receiver, "__class__")?;
            let name = attr::get(c, &class, "__name__")?;
            crate::method_dispatch::invoke(
                c,
                op,
                Value::Class(c.host.to_str(&name)?.into()),
                vec![],
            )?
        } else {
            c.call_value(&function, vec![])?
        }
    } else {
        attr::call(c, &receiver, "class_key", vec![])?
    };
    Ok(key)
}

crate::register_ops! {
    NUMBER_SORT_KEY,
    NAN_SORT_KEY,
}

/// `sort_key(self, order=None)`
pub static NAN_SORT_KEY: Op = Op::method(
    "NaN.sort_key",
    "sympy.core.numbers.NaN.sort_key",
    "NaN",
    &[pos("self", Ty::Any), opt("order", Ty::Any, Lit::None)],
    Ty::Any,
    nan_sort_key,
)
.borrow_objects();

fn nan_sort_key(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    // Preserve the existing adopted-master #30344 correction: NaN sorts
    // exactly like -oo without changing NaN's arithmetic/relational identity.
    // `self.class_key()`: the receiver's (another class's object, by name).
    Ok(Value::Tuple(vec![
        class_key(c, &a.value(0))?,
        Value::Tuple(vec![Value::int(0), Value::Tuple(vec![])]),
        Value::Tuple(vec![]),
        Value::Expr(c.core.special(bela_core::Special::NegativeInfinity)),
    ]))
}
