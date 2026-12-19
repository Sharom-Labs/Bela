//! Abstract-index queries with live runtime method and membership protocols.
use crate::object::{attr, slot};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
use bela_tensor::tens::{self, expr};

macro_rules! query {
    ($id:ident, $name:literal) => {
        pub static $id: Op = Op::function(
            $name,
            concat!("sympy.tensor.tensor.", $name),
            &[pos("t", Ty::Any)],
            Ty::Any,
            run,
        )
        .borrow_objects();
    };
}
query!(INDICES, "get_indices");
query!(FREE, "get_free_indices");
query!(DUMMY, "get_dummy_indices");
crate::register_ops! { INDICES, FREE, DUMMY }

fn run(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let t = a.value(0);
    // Native expression values have no foreign overrides. Their index graph
    // remains owned by bela-tensor, rather than a second transport snapshot.
    if !c.host.exports_containers()
        && let Value::Expr(e) = &t
    {
        if !tens::is_tens_expr(e) {
            return Ok(Value::Tuple(vec![]));
        }
        let indices = match a.op.name {
            "get_indices" => expr::get_indices(e),
            "get_free_indices" => expr::get_free_indices(e),
            _ => expr::get_dummy_indices(e),
        }?;
        return Ok(Value::List(indices.into_iter().map(Value::Expr).collect()));
    }
    if !super::slim_te1_protocol::instance(c, &t, "sympy.tensor.tensor", "TensExpr")? {
        return Ok(Value::Tuple(vec![]));
    }
    if a.op.name != "get_dummy_indices" {
        return attr::call(c, &t, a.op.name, vec![]);
    }
    let indices = attr::call(c, &t, "get_indices", vec![])?;
    let free = attr::call(c, &t, "get_free_indices", vec![])?;
    let iterator = c.host.iterator(&indices)?;
    let mut result = vec![];
    while let Some(index) = c.host.iter_next_object(&iterator)? {
        if !slot::contains(c, &free, &index)? {
            result.push(index);
        }
    }
    Ok(Value::List(result))
}
