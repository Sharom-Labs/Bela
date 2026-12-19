//! Ordered tensor factors through Source's live args_cnc/list/Mul protocols.
use crate::object::{attr, base, init, iter, list};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
const HOME: &str = "sympy.physics.quantum.tensorproduct";
fn flatten(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let mut commutative = Vec::new();
    let mut noncommutative = Vec::new();
    let arguments = iter::of(c, &a.value(1))?;
    while let Some(argument) = c.host.next_object(&arguments)? {
        let parts = attr::call(c, &argument, "args_cnc", vec![])?;
        let parts = super::fact_kb9::unpack(c, &parts, 2)?;
        let function = base::global_value(c, HOME, "list", Value::Builtin("_tensor_list87"))?;
        let cp = if matches!(function, Value::Builtin("_tensor_list87")) {
            let values = list::new(Vec::new());
            init::list_init(c, &values, &[parts[0].clone()], &[])?;
            Value::Shared(values.object())
        } else {
            base::construct(c, &function, vec![parts[0].clone()], vec![])?
        };
        commutative.extend(iter::items(c, &cp)?);
        let mul = base::global_value(c, HOME, "Mul", Value::Builtin("_tensor_mul87"))?;
        let product = if matches!(mul, Value::Builtin("_tensor_mul87")) {
            let values = iter::items(c, &parts[1])?
                .iter()
                .map(|v| c.sympify_expr(v))
                .collect::<Result<Vec<_>>>()?;
            Value::Expr(match values.len() {
                0 => c.core.one(),
                1 => values[0].clone(),
                _ => c.core.mul_unevaluated(values)?,
            })
        } else {
            attr::call(c, &mul, "_from_args", vec![parts[1].clone()])?
        };
        noncommutative.push(product);
    }
    Ok(Value::Tuple(vec![
        Value::List(commutative),
        Value::List(noncommutative),
    ]))
}
pub static TENSORPRODUCT_FLATTEN: Op = Op::method(
    "TensorProduct.flatten",
    "sympy.physics.quantum.tensorproduct.TensorProduct.flatten",
    "TensorProduct",
    &[pos("cls", Ty::Any), pos("args", Ty::Any)],
    Ty::Any,
    flatten,
)
.classmethod()
.borrow_objects();
crate::register_ops! { TENSORPRODUCT_FLATTEN }
