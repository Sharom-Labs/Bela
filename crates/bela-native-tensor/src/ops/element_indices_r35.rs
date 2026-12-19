//! TensorElement's indices query delegates to its live free-index method.
use crate::object::attr;
use crate::op::{Op, Ty, pos};
use crate::{Ctx, Result, Value};
use bela_tensor::tens::{self, expr};

pub static INDICES: Op = Op::method(
    "TensorElement.get_indices",
    "sympy.tensor.tensor.TensorElement.get_indices",
    "TensorElement",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| indices(c, a.value(0)),
)
.borrow_objects();
crate::register_ops! { INDICES }

fn indices(c: &Ctx<'_>, object: Value) -> Result<Value> {
    if !c.host.exports_containers()
        && let Value::Expr(e) = &object
        && tens::is_tens_expr(e)
    {
        return Ok(Value::List(
            expr::get_free_indices(e)?
                .into_iter()
                .map(Value::Expr)
                .collect(),
        ));
    }
    attr::call(c, &object, "get_free_indices", vec![])
}
