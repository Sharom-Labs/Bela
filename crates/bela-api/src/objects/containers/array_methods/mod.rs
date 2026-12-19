//! Immutable explicit-array protocols over the shared native array kernels.
use crate::objects::geometry_methods::{D, bind_method, p};
use crate::objects::{Value, indexing};
#[allow(unused_imports)]
use crate::prelude::*;
use crate::{Context, Error, Expr, Result};
use num_traits::ToPrimitive;
use bela_tensor::array as ar;
use bela_tensor::array::Array;
use bela_tensor::array::Axis;
use bela_tensor::array::Storage;
use bela_tensor::array::expr as native;
fn value(message: impl Into<String>) -> Error {
    Error::InvalidArgument(message.into())
}
fn primitive_zero(value: &Value) -> bool {
    match value {
        Value::Float(n) => *n == 0.0,
        Value::Complex(n) => n.re == 0.0 && n.im == 0.0,
        Value::Bool(b) => !b,
        _ => false,
    }
}
fn sparse_list_data(value: &Value) -> Value {
    match value {
        Value::List(v) => Value::List(v.iter().map(sparse_list_data).collect()),
        Value::Tuple(v) => Value::Tuple(v.iter().map(sparse_list_data).collect()),
        v if primitive_zero(v) => Value::Int(0),
        v => v.clone(),
    }
}
fn pack(c: &Context, array: Array) -> Result<Value> {
    Ok(Value::Expr(native::pack(c, array)?))
}
fn arithmetic_result(c: &Context, array: Array, mutable: bool) -> Result<Value> {
    if array.shape.is_empty() && matches!(&array.storage, Storage::Sparse(v) if v.is_empty()) {
        if !mutable {
            return Err(value("arrays without shape need one scalar value"));
        }
        return Ok(Value::array_state(crate::objects::values::ArrayState {
            array,
            valueless: true,
            raw: None,
            raw_sparse: Default::default(),
            shape_value: None,
        }));
    }
    Ok(Value::Expr(native::pack_stored(c, array)?))
}
fn nested(data: &[Expr], shape: &[usize], offset: &mut usize) -> Value {
    if shape.is_empty() {
        let result = Value::expression(data[*offset].clone());
        *offset += 1;
        return result;
    }
    Value::List(
        (0..shape[0])
            .map(|_| nested(data, &shape[1..], offset))
            .collect(),
    )
}
mod access;
mod assignment;
mod callbacks;
mod construction;
mod equality;
mod immutable;
mod iteration;
mod mutable;

use access::get;
use access::raw_indices;
use assignment::set;
use callbacks::apply_callback;
pub(in crate::objects) use construction::construct;
use equality::equality;
pub(in crate::objects) use immutable::method;
use immutable::method_kind;
pub(in crate::objects) use iteration::iter_item;
pub(in crate::objects) use mutable::mutable_method;
