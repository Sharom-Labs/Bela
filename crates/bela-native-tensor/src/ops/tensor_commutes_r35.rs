//! Tensor commutation follows the receiver's live component method.
use super::slim_te1_protocol::{call_table, instance};
use crate::object::{attr, base};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
use bela_tensor::tens;

const MODULE: &str = "sympy.tensor.tensor";

pub static COMMUTES: Op = Op::method(
    "Tensor.commutes_with",
    "sympy.tensor.tensor.Tensor.commutes_with",
    "Tensor",
    &[pos("self", Ty::Any), pos("other", Ty::Any)],
    Ty::Any,
    commutes,
)
.borrow_objects();
crate::register_ops! { COMMUTES }

fn component(c: &Ctx<'_>, object: &Value) -> Result<Value> {
    if !c.host.exports_containers()
        && let Value::Expr(e) = object
        && tens::is_tensor(e)
    {
        return Ok(Value::Expr(tens::component(e).clone()));
    }
    attr::get(c, object, "component")
}

fn commutes(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let other = a.value(1);
    if !instance(c, &other, MODULE, "TensExpr")? {
        return Ok(Value::int(0));
    }
    if !instance(c, &other, MODULE, "Tensor")? {
        return base::global_value(
            c,
            "builtins",
            "NotImplementedError",
            Value::Class("builtins.NotImplementedError".into()),
        );
    }
    let head = component(c, &a.value(0))?;
    if c.host.exports_containers() {
        attr::call_lazy(c, &head, "commutes_with", || {
            Ok(vec![component(c, &other)?])
        })
    } else {
        let other = component(c, &other)?;
        call_table(c, "TensorHead.commutes_with", vec![head, other], vec![])
    }
}
