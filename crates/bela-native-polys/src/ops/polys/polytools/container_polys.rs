//! Structural polynomial containers, without coefficient/domain coercion.
//! Runtime hooks are primitive data operations; traversal and strip policy live here.
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use std::sync::Arc;

use super::elements::operators::{Arith, binary};
use crate::{Args, Ctx, Op, Result, Ty, Value, op::pos};

fn strip(c: &Ctx<'_>, f: Value) -> Result<Value> {
    if !c.truthy(&f)? || c.truthy(&c.host.item_object(c, &f, &Value::int(0))?)? {
        return Ok(f);
    }
    let iterator = c.host.iterator(&f)?;
    let mut leading = 0_usize;
    while let Some(coefficient) = c.host.next_object(&iterator)? {
        if c.truthy(&coefficient)? {
            break;
        }
        leading += 1;
    }
    let slice = Value::Slice(Arc::new(crate::slice::Slice {
        start: Value::Int(num_bigint::BigInt::from(leading).into()),
        stop: Value::None,
        step: Value::None,
        original: None,
    }));
    c.host.item_object(c, &f, &slice)
}
macro_rules! strip_op {
    ($stat:ident,$name:literal,$home:literal) => {
        pub static $stat: Op = Op::function(
            $name,
            concat!("sympy.polys.", $home, ".", $name),
            &[pos("f", Ty::Any)],
            Ty::Any,
            |c, a| strip(c, a.value(0)),
        )
        .borrow_objects();
    };
}
strip_op!(DUP_STRIP, "dup_strip", "densebasic");
strip_op!(GF_STRIP, "gf_strip", "galoistools");
pub static DUP_COPY: Op = Op::function(
    "dup_copy",
    "sympy.polys.densebasic.dup_copy",
    &[pos("f", Ty::Any)],
    Ty::Any,
    |c, a| c.host.list_value(&a.value(0)),
)
.borrow_objects();

struct Frame {
    iterator: Value,
    child_level: Value,
    items: Vec<Value>,
}
fn frame(c: &Ctx<'_>, value: &Value, level: &Value) -> Result<Frame> {
    // Subtraction precedes iteration, as for the public recursive traversal.
    let child_level = binary(c, Arith::Sub, level, &Value::int(1))?;
    Ok(Frame {
        iterator: c.host.iterator(value)?,
        child_level,
        items: vec![],
    })
}
fn copy(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let level = a.value(1);
    if !c.truthy(&level)? {
        return c.host.list_value(&a.value(0));
    }
    // Explicit frames avoid overflowing the native stack on deep caller data.
    let mut stack = vec![frame(c, &a.value(0), &level)?];
    loop {
        let top = stack.last_mut().expect("copy frame");
        if let Some(item) = c.host.next_object(&top.iterator)? {
            if !c.truthy(&top.child_level)? {
                top.items.push(c.host.list_value(&item)?);
            } else {
                let next = frame(c, &item, &top.child_level)?;
                if stack.len() >= 1000 {
                    return Err(bela_core::Error::Recursion(
                        "maximum recursion depth exceeded".into(),
                    )
                    .into());
                }
                stack.push(next);
            }
        } else {
            let result = Value::List(stack.pop().expect("copy frame").items);
            if let Some(parent) = stack.last_mut() {
                parent.items.push(result);
            } else {
                return Ok(result);
            }
        }
    }
}
pub static DMP_COPY: Op = Op::function(
    "dmp_copy",
    "sympy.polys.densebasic.dmp_copy",
    &[pos("f", Ty::Any), pos("u", Ty::Any)],
    Ty::Any,
    copy,
)
.borrow_objects();
