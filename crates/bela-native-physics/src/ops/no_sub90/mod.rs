//! Normal-order subproducts through Source's live slicing/raw-args protocols.
#[allow(unused_imports)]
use bela_physics::prelude::*;
use crate::object::{attr, base, iter, slot};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
use std::sync::Arc;
use bela_core::Node;

fn sub_no(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let args = attr::get(c, &a.value(0), "args")?;
    let arg0 = slot::get_item(c, &args, &Value::Int(0.into()))?;
    // Capture the raw constructor before either args lookup or slice index.
    let native_assoc = if !c.host.exports_containers() {
        match &arg0 {
            Value::Expr(expr) => match expr.node() {
                Node::Add(_) => Some(true),
                Node::Mul(_) => Some(false),
                _ => None,
            },
            _ => None,
        }
    } else {
        None
    };
    let raw_constructor = if native_assoc.is_some() {
        Value::Builtin("_no_rawargs90")
    } else {
        attr::get(c, &arg0, "_new_rawargs")?
    };
    let args = attr::get(c, &arg0, "args")?;
    let left = slot::get_item(
        c,
        &args,
        &Value::Slice(Arc::new(crate::slice::Slice {
            start: Value::None,
            stop: a.value(1),
            step: Value::None,
            original: None,
        })),
    )?;
    let args = attr::get(c, &arg0, "args")?;
    let start = crate::raw_ops::binary(c, crate::Arith::Add, &a.value(1), &Value::Int(1.into()))?;
    let right = slot::get_item(
        c,
        &args,
        &Value::Slice(Arc::new(crate::slice::Slice {
            start,
            stop: Value::None,
            step: Value::None,
            original: None,
        })),
    )?;
    let combined = crate::raw_ops::binary(c, crate::Arith::Add, &left, &right)?;
    let values = iter::items(c, &combined)?;
    let product = if let Some(add) = native_assoc {
        let values = values
            .iter()
            .map(|v| c.sympify_expr(v))
            .collect::<Result<Vec<_>>>()?;
        Value::Expr(if add {
            c.core.add_unevaluated(values)?
        } else {
            c.core.mul_unevaluated(values)?
        })
    } else {
        base::construct(c, &raw_constructor, values, vec![])?
    };
    let constructor = base::global_value(
        c,
        "sympy.physics.secondquant",
        "NO",
        Value::Builtin("_no_constructor90"),
    )?;
    if matches!(constructor, Value::Builtin("_no_constructor90")) {
        return Ok(Value::Expr(c.core.sq_no(&c.sympify_expr(&product)?)?));
    }
    base::construct(c, &constructor, vec![product], vec![])
}

pub static NO_GET_SUBNO: Op = Op::method(
    "NO.get_subNO",
    "sympy.physics.secondquant.NO.get_subNO",
    "NO",
    &[pos("self", Ty::Any), pos("i", Ty::Any)],
    Ty::Any,
    sub_no,
)
.borrow_objects();
crate::register_ops! { NO_GET_SUBNO }
