//! Shared-table operations of `sympy.core.evalf` and related.
//!
//! Scaffolded by `just new-op`; registered by `register_ops!` below.

#![allow(clippy::unnecessary_wraps)]

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::op::{Op, Ty, pos};
use crate::value::Value;

/// `_evalf(self, prec: 'int') -> 'Expr'`
pub static EVALFMIXIN_EVALF: Op = Op::method(
    "EvalfMixin._evalf",
    "sympy.core.evalf.EvalfMixin._evalf",
    "EvalfMixin",
    &[pos("self", Ty::Any), pos("prec", Ty::Any)],
    Ty::Any,
    evalfmixin_evalf,
)
.borrow_objects();

fn evalfmixin_evalf(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let node = c.basic(&this)?;
    // Symbol's inherited _eval_evalf has no answer and never reads prec.
    if let bela_core::Node::Symbol(symbol) = node.node()
        && symbol.subclass().is_none()
    {
        return Ok(this);
    }
    if c.host.exports_containers() && node.has_opaque() {
        let answer =
            c.host
                .call_method_preserving(&this, "_eval_evalf", vec![a.value(1)], vec![])?;
        return Ok(
            if answer.is_none() || c.host.same_object(&answer, &Value::None) {
                this
            } else {
                answer
            },
        );
    }
    let precision = a.int(c, 1)?;
    let result = c.detached_value(|| c.core.eval_evalf_at(&node, precision))?;
    if let Some(error) = bela_core::take_deferred_error() {
        return Err(error.into());
    }
    Ok(result.map(Value::Expr).unwrap_or(this))
}

crate::register_ops! {
    EVALFMIXIN_EVALF,
}
