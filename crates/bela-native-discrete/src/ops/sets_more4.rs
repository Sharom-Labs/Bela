//! Callable set helpers, including engine Lambda values in headless clients.
use crate::{
    Value,
    bind::bind,
    op::{Op, Ty, pos},
};
use bela_core::{Compound, Error, Func, Node, Special};
pub static INVERTIBLE: Op = Op::function(
    "is_function_invertible_in_set",
    "sympy.sets.sets.is_function_invertible_in_set",
    &[pos("func", Ty::Any), pos("setv", Ty::Any)],
    Ty::Any,
    |c, a| {
        let f = a.value(0);
        let builtin = match &f {
            Value::Class(name) => Func::from_name(name),
            _ => c.host.builtin_function(&f),
        };
        if matches!(builtin, Some(Func::Exp | Func::Log))
            || c.host.eq(&Value::Class("exp".into()), &f)?
            || c.host.eq(&Value::Class("log".into()), &f)?
        {
            return Ok(Value::Bool(true));
        }
        let u = c.core.dummy(Some("u"), &[], None)?;
        let body = if let Some(f) = builtin {
            Value::Expr(c.core.func(f, std::slice::from_ref(&u))?)
        } else {
            if !c.host.is_callable(&f) {
                return Err(Error::Type(format!(
                    "'{}' object is not callable",
                    c.host.type_name(&f)
                ))
                .into());
            }
            c.host.call(&f, vec![Value::Expr(u.clone())])?
        };
        if !matches!(body, Value::Expr(_)) && !c.host.has_attr(&body, "diff") {
            return Err(Error::Attribute(format!(
                "'{}' object has no attribute 'diff'",
                c.host.type_name(&body)
            ))
            .into());
        }
        let op = &super::calculus::DIFF;
        let d = op.run(c, &bind::<String>(op, vec![body, Value::Expr(u)], vec![])?)?;
        let d = c.sympify_expr(&d)?;
        let zero = c.core.zero();
        for relation in [Compound::StrictGreaterThan, Compound::StrictLessThan] {
            if matches!(
                c.core.relational(relation, &d, &zero)?.node(),
                Node::Special(Special::True)
            ) {
                return Ok(Value::Bool(true));
            }
        }
        Ok(Value::None)
    },
);
