//! SAT argument quantifiers sharing the engine substitution kernels.
use bela_assumptions::prelude::SathandlersContext as _;
#[allow(unused_imports)]
use bela_assumptions::prelude::*;
use crate::{
    Value,
    bind::Args,
    context::Ctx,
    error::Result,
    op::{Op, Ty, pos},
};
use bela_core::{Context, Error, Expr};
fn entry(c: &Context, x: &[Expr], kind: u8) -> Result<Value> {
    Ok(Value::Expr(match kind {
        0 => c.allargs(&x[0], &x[1], &x[2])?,
        1 => c.anyarg(&x[0], &x[1], &x[2])?,
        _ => c.exactlyonearg(&x[0], &x[1], &x[2])?,
    }))
}
fn run(c: &Ctx<'_>, a: &Args, kind: u8) -> Result<Value> {
    let expr = a.value(2);
    let args = match &expr {
        Value::Expr(e) => Value::Tuple(
            bela_core::order::sympy_args(e)
                .into_iter()
                .map(Value::Expr)
                .collect(),
        ),
        Value::Foreign(_) => c.host.call_method_preserving(
            &expr,
            "__getattribute__",
            vec![Value::str("args")],
            vec![],
        )?,
        _ => c.host.get_attr(&expr, "args")?,
    };
    let (symbol, fact) = (a.value(0), a.value(1));
    let mut parts = vec![];
    let iterator = c.host.iterator(&args)?;
    while let Some(arg) = c.host.next_object(&iterator)? {
        let v = if let Value::Expr(f) = &fact {
            Value::Expr(
                c.core
                    .subs(f, &c.sympify_expr(&symbol)?, &c.sympify_expr(&arg)?)?,
            )
        } else if matches!(fact, Value::Foreign(_) | Value::RuntimeObject(_)) {
            c.host
                .call_method(&fact, "subs", vec![symbol.clone(), arg], vec![])?
        } else {
            return Err(Error::Attribute(format!(
                "'{}' object has no attribute 'subs'",
                c.host.type_name(&fact)
            ))
            .into());
        };
        parts.push(c.sympify_expr(&v)?);
    }
    Ok(Value::Expr(if kind < 2 {
        c.core.and_or(kind == 0, parts)?
    } else {
        let mut terms = vec![];
        for (i, p) in parts.iter().enumerate() {
            let mut term = vec![p.clone()];
            for (j, q) in parts.iter().enumerate() {
                if i != j {
                    term.push(c.core.not(q)?);
                }
            }
            terms.push(c.core.and_or(true, term)?);
        }
        c.core.and_or(false, terms)?
    }))
}
macro_rules! quantifier {
    ($op:ident,$name:literal,$kind:expr) => {
        pub static $op: Op = Op::function(
            $name,
            concat!("sympy.assumptions.sathandlers.", $name),
            &[
                pos("symbol", Ty::Any),
                pos("fact", Ty::Any),
                pos("expr", Ty::Any),
            ],
            Ty::Any,
            |c, a| run(c, a, $kind),
        )
        .fast(crate::Fast::Exprs(|c, x| entry(c, x, $kind)));
    };
}
quantifier!(ALL, "allargs", 0);
quantifier!(ANY, "anyarg", 1);
quantifier!(ONE, "exactlyonearg", 2);
