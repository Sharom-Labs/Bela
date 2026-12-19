//! `e.head` and `e.arguments` (for every non-leaf
//! `e.head(*e.arguments) == e`), `head.argument_order` and
//! `e.has_commuting_arguments`.

use bela_core::Error;

use super::head::{self, HEAD, Head};
use crate::op::{Op, Ty, posonly, varargs};
use crate::{Ctx, Result, Value};

pub static HEAD_OF: Op = Op::function(
    "native.head",
    "sympy_bela.Expression.head",
    &[posonly("e", Ty::Expr)],
    Ty::Any,
    |c, a| Ok(Head::value(&a.expr(c, 0)?)),
);

pub static ARGUMENTS: Op = Op::function(
    "native.arguments",
    "sympy_bela.Expression.arguments",
    &[posonly("e", Ty::Expr)],
    Ty::Any,
    |c, a| {
        let e = a.expr(c, 0)?;
        Ok(Value::Tuple(
            e.args().iter().cloned().map(Value::Expr).collect(),
        ))
    },
);

pub static HAS_COMMUTING_ARGUMENTS: Op = Op::function(
    "native.has_commuting_arguments",
    "sympy_bela.Expression.has_commuting_arguments",
    &[posonly("e", Ty::Expr)],
    Ty::Truthy,
    |c, a| Ok(Value::Bool(head::has_commuting_arguments(&a.expr(c, 0)?))),
);

fn template(c: &Ctx<'_>, v: &Value) -> Result<bela_core::Expr> {
    head::template_of(c, v).ok_or_else(|| Error::Type("expected an expression head".into()).into())
}

pub static ARGUMENT_ORDER: Op = Op::function(
    "native.argument_order",
    "sympy_bela._runtime.head_argument_order",
    &[posonly("head", Ty::Any)],
    Ty::Str,
    |c, a| {
        let t = template(c, &a.value(0))?;
        Ok(Value::str(head::argument_order(&t).name()))
    },
);

pub static APPLY_HEAD: Op = Op::function(
    "native.apply_head",
    "sympy_bela._runtime.head_call",
    &[posonly("head", Ty::Any), varargs("arguments", Ty::Expr)],
    Ty::Expr,
    |c, a| {
        let value = a.value(0);
        let Some(h) = HEAD.get(&value) else {
            return Err(Error::Type("expected an expression head".into()).into());
        };
        let args = a.varargs_exprs(c)?;
        Ok(Value::Expr(head::apply(c.core, h.template(), args)?))
    },
);

crate::register_ops! { HEAD_OF, ARGUMENTS, HAS_COMMUTING_ARGUMENTS, ARGUMENT_ORDER, APPLY_HEAD }
