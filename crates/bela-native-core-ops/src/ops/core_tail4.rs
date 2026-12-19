//! Remaining elementary class evaluation over the engine kernel.
use bela_polytools::prelude::PolyFactorizationContext as _;
use bela_polytools::prelude::PolyBasicContext as _;
use bela_polytools::prelude::PolyApiRepresentationContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;
use crate::{
    Value,
    op::{Op, Ty, pos},
};
pub static MOD_EVAL: Op = Op::method(
    "Mod.eval",
    "sympy.core.mod.Mod.eval",
    "Mod",
    &[
        pos("cls", Ty::Any),
        pos("p", Ty::Basic),
        pos("q", Ty::Basic),
    ],
    Ty::Any,
    |c, a| {
        Ok(Value::Expr(c.core.func(
            bela_core::Func::Mod,
            &[a.basic(c, 1)?, a.basic(c, 2)?],
        )?))
    },
)
.classmethod();

pub static CHECK_CONVERGENCE: Op = Op::function(
    "check_convergence",
    "sympy.core.evalf.check_convergence",
    &[
        pos("numer", Ty::Any),
        pos("denom", Ty::Any),
        pos("n", Ty::Any),
    ],
    Ty::Any,
    |c, a| {
        let n = c.sympify_expr(&a.value(2))?;
        let polynomial = |v: Value| -> crate::Result<bela_polytools::poly::Poly> {
            let e = c.sympify_expr(&v)?;
            let e = if bela_core::is_poly_node(&e) {
                c.core.poly_as_expr(&c.core.poly_of_node(&e)?)
            } else {
                e
            };
            Ok(c.core.poly_new(&e, std::slice::from_ref(&n), None)?)
        };
        let np = polynomial(a.value(0))?;
        let dp = polynomial(a.value(1))?;
        let nd = c.core.poly_degree(&np, 0);
        let dd = c.core.poly_degree(&dp, 0);
        let rate = match (nd, dd) {
            (Some(p), Some(q)) => Value::int(q - p),
            _ => {
                let degree = |d: Option<i64>| match d {
                    Some(d) => c.core.integer(d),
                    None => c.core.special(bela_core::Special::NegativeInfinity),
                };
                Value::Expr(c.core.sub(&degree(dd), &degree(nd))?)
            }
        };
        if !matches!(&rate,Value::Int(i) if i.is_zero()) {
            return Ok(Value::Tuple(vec![rate, Value::None, Value::None]));
        }
        let lc = c.core.poly_lc(&dp);
        let constant = c.core.div(&lc, &c.core.poly_lc(&np))?;
        let abs = c
            .core
            .func(bela_core::Func::Abs, std::slice::from_ref(&constant))?;
        let one = bela_core::Number::one();
        let unit = abs.as_number().is_some_and(|n| n.cmp_value(&one).is_eq());
        if !unit {
            return Ok(Value::Tuple(vec![rate, Value::Expr(constant), Value::None]));
        }
        let p = if nd == Some(0) {
            Value::int(0)
        } else {
            let nc = c.core.poly_all_coeffs(&np)?;
            let dc = c.core.poly_all_coeffs(&dp)?;
            Value::Expr(c.core.div(&c.core.sub(&dc[1], &nc[1])?, &lc)?)
        };
        Ok(Value::Tuple(vec![rate, Value::Expr(constant), p]))
    },
);
