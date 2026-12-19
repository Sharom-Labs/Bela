//! Shared descriptors for native decomposition; the result uses the existing
//! portable named-field snapshot transport.
use std::sync::Arc;

use crate::{
    Args, Ctx, Result, Value,
    op::{Op, Ty, pos, posonly, varargs},
    runtime_object::RuntimeObject,
};
use bela_simplify::native_split::{self, Operation};

pub static SEPARATE: Op = Op::function(
    "native.separate_variables",
    "sympy_bela.Expression.separate_variables",
    &[posonly("e", Ty::Expr)],
    Ty::Expr,
    |c, a| {
        let e = c.sympify_expr(&a.value(0))?;
        Ok(Value::Expr(c.detached(|| native_split::separate(&e))?))
    },
);

const ARGS: &[crate::op::Param] = &[pos("self", Ty::Expr), varargs("symbols", Ty::Expr)];

pub static SPLIT_TERMS: Op = Op::method(
    "Expr.split_terms",
    "sympy_bela.core.expr.Expr.split_terms",
    "Expr",
    ARGS,
    Ty::Any,
    |c, a| split(c, a, Operation::Add),
);

pub static SPLIT_FACTORS: Op = Op::method(
    "Expr.split_factors",
    "sympy_bela.core.expr.Expr.split_factors",
    "Expr",
    ARGS,
    Ty::Any,
    |c, a| split(c, a, Operation::Mul),
);

fn split(c: &Ctx<'_>, a: &Args, operation: Operation) -> Result<Value> {
    let e = a.basic(c, 0)?;
    let symbols = a.varargs_exprs(c)?;
    let (independent, dependent) = c.detached(|| native_split::split(&e, &symbols, operation))?;
    Ok(Value::RuntimeObject(Arc::new(RuntimeObject {
        class: "types.SimpleNamespace".into(),
        fields: vec![
            ("independent".into(), Value::Expr(independent)),
            ("dependent".into(), Value::Expr(dependent)),
            ("operation".into(), Value::Class(operation.name().into())),
        ],
        text: None,
        original: None,
    })))
}

crate::register_ops! { SEPARATE, SPLIT_TERMS, SPLIT_FACTORS }
