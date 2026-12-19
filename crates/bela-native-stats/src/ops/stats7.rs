//! Random-symbol swapping over raw iterators and primitive mapping writes.
use crate::op::pos;
use crate::{Ctx, Op, Result, Ty, Value};
use bela_core::Error;
use bela_stats::is_random_symbol;

fn symbol(c: &Ctx<'_>, v: &Value) -> Result<Value> {
    if let Value::Expr(e) = v
        && is_random_symbol(e)
    {
        return Ok(Value::Expr(e.args()[0].clone()));
    }
    if matches!(v, Value::Foreign(_)) {
        c.host.get_method(v, "symbol")
    } else {
        c.host.get_attr(v, "symbol")
    }
}
fn equal(c: &Ctx<'_>, a: &Value, b: &Value) -> Result<bool> {
    let x = crate::raw_ops::operand(c, a, "__eq__")?;
    let y = crate::raw_ops::operand(c, b, "__eq__")?;
    match (x, y) {
        (Some(x), Some(y)) => Ok(crate::context::native_eq(&x, &y)),
        _ => {
            let result = c
                .host
                .runtime_equal(a, b)?
                .ok_or_else(|| Error::Unsupported("runtime random-symbol equality".into()))?;
            c.host.truthy(&result)
        }
    }
}
pub static RS_SWAP: Op = Op::function(
    "rs_swap",
    "sympy.stats.rv.rs_swap",
    &[pos("a", Ty::Any), pos("b", Ty::Any)],
    Ty::Any,
    |c, a| {
        if let Some(result) = checked_lists(c, &a.value(0), &a.value(1))? {
            return Ok(result);
        }
        let mut result = c.host.dictionary(vec![])?;
        let left = c.host.iterator(&a.value(0))?;
        while let Some(rsa) = c.host.next_object(&left)? {
            let right = c.host.iterator(&a.value(1))?;
            let mut first = None;
            while let Some(rsb) = c.host.next_object(&right)? {
                // Deliberately read both fields and consume all right items,
                // even after a match; Source uses a complete comprehension.
                if equal(c, &symbol(c, &rsa)?, &symbol(c, &rsb)?)? && first.is_none() {
                    first = Some(rsb);
                }
            }
            let value = first.ok_or_else(|| Error::Index("list index out of range".into()))?;
            if let Value::Dict(entries) = &mut result {
                entries.push((rsa, value));
                result = c.host.dictionary(std::mem::take(entries))?;
            } else {
                c.host.mutable_mapping_set(&result, &rsa, &value)?;
            }
        }
        Ok(result)
    },
)
.borrow_objects();

fn checked_lists(c: &Ctx<'_>, a: &Value, b: &Value) -> Result<Option<Value>> {
    let (Some(left), Some(right)) = (
        c.host
            .exact_expr_sequence(a, "RandomSymbol", Some((0, "Symbol")))?,
        c.host
            .exact_expr_sequence(b, "RandomSymbol", Some((0, "Symbol")))?,
    ) else {
        return Ok(None);
    };
    let mut pairs = Vec::with_capacity(left.len());
    for a in left {
        let Value::Expr(x) = &a else { unreachable!() };
        let first = right
            .iter()
            .find(|b| matches!(b, Value::Expr(y) if x.args()[0] == y.args()[0]))
            .ok_or_else(|| Error::Index("list index out of range".into()))?;
        pairs.push((a, first.clone()));
    }
    Ok(Some(c.host.dictionary(pairs)?))
}
