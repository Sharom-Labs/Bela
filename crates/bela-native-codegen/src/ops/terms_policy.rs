//! Term dunder policy over actual type identities and immutable field views.
//! Unifier wildcard matching is deliberately a separate engine policy.
use crate::object::iter;
use crate::op::pos;
use crate::{Ctx, Op, Result, Ty, Value};

pub fn equal(
    c: &Ctx<'_>,
    left_type: &Value,
    right_type: &Value,
    left: &[Value],
    right: &[Value],
) -> Result<bool> {
    if !c.host.same_object(left_type, right_type) {
        return Ok(false);
    }
    if left.len() != right.len() {
        return Ok(false);
    }
    for (left, right) in left.iter().zip(right) {
        // Source PyAny.eq, not container-equality identity shortcuts.
        if !c.host.eq(left, right)? {
            return Ok(false);
        }
    }
    Ok(true)
}
pub fn hash(c: &Ctx<'_>, class: &Value, fields: &[Value]) -> Result<i64> {
    let mut parts = vec![class.clone()];
    parts.extend_from_slice(fields);
    c.host.hash_value(&Value::Tuple(parts))
}
pub fn string(c: &Ctx<'_>, kind: &str, fields: &[Value]) -> Result<String> {
    let count = match kind {
        "Compound" => 2,
        "Variable" | "CondVariable" => 1,
        _ => 0,
    };
    if count != 0 && fields.len() != count {
        return Err(bela_core::Error::Type(format!("expected {count} {kind} fields")).into());
    }
    match kind {
        "Compound" => {
            let iterator = iter::of(c, &fields[1])?;
            let mut arguments = vec![];
            while let Some(argument) = c.host.next_item(&iterator)? {
                arguments.push(c.host.to_str(&argument)?);
            }
            // The source formats the operator AFTER all arguments.
            Ok(format!(
                "{}[{}]",
                c.host.to_str(&fields[0])?,
                arguments.join(", ")
            ))
        }
        "Variable" | "CondVariable" => Ok(format!("{kind}({})", c.host.to_str(&fields[0])?)),
        _ => Err(bela_core::Error::InvalidArgument(format!("unknown term kind {kind}")).into()),
    }
}
pub static EQUAL: Op = Op::function(
    "_t2_term_equal",
    "sympy_bela._runtime._t2_term_equal",
    &[
        pos("left_type", Ty::Any),
        pos("right_type", Ty::Any),
        pos("left", Ty::Any),
        pos("right", Ty::Any),
    ],
    Ty::Any,
    |c, a| {
        Ok(Value::Bool(equal(
            c,
            &a.value(0),
            &a.value(1),
            &c.host.tuple_items(&a.value(2))?,
            &c.host.tuple_items(&a.value(3))?,
        )?))
    },
)
.borrow_objects();
pub static HASH: Op = Op::function(
    "_t2_term_hash",
    "sympy_bela._runtime._t2_term_hash",
    &[pos("cls", Ty::Any), pos("fields", Ty::Any)],
    Ty::Any,
    |c, a| {
        Ok(Value::int(hash(
            c,
            &a.value(0),
            &c.host.tuple_items(&a.value(1))?,
        )?))
    },
)
.borrow_objects();
pub static STRING: Op = Op::function(
    "_t2_term_string",
    "sympy_bela._runtime._t2_term_string",
    &[pos("kind", Ty::Str), pos("fields", Ty::Any)],
    Ty::Str,
    |c, a| {
        Ok(Value::str(&string(
            c,
            &c.string(&a.value(0), "kind")?,
            &c.host.tuple_items(&a.value(1))?,
        )?))
    },
)
.borrow_objects();
crate::register_ops! { EQUAL, HASH, STRING }
