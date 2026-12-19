//! Spin spectra and concrete matrix elements, including live module constants.
use crate::Value;
use crate::op::{Op, Ty, pos};
use bela_physics::quantum::spin;
pub static M_VALUES: Op = Op::function(
    "m_values",
    "sympy.physics.quantum.spin.m_values",
    &[pos("j", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let (size, values) = spin::m_values(ctx.core, &ctx.sympify_expr(&a.value(0))?)?;
        Ok(Value::Tuple(vec![
            Value::Expr(ctx.core.integer(size as i64)),
            Value::List(values.into_iter().map(Value::Expr).collect()),
        ]))
    },
);
