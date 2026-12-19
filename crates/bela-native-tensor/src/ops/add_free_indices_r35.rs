//! TensAdd's free-index query returns its live, memoized property value.
use crate::object::{attr, set, slot};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
use bela_tensor::tens::{self, expr};

pub static QUERY: Op = Op::method(
    "TensAdd.get_free_indices",
    "sympy.tensor.tensor.TensAdd.get_free_indices",
    "TensAdd",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| {
        let object = a.value(0);
        if !c.host.exports_containers()
            && let Value::Expr(e) = &object
        {
            if tens::class(e) == Some(tens::TensClass::TensAdd) {
                return native_property(e);
            }
            if tens::is_tensor(e) {
                return Ok(Value::Set(
                    expr::get_free_indices(e)?
                        .into_iter()
                        .map(Value::Expr)
                        .collect(),
                ));
            }
        }
        attr::get(c, &object, "free_indices")
    },
)
.annotations(&[("return", "list[TensorIndex]")])
.borrow_objects();

pub static PROPERTY: Op = Op::function(
    "_r35_add_free_indices",
    "sympy_bela._runtime._r35_add_free_indices",
    &[pos("self", Ty::Any)],
    Ty::Any,
    property,
)
.borrow_objects();
crate::register_ops! { QUERY, PROPERTY }

fn native_property(e: &bela_core::Expr) -> Result<Value> {
    if e.args().first().is_some_and(tens::is_tens_expr) {
        Ok(Value::List(
            expr::get_free_indices(e)?
                .into_iter()
                .map(Value::Expr)
                .collect(),
        ))
    } else {
        Ok(Value::Set(vec![]))
    }
}

fn property(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let object = a.value(0);
    if let Some(cached) = attr::optional(c, &object, "_free_indices")? {
        return Ok(cached);
    }
    let arguments = attr::get(c, &object, "args")?;
    let first = slot::get_item(c, &arguments, &Value::int(0))?;
    let result =
        if super::slim_te1_protocol::instance(c, &first, "sympy.tensor.tensor", "TensExpr")? {
            let arguments = attr::get(c, &object, "args")?;
            let selected = slot::get_item(c, &arguments, &Value::int(0))?;
            attr::call(c, &selected, "get_free_indices", vec![])?
        } else {
            Value::Shared(set::new(c, set::Flavor::Set)?.object())
        };
    attr::set(c, &object, "_free_indices", result.clone())?;
    Ok(result)
}
