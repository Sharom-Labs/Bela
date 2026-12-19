//! TensorProduct.rank preserves its live len/shape composition.
use crate::Value;
use crate::object::{attr, base, slot};
use crate::op::{Op, Ty, pos};

pub static TENSORPRODUCT_RANK: Op = Op::method(
    "TensorProduct.rank",
    "sympy.tensor.functions.TensorProduct.rank",
    "TensorProduct",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| {
        // LOAD_GLOBAL precedes the shape descriptor, which can rebind len.
        let length = base::global_value(c, "sympy.tensor.functions", "len", Value::Builtin("len"))?;
        let owner = a.value(0);
        let shape = if !c.host.exports_containers()
            && let Value::Expr(expression) = &owner
            && bela_tensor::array_expr::is(
                expression,
                bela_tensor::array_expr::ArrClass::TensorProduct,
            ) {
            // The full immutable node already owns all its arguments. Reuse
            // their canonical shape semantics, including malformed shapes.
            let shape = bela_tensor::array_expr::shape::shape_of(expression)?;
            match shape {
                Some(dimensions) => Value::Tuple(dimensions.into_iter().map(Value::Expr).collect()),
                None => Value::None,
            }
        } else {
            attr::get(c, &owner, "shape")?
        };
        if !c.host.exports_containers() && matches!(length, Value::Builtin("len")) {
            Ok(Value::Int(
                num_bigint::BigInt::from(slot::len(c, &shape)?).into(),
            ))
        } else {
            c.host.call_kw_preserving(&length, vec![shape], vec![])
        }
    },
)
.borrow_objects()
.runtime_class("sympy.tensor.functions", "TensorProduct");

crate::register_ops! { TENSORPRODUCT_RANK, }
