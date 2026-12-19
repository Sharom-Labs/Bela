//! Lane G consumer spike for existing raw callback and iterator primitives.
//!
//! These private operations intentionally add no Host service, object carrier,
//! callback profile or eager substitute. They expose the exact existing
//! services so both adapters can characterize their suitability for R1.
use crate::op::{Op, Ty, pos};
use crate::{Value, iter_ctx};

pub static CALL: Op = Op::function(
    "_r1_owner_call",
    "sympy_bela._runtime.r1_owner_call",
    &[pos("callback", Ty::Any), pos("value", Ty::Any)],
    Ty::Any,
    |c, a| c.host.call_object(&a.value(0), vec![a.value(1)]),
)
.borrow_objects();

pub static YIELDIFY: Op = Op::function(
    "_r1_owner_yieldify",
    "sympy_bela._runtime.r1_owner_yieldify",
    &[pos("callback", Ty::Any), pos("value", Ty::Any)],
    Ty::Any,
    |_, a| {
        let callback = a.value(0);
        let value = a.value(1);
        let mut done = false;
        Ok(Value::iter(move || {
            if done {
                return Ok(None);
            }
            // R1's current BranchIter retries after a callback error. Mark
            // completion only after success, not before invoking the caller.
            let result = iter_ctx(|c| c.host.call_object(&callback, vec![value.clone()]))?;
            done = true;
            Ok(Some(result))
        }))
    },
)
.borrow_objects();

pub static NEXT: Op = Op::function(
    "_r1_owner_next",
    "sympy_bela._runtime.r1_owner_next",
    &[pos("iterator", Ty::Any), pos("raw", Ty::Any)],
    Ty::Any,
    |c, a| {
        let iterator = a.value(0);
        let result = if a.truthy(c, 1)? {
            c.host.next_object(&iterator)?
        } else {
            c.host.next_item(&iterator)?
        };
        Ok(match result {
            Some(value) => Value::Tuple(vec![Value::Bool(true), value]),
            None => Value::Tuple(vec![Value::Bool(false), Value::None]),
        })
    },
)
.borrow_objects();

crate::register_ops! { CALL, YIELDIFY, NEXT, }
