//! Cached known-fact formulas, retaining the adopted atomic-CNF equivalences.
#[allow(unused_imports)]
use bela_assumptions::prelude::*;
use crate::op::{Lit, Ty, opt};
use crate::{Args, Ctx, Op, Result, Value};
use bela_assumptions::facts::Facts;
fn facts(c: &Ctx<'_>, a: &Args, which: Facts) -> Result<Value> {
    let x = a.value(0);
    let x = if x.is_none() {
        c.core.symbol("x")
    } else {
        let value = c.host.sympify_with(
            c.core,
            &x,
            &crate::SympifyOptions {
                strict: true,
                ..Default::default()
            },
        )?;
        c.sympify_expr(&value)?
    };
    Ok(Value::Expr(c.core.public_known_facts(which, &x)?))
}
macro_rules! op {
    ($id:ident, $name:literal, $which:ident) => {
        pub static $id: Op = Op::function(
            $name,
            concat!("sympy.assumptions.facts.", $name),
            &[opt("x", Ty::Any, Lit::None)],
            Ty::Expr,
            |c, a| facts(c, a, Facts::$which),
        )
        .cacheit();
    };
}
op!(GET_KNOWN_FACTS, "get_known_facts", All);
op!(GET_NUMBER_FACTS, "get_number_facts", Number);
op!(GET_MATRIX_FACTS, "get_matrix_facts", Matrix);
