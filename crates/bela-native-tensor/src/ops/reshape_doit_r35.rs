//! Reshape evaluation follows live source lookups and the caller's context.
use super::slim_te1_protocol::call_table;
use crate::object::{attr, base, iter};
use crate::op::{Op, Ty, pos, varargs, varkw};
use crate::{Args, Ctx, Result, Value};
use bela_tensor::array_expr::{self as ae, ArrClass};

const MODULE: &str = "sympy.tensor.array.expressions.array_expressions";

pub static DOIT: Op = Op::method(
    "Reshape.doit",
    "sympy.tensor.array.expressions.array_expressions.Reshape.doit",
    "Reshape",
    &[
        pos("self", Ty::Any),
        varargs("args", Ty::Any),
        varkw("kwargs"),
    ],
    Ty::Any,
    doit,
)
.borrow_objects();
crate::register_ops! { DOIT }

fn field(c: &Ctx<'_>, object: &Value, name: &str) -> Result<Value> {
    if !c.host.exports_containers()
        && let Value::Expr(e) = object
        && ae::is(e, ArrClass::Reshape)
    {
        return Ok(if name == "expr" {
            Value::Expr(e.args()[0].clone())
        } else {
            Value::Tuple(
                e.args()[1]
                    .args()
                    .iter()
                    .cloned()
                    .map(Value::Expr)
                    .collect(),
            )
        });
    }
    attr::get(c, object, name)
}

fn doit(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let object = a.value(0);
    let deep = a
        .varkw
        .iter()
        .find(|(name, _)| name == "deep")
        .map(|(_, value)| c.truthy(value))
        .transpose()?
        .unwrap_or(true);
    let expr = field(c, &object, "expr")?;
    let expr = if deep {
        attr::call_kw(c, &expr, "doit", a.varargs.clone(), a.varkw.clone())?
    } else {
        expr
    };
    let matrix = base::global_value(c, MODULE, "MatrixBase", Value::Class("MatrixBase".into()))?;
    let array = base::global_value(c, MODULE, "NDimArray", Value::Class("NDimArray".into()))?;
    if c.host
        .instance_of(&expr, &Value::Tuple(vec![matrix, array]))?
    {
        return attr::call_lazy(c, &expr, "reshape", || {
            iter::items(c, &field(c, &object, "shape")?)
        });
    }
    if c.host.exports_containers() {
        let constructor = base::global_value(c, MODULE, "Reshape", Value::None)?;
        let shape = field(c, &object, "shape")?;
        c.host.call_object(&constructor, vec![expr, shape])
    } else {
        let shape = field(c, &object, "shape")?;
        call_table(
            c,
            "_slim_te1_arrexpr_new",
            vec![Value::str("Reshape"), expr, shape],
            vec![],
        )
    }
}
