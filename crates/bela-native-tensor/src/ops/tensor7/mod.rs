//! Tensor leaf identity shapes: no tensor/state recomputation or copying.
use crate::op::pos;
use crate::{Op, Ty, Value};
macro_rules! leaves {
    ($($id:ident, $method:literal, $wrap:expr;)*) => {$ (
        pub static $id: Op = Op::method(concat!("Tensor.", $method),
            concat!("sympy.tensor.tensor.Tensor.", $method), "Tensor",
            &[pos("self", Ty::Any)], Ty::Any,
            |c, a| {
                let value = a.value(0);
                Ok(($wrap)(value, Value::Expr(c.core.integer(1))))
            }).borrow_objects();
    )*};
}
leaves! {
    AS_BASE_EXP, "as_base_exp", |value, one| Value::Tuple(vec![value, one]);
    SORTED_COMPONENTS, "sorted_components", |value, _one| value;
    SPLIT, "split", |value, _one| Value::List(vec![value]);
}

pub static GET_INDICES: Op = Op::method(
    "Tensor.get_indices",
    "sympy.tensor.tensor.Tensor.get_indices",
    "Tensor",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| {
        let value = a.value(0);
        if c.host
            .same_object(&c.host.class_of(&value)?, &Value::Class("Tensor".into()))
            && let Some(expr) = c.host.basic_expr(&value)?
        {
            return Ok(Value::List(
                bela_tensor::tens::expr::get_indices(&expr)?
                    .into_iter()
                    .map(Value::Expr)
                    .collect(),
            ));
        }
        let args = if matches!(value, Value::Foreign(_)) {
            c.host.get_method(&value, "args")?
        } else {
            c.host.get_attr(&value, "args")?
        };
        let indices = if matches!(args, Value::Foreign(_)) {
            let getter = c.host.get_method(&args, "__getitem__")?;
            c.host.call_object(&getter, vec![Value::int(1)])?
        } else {
            c.host.sequence_item(&args, 1)?
        };
        c.host.list_value(&indices)
    },
)
.borrow_objects();

macro_rules! array_identity {
    ($($id:ident, $owner:literal, $module:literal, $method:literal;)*) => {$ (
        pub static $id: Op = Op::method(concat!($owner, ".", $method),
            concat!("sympy.tensor.array.", $module, ".", $owner, ".", $method), $owner,
            &[pos("self", Ty::Any)], Ty::Any,
            |_c, a| Ok(a.value(0))).borrow_objects();
    )*};
}
array_identity! {
    IMMUTABLE_ARRAY_IDENTITY, "ImmutableNDimArray", "ndim_array", "as_immutable";
    MUTABLE_ARRAY_IDENTITY, "MutableNDimArray", "mutable_ndim_array", "as_mutable";
}

pub static GET_COEFF: Op = Op::function(
    "get_coeff",
    "sympy.tensor.tensor.get_coeff",
    &[pos("t", Ty::Any)],
    Ty::Any,
    |c, a| {
        let value = a.value(0);
        if let Value::Expr(expr) = &value {
            return Ok(Value::Expr(bela_tensor::tens::canon::get_coeff(
                expr,
            )?));
        }
        if matches!(
            c.host.primitive_value(&value)?,
            Some(
                Value::None
                    | Value::Bool(_)
                    | Value::Int(_)
                    | Value::Float(_)
                    | Value::Str(_)
                    | Value::Bytes(_)
            )
        ) {
            return Ok(value);
        }
        if c.host.instance_of(&value, &Value::Class("Tensor".into()))? {
            Ok(Value::Expr(c.core.integer(1)))
        } else if c
            .host
            .instance_of(&value, &Value::Class("TensMul".into()))?
        {
            if matches!(value, Value::Foreign(_)) {
                c.host.get_method(&value, "coeff")
            } else {
                c.host.get_attr(&value, "coeff")
            }
        } else if c
            .host
            .instance_of(&value, &Value::Class("sympy.tensor.tensor.TensExpr".into()))?
        {
            Err(bela_core::Error::InvalidArgument(
                "no coefficient associated to this tensor expression".into(),
            )
            .into())
        } else {
            Ok(value)
        }
    },
)
.borrow_objects();
