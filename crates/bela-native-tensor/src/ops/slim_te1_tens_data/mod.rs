//! Deprecated tensor data protocols. Engine-owned components and view identity
//! are shared by both adapters; retained foreign objects carry callbacks only.
use super::slim_te1_protocol::*;
use crate::context::readers::{type_error, value_error};
use crate::object::{attr, slot};
use crate::op::{pos, varargs};
use crate::{Args, Ctx, Op, Result, Ty, Value};
use std::sync::Arc;
use bela_core::Error;
use bela_tensor::tens as tn;
use tn::{
    TensClass as T,
    arrays::Arr,
    data_views,
    valued::{self as vd, Data, Kind},
};

pub static DATA: Op = Op::function(
    "_slim_te1_tens_data",
    "sympy_bela._runtime._slim_te1_tens_data",
    &[
        pos("op", Ty::Any),
        pos("obj", Ty::Any),
        varargs("args", Ty::Any),
    ],
    Ty::Any,
    run,
)
.borrow_objects();
crate::register_ops! {DATA}
fn deprecate(c: &Ctx<'_>) -> Result<()> {
    deprecation(
        c,
        "\n        The data attribute of TensorIndexType is deprecated. Use The\n        replace_with_arrays() method instead.\n        ",
        "1.4",
        "deprecated-tensorindextype-attrs",
    )
}
fn method_warning(c: &Ctx<'_>, method: &str, field: &str) -> Result<()> {
    deprecation(
        c,
        &format!(
            "\n        The TensorIndexType.{method}() method is deprecated. Use\n        the TensorIndexType.{field} attribute instead.\n        "
        ),
        "1.5",
        "deprecated-tensorindextype-methods",
    )
}
fn dense(c: &Ctx<'_>, v: &Value) -> Result<Arr> {
    Ok(Arr::of(&sym(
        c,
        &attr::call(c, v, "as_immutable", vec![])?,
    )?)?)
}
fn parse(c: &Ctx<'_>, v: &Value) -> Result<(Value, Arr)> {
    let arr = if instance(c, v, "sympy.tensor.array", "MutableDenseNDimArray")? {
        v.clone()
    } else if slot::len(c, v)? == 2 && c.host.is_callable(&slot::get_item(c, v, &Value::int(0))?) {
        constructor(
            c,
            "sympy.tensor.array",
            "MutableDenseNDimArray",
            vec![
                slot::get_item(c, v, &Value::int(0))?,
                slot::get_item(c, v, &Value::int(1))?,
            ],
        )?
    } else {
        constructor(
            c,
            "sympy.tensor.array",
            "MutableDenseNDimArray",
            vec![v.clone()],
        )?
    };
    let data = dense(c, &arr)?;
    Ok((arr, data))
}
fn output(c: &Ctx<'_>, data: Option<Data>) -> Result<Value> {
    Ok(match data {
        None => Value::None,
        Some(Data::Scalar(e)) => Value::Expr(e),
        Some(Data::Array(Kind::Immutable, a)) => Value::Expr(a.node(c.core)?),
        Some(Data::Array(Kind::Mutable, a)) => constructor(
            c,
            "sympy.tensor.array",
            "MutableDenseNDimArray",
            vec![expressions(a.data), int_tuple(a.shape)],
        )?,
        Some(Data::Array(Kind::Matrix, a)) => constructor(
            c,
            "sympy",
            "Matrix",
            vec![
                Value::int_u64(a.shape[0] as u64),
                Value::int_u64(a.shape[1] as u64),
                expressions(a.data),
            ],
        )?,
    })
}
fn run(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let op = text(c, &a.value(0))?;
    let e = sym(c, &a.value(1))?;
    let class = tn::class(&e).ok_or_else(|| type_error("not a tensor object"))?;
    data_views::sync(|owner| {
        let v = owner
            .downcast_ref::<Value>()
            .ok_or_else(|| Error::Type("invalid tensor data view owner".into()))?;
        dense(c, v).map_err(crate::NativeError::into_core)
    })?;
    let head = matches!(class, T::TensorHead | T::WildTensorHead);
    let args = &a.varargs;
    match op.as_str() {
        "get" => {
            deprecate(c)?;
            if head && let Some(owner) = data_views::get(&e) {
                return owner
                    .downcast_ref::<Value>()
                    .cloned()
                    .ok_or_else(|| type_error("invalid tensor data view owner"));
            }
            let data = vd::data_of(&e)?;
            let entries = match &data {
                Some(Data::Array(Kind::Mutable, a)) if head => Some(a.data.clone()),
                _ => None,
            };
            let value = output(c, data)?;
            if let Some(entries) = entries {
                data_views::store(&e, Arc::new(value.clone()), entries);
            }
            Ok(value)
        }
        "set" => {
            deprecate(c)?;
            let (arr, data) = parse(c, &args[0])?;
            vd::set_data(&e, data)?;
            data_views::forget(&e);
            if head && let Some(entries) = data_views::head_entries(&e)? {
                data_views::store(&e, Arc::new(arr), entries);
            }
            Ok(Value::None)
        }
        "del" => {
            deprecate(c)?;
            data_views::forget(&e);
            vd::delete_data(&e)?;
            Ok(Value::None)
        }
        "iter" => {
            deprecate(c)?;
            let data = output(c, vd::data_of(&e)?)?;
            let data = match class {
                T::TensMul if none(c, &data) => {
                    return Err(value_error("No iteration on abstract tensors"));
                }
                T::TensAdd => {
                    if !c.host.truthy(&data)? {
                        return Err(value_error("No iteration on abstract tensors"));
                    }
                    attr::call(c, &data, "flatten", vec![])?
                }
                _ => data,
            };
            attr::call(c, &data, "__iter__", vec![])
        }
        "getitem" => {
            deprecate(c)?;
            slot::get_item(c, &output(c, vd::data_of(&e)?)?, &args[0])
        }
        "get_matrix" => {
            deprecate(c)?;
            output(c, Some(vd::get_matrix(&e)?))
        }
        "get_epsilon" => {
            method_warning(c, "get_epsilon", "epsilon")?;
            Err(
                Error::Attribute("'TensorIndexType' object has no attribute '_eps_dim'".into())
                    .into(),
            )
        }
        "full_destroy" => {
            if class == T::TensorIndexType {
                method_warning(c, "get_kronecker_delta", "delta")?;
            } else {
                deprecate(c)?;
            }
            vd::full_destroy(&e)?;
            Ok(Value::None)
        }
        _ => Err(value_error(format!("unknown tensor data op {op}"))),
    }
}
