//! Module substitution preserves the source type guard and live method call.
use crate::object::attr;
use crate::op::{Op, Ty, pos, varargs};
use crate::{Args, Ctx, Result, Value};

pub static SUBSTITUTE: Op = Op::function(
    "substitute_indices",
    "sympy.tensor.tensor.substitute_indices",
    &[pos("t", Ty::Any), varargs("index_tuples", Ty::Any)],
    Ty::Any,
    substitute,
)
.borrow_objects();
crate::register_ops! { SUBSTITUTE }

fn substitute(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let t = a.value(0);
    if !c.host.exports_containers()
        && let Value::Expr(e) = &t
    {
        if !bela_tensor::tens::is_tens_expr(e) {
            return Ok(t);
        }
        // The native expression has no foreign method overrides. Share its
        // existing checked pair decoding and canonical substitution algorithm.
        return (super::tensor5::TENSOR_SUBS.kernel)(c, a);
    }
    if !super::slim_te1_protocol::instance(c, &t, "sympy.tensor.tensor", "TensExpr")? {
        return Ok(t);
    }
    attr::call(c, &t, "substitute_indices", a.varargs.clone())
}
