//! Named accessors of positional heads: readable code uses these, generic
//! code uses `arguments`. Each raises AttributeError on other heads.

use bela_core::{Compound, Error, Expr, Node};

use crate::op::{Op, Ty, posonly};
use crate::{Result, Value};

fn missing(e: &Expr, attribute: &str) -> crate::NativeError {
    Error::Attribute(format!(
        "{} has no attribute '{attribute}'",
        super::head::name(e)
    ))
    .into()
}

fn compound(e: &Expr) -> Option<Compound> {
    match e.node() {
        Node::Compound(k, _) => Some(*k),
        _ => None,
    }
}

fn arg(e: &Expr, i: usize) -> Value {
    Value::Expr(e.args()[i].clone())
}

macro_rules! accessor {
    ($($id:ident = $name:literal, |$c:ident, $e:ident| $body:expr;)*) => {
        $(
            pub static $id: Op = Op::function(
                concat!("native.", $name),
                concat!("sympy_bela.Expression.", $name),
                &[posonly("e", Ty::Expr)],
                Ty::Any,
                |c, a| {
                    let $c = c;
                    let $e = a.expr(c, 0)?;
                    let value: Option<Result<Value>> = $body;
                    value.unwrap_or_else(|| Err(missing(&$e, $name)))
                },
            );
        )*
    };
}

accessor! {
    BASE = "base", |_c, e| matches!(e.node(), Node::Pow(_)).then(|| Ok(arg(&e, 0)));
    EXPONENT = "exponent", |_c, e| matches!(e.node(), Node::Pow(_)).then(|| Ok(arg(&e, 1)));
    INTEGRAND = "integrand", |_c, e| compound(&e)
        .is_some_and(Compound::is_integral)
        .then(|| Ok(arg(&e, 0)));
    LIMITS = "limits", |_c, e| compound(&e).is_some_and(Compound::has_limits).then(|| {
        e.args()[1..]
            .iter()
            .map(super::bound_variable::BoundVariable::of_limit)
            .collect::<Result<Vec<_>>>()
            .map(Value::Tuple)
    });
    TERM = "term", |_c, e| matches!(compound(&e), Some(Compound::Sum | Compound::Product))
        .then(|| Ok(arg(&e, 0)));
    EXPRESSION = "expression", |_c, e| {
        matches!(compound(&e), Some(Compound::Derivative | Compound::Limit))
            .then(|| Ok(arg(&e, 0)))
    };
    VARIABLES = "variables", |_c, e| (compound(&e) == Some(Compound::Derivative)).then(|| {
        Ok(Value::Tuple(
            e.args()[1..]
                .iter()
                .map(|pair| Value::Tuple(pair.args().iter().cloned().map(Value::Expr).collect()))
                .collect(),
        ))
    });
    VARIABLE = "variable", |_c, e| (compound(&e) == Some(Compound::Limit)).then(|| Ok(arg(&e, 1)));
    POINT = "point", |_c, e| (compound(&e) == Some(Compound::Limit)).then(|| Ok(arg(&e, 2)));
    LEFT = "left", |_c, e| compound(&e)
        .is_some_and(Compound::is_relational)
        .then(|| Ok(arg(&e, 0)));
    RIGHT = "right", |_c, e| compound(&e)
        .is_some_and(Compound::is_relational)
        .then(|| Ok(arg(&e, 1)));
}

crate::register_ops! {
    BASE, EXPONENT, INTEGRAND, LIMITS, TERM, EXPRESSION, VARIABLES, VARIABLE, POINT, LEFT, RIGHT
}
