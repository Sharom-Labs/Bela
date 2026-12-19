//! Hypot's argument derivative reuses the shared function derivative engine.
use crate::object::slot;
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::{Args, Ctx, Result, Value};
use bela_core::Error;

pub static HYPOT_FDIFF: Op = Op::method(
    "hypot.fdiff",
    "sympy.codegen.cfunctions.hypot.fdiff",
    "hypot",
    &[
        pos("self", Ty::Basic),
        opt("argindex", Ty::Any, Lit::Int(1)),
    ],
    Ty::Any,
    hypot_fdiff,
);

fn hypot_fdiff(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let expr = c.convert(&a.value(0))?;
    let index = a.value(1);
    if !(c.host.eq(&Value::int(1), &index)? || c.host.eq(&Value::int(2), &index)?) {
        return Err(Error::InvalidArgument(format!(
            "{}{} for Function {}",
            bela_core::ARGUMENT_INDEX_ERROR,
            c.host.to_str(&index)?,
            expr
        ))
        .into());
    }
    // Membership uses equality, but indexing must still require __index__:
    // e.g. 1.0 compares equal to 1 yet is not a valid tuple index.
    let offset = crate::ops::polys::elements::operators::binary(
        c,
        crate::ops::polys::elements::operators::Arith::Sub,
        &index,
        &Value::int(1),
    )?;
    let args = Value::Tuple(expr.args().iter().cloned().map(Value::Expr).collect());
    let selected = c.convert(&slot::get_item(c, &args, &offset)?)?;
    let position = expr
        .args()
        .iter()
        .position(|e| *e == selected)
        .expect("selected argument");
    Ok(Value::Expr(
        c.detached(|| c.core.function_fdiff(&expr, position))?,
    ))
}

crate::register_ops! { HYPOT_FDIFF, }
