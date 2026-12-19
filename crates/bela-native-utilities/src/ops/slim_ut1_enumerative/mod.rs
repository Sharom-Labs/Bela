//! The remaining enumerative visitor; the component/traverser family already
//! uses engine-owned native records (multiset_*10), not PyO3 state.
use super::multiset_traverser10::fresh;
use super::slim_ut1_sequences::{items, unsigned};
use crate::object::{attr, iter, slot};
use crate::op::{Ty, pos};
use crate::{Args, Arith, Ctx, Op, Result, Value};
use bela_core::Error;

crate::register_ops! { FACTORING_VISITOR, }
pub static FACTORING_VISITOR: Op = Op::function(
    "factoring_visitor",
    "sympy.utilities.enumerative.factoring_visitor",
    &[pos("state", Ty::Any), pos("primes", Ty::Any)],
    Ty::Any,
    factoring,
)
.borrow_objects();
fn next(c: &Ctx<'_>, iterator: &Value) -> Result<Value> {
    c.host
        .next_object(iterator)?
        .ok_or_else(|| Error::InvalidArgument("not enough values to unpack".into()).into())
}
fn factoring(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let iterator = iter::of(c, &a.value(0))?;
    let f = items(c, &next(c, &iterator)?)?
        .into_iter()
        .map(|v| unsigned(c, &v))
        .collect::<Result<Vec<_>>>()?;
    let last = unsigned(c, &next(c, &iterator)?)?;
    let stack = next(c, &iterator)?;
    // Read all component fields before arithmetic, in the previous binding's
    // order. Properties may be user-defined and have side effects.
    let mut parts = vec![];
    for i in 0..=last {
        let start = *f
            .get(i)
            .ok_or_else(|| Error::Index("list index out of range".into()))?;
        let end = *f
            .get(i + 1)
            .ok_or_else(|| Error::Index("list index out of range".into()))?;
        let mut part = vec![];
        for j in start..end {
            let component = slot::get_item(c, &stack, &Value::int(j as i64))?;
            let multiplicity = attr::get(c, &component, "v")?;
            if c.host.compare(">", &multiplicity, &Value::int(0))? {
                part.push((attr::get(c, &component, "c")?, multiplicity));
            }
        }
        parts.push(part);
    }
    let primes = a.value(1);
    let mut factors = vec![];
    for part in parts {
        let powers = part
            .into_iter()
            .map(|(index, exponent)| Ok((slot::get_item(c, &primes, &index)?, exponent)));
        factors.push(bela_combinatorics::iterables::slim_ut1::product_of_powers(
            powers,
            Value::int(1),
            |base, exponent| {
                if let Some(value) = c.host.binary_object("**", &base, &exponent)? {
                    return Ok(value);
                }
                if let Ok(n) = unsigned(c, &exponent) {
                    return crate::raw_ops::natural_power(c, &base, n);
                }
                crate::raw_ops::sympified_power(c, &base, &exponent)
            },
            |left, right| crate::raw_ops::binary(c, Arith::Mul, &left, &right),
        )?);
    }
    Ok(fresh(factors))
}
