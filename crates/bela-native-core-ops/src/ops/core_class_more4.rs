//! Class wrappers sharing the native Taylor and constant kernels.
use crate::{
    Value,
    op::{Op, Ty, pos, varargs},
};
use bela_core::{Error, Func, Node, Special};
pub static SYMBOL_AS_SET: Op = Op::method(
    "Symbol.as_set",
    "sympy.core.symbol.Symbol.as_set",
    "Symbol",
    &[pos("self", Ty::Any)],
    Ty::Basic,
    |c, _| Ok(Value::Expr(c.core.universal_set())),
);
pub static POW_TAYLOR: Op = Op::method(
    "Pow.taylor_term",
    "sympy.core.power.Pow.taylor_term",
    "Pow",
    &[
        pos("self", Ty::Basic),
        pos("n", Ty::Any),
        pos("x", Ty::Any),
        varargs("previous_terms", Ty::Any),
    ],
    Ty::Any,
    |c, a| {
        let e = a.basic(c, 0)?;
        let exponential = match e.node() {
            Node::Pow([base, _]) => matches!(base.node(), Node::Special(Special::E)),
            Node::Func(Func::Exp, _) => true,
            _ => {
                return Err(Error::Attribute(format!(
                    "'{}' object has no attribute 'base'",
                    c.host.type_name(&a.value(0))
                ))
                .into());
            }
        };
        if !exponential {
            if c.index(&a.value(1), "n")? < 0 {
                return Err(Error::InvalidArgument(
                    "order of differentiation must be nonnegative".into(),
                )
                .into());
            }
            return (super::exprs::EXPR_TAYLOR_TERM.kernel)(c, a);
        }
        let n = a.value(1);
        if c.host.compare("<", &n, &Value::int(0))? {
            return Ok(Value::Expr(c.core.zero()));
        }
        if c.host.eq(&n, &Value::int(0))? {
            return Ok(Value::Expr(c.core.one()));
        }
        let x = c.sympify_expr(&a.value(2))?;
        let n = c.sympify_expr(&n)?;
        if let Some(previous) = a.varargs.last().filter(|v| !v.is_none()) {
            use super::polys::elements::operators::{Arith, binary};
            let product = binary(c, Arith::Mul, previous, &Value::Expr(x))?;
            return Ok(Value::Expr(c.core.div(&c.sympify_expr(&product)?, &n)?));
        }
        let numerator = c.core.pow(&x, &n)?;
        let denominator = c.core.func(Func::Factorial, &[n])?;
        Ok(Value::Expr(c.core.div(&numerator, &denominator)?))
    },
);
