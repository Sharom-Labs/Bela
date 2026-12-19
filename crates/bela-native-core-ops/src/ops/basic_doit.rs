//! Recursive default evaluation of symbolic arguments.

use crate::object::{attr, iter};
use crate::op::{Op, Ty, pos, varkw};
use crate::{Args, Ctx, Result, Value};

pub static BASIC_DOIT: Op = Op::method(
    "Basic.doit",
    "sympy.core.basic.Basic.doit",
    "Basic",
    &[pos("self", Ty::Any), varkw("hints")],
    Ty::Any,
    basic_doit,
)
.borrow_objects();

fn basic_doit(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let value = a.value(0);
    if let Some((_, deep)) = a.varkw.iter().find(|(name, _)| name == "deep") {
        if !c.truthy(deep)? {
            return Ok(value);
        }
    }
    let children = if matches!(value, Value::Foreign(_)) {
        c.host.borrow_attr(&value, "args")?
    } else {
        attr::get(c, &value, "args")?
    };
    let args = iter::items(c, &children)?
        .into_iter()
        .map(|arg| {
            if c.host.basic_expr(&arg)?.is_some() {
                attr::call_kw(c, &arg, "doit", vec![], a.varkw.clone())
            } else {
                Ok(arg)
            }
        })
        .collect::<Result<Vec<_>>>()?;
    if let Value::Expr(expr) = &value {
        let args = args
            .iter()
            .map(|arg| c.sympify_expr(arg))
            .collect::<Result<Vec<_>>>()?;
        return Ok(Value::Expr(c.core.rebuild(expr.node(), args)?));
    }
    c.call_value(&attr::get(c, &value, "func")?, args)
}

crate::register_ops! { BASIC_DOIT, }
