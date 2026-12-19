//! Source's reverse, short-circuiting quasi-annihilator iterator.
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
fn annihilators(_: &Ctx<'_>, a: &Args) -> Result<Value> {
    super::no_creators81::positions(a, true)
}
pub static NO_ITER_Q_ANNIHILATORS: Op = Op::method(
    "NO.iter_q_annihilators",
    "sympy.physics.secondquant.NO.iter_q_annihilators",
    "NO",
    &[pos("self", Ty::Any)],
    Ty::Any,
    annihilators,
)
.borrow_objects();
crate::register_ops! { NO_ITER_Q_ANNIHILATORS }
