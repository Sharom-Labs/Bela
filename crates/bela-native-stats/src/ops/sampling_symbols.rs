//! Joint-to-plain sampling substitution policy over existing stats nodes.
use crate::op::pos;
use crate::{Ctx, Op, Result, Ty, Value};
use bela_core::Expr;
use bela_stats::prelude::NewContext as _;
use bela_stats::{StatsClass, class_of};

pub fn plain_random_symbols(c: &Ctx<'_>, expression: &Expr) -> Result<Vec<(Expr, Expr)>> {
    let joint = |value: &Expr| class_of(value) == Some(StatsClass::JointRandomSymbol);
    let joints: Vec<Expr> = if joint(expression) {
        vec![expression.clone()]
    } else {
        expression
            .args()
            .iter()
            .filter(|value| joint(value))
            .cloned()
            .collect()
    };
    joints
        .into_iter()
        .map(|value| {
            let plain = c
                .core
                .stats_new(StatsClass::RandomSymbol, value.args()[..2].to_vec())?;
            Ok((value, plain))
        })
        .collect()
}

pub static PLAIN_RANDOM_SYMBOLS: Op = Op::function(
    "_st1_plain_random_symbols",
    "sympy_bela._runtime._st1_plain_random_symbols",
    &[pos("expression", Ty::Expr)],
    Ty::Any,
    |c, a| {
        Ok(Value::List(
            plain_random_symbols(c, &a.expr(c, 0)?)?
                .into_iter()
                .map(|(joint, plain)| Value::Tuple(vec![Value::Expr(joint), Value::Expr(plain)]))
                .collect(),
        ))
    },
);
crate::register_ops! { PLAIN_RANDOM_SYMBOLS }
