//! Distinct-term Dyadic batching over the same constructor policy.
use super::{dyadic_products, dyadic_state};
use crate::object::{attr, iter};
use crate::op::{Op, Ty, pos};
use crate::{Ctx, Result, Value};

pub fn sum(c: &Ctx<'_>, parts: &[Value]) -> Result<Option<Value>> {
    if let [one] = parts {
        return Ok(Some(one.clone()));
    }
    let class = dyadic_state::class(c)?;
    let mut terms = Vec::new();
    for part in parts {
        if !c.host.same_object(&c.host.class_of(part)?, &class) {
            return Ok(None);
        }
        terms.extend(iter::items(c, &attr::get(c, part, "args")?)?);
    }
    dyadic_products::from_distinct(c, &terms)
}
static SUM: Op = Op::function(
    "_slim_ph4_dyadic_sum",
    "sympy_bela._sympy_bela._slim_ph4_dyadic_sum",
    &[pos("parts", Ty::Any)],
    Ty::Any,
    |c, a| Ok(sum(c, &iter::items(c, &a.value(0))?)?.unwrap_or(Value::None)),
)
.borrow_objects();
crate::register_ops! { SUM, }
