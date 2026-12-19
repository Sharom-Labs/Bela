//! expm1 evaluation delegates to the existing exp evaluation operation.
use crate::object::{attr, base};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
use bela_core::{Func, raw::FunctionRef};

pub static EXPM1_EVAL: Op = Op::method(
    "expm1.eval",
    "sympy.codegen.cfunctions.expm1.eval",
    "expm1",
    &[pos("cls", Ty::Any), pos("arg", Ty::Any)],
    Ty::Any,
    expm1_eval,
)
.classmethod()
.borrow_objects();

fn expm1_eval(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let exp = base::global_value(
        c,
        "sympy.codegen.cfunctions",
        "exp",
        Value::Function(FunctionRef::Builtin(Func::Exp)),
    )?;
    let evaluated = if c.host.exports_containers() {
        attr::call(c, &exp, "eval", vec![a.value(1)])?
    } else {
        c.host
            .call_kw_preserving(&Value::Builtin("exp.eval"), vec![exp, a.value(1)], vec![])?
    };
    if c.host.same_object(&evaluated, &Value::None) {
        return Ok(Value::None);
    }
    let one = if c.host.exports_containers() {
        let singleton = base::global_value(c, "sympy.codegen.cfunctions", "S", Value::None)?;
        attr::get(c, &singleton, "One")?
    } else {
        Value::Expr(c.core.one())
    };
    crate::raw_ops::binary(c, crate::Arith::Sub, &evaluated, &one)
}

crate::register_ops! { EXPM1_EVAL, }
