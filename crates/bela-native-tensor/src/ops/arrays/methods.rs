//! Functional explicit-array views, conversions and constructors.
use crate::arrays::ArrayValue;
use crate::op::{pos, varargs};
use crate::{Args, Ctx, MatrixClass, Op, Param, Result, Ty, Value};
use std::collections::BTreeMap;
use std::sync::Arc;
use bela_core::Error;
use bela_native_matrix_support as matrix_owner;
use bela_tensor::array as ar;
use bela_tensor::array::Array;
use bela_tensor::array::Storage;
use bela_tensor::array::snapshot::Class;
use bela_tensor::array::snapshot::Snapshot;
const SELF: Param = pos("self", Ty::Any);
macro_rules! unary {
 ($($s:ident,$class:literal,$module:literal,$name:literal,$k:expr;)*)=>{
 $(pub static $s:Op=Op::method(concat!($class,".",$name),concat!("sympy.tensor.array.",$module,".",$class,".",$name),$class,&[SELF],Ty::Any,$k).borrow_objects();)*
 };
}
unary! {
 TRANSPOSE,"NDimArray","ndim_array","transpose",transpose;
 DENSE_MATRIX,"DenseNDimArray","dense_ndim_array","tomatrix",matrix;
 SPARSE_MATRIX,"SparseNDimArray","sparse_ndim_array","tomatrix",matrix;
 DENSE_IMMUTABLE,"MutableDenseNDimArray","dense_ndim_array","as_immutable",|c,a|convert(c,a,false);
 SPARSE_IMMUTABLE,"MutableSparseNDimArray","sparse_ndim_array","as_immutable",|c,a|convert(c,a,false);
 DENSE_MUTABLE,"ImmutableDenseNDimArray","dense_ndim_array","as_mutable",|c,a|convert(c,a,true);
 SPARSE_MUTABLE,"ImmutableSparseNDimArray","sparse_ndim_array","as_mutable",|c,a|convert(c,a,true);
}
macro_rules! reshapes {
 ($($s:ident,$class:literal,$module:literal;)*)=>{
 $(pub static $s:Op=Op::method(concat!($class,".reshape"),concat!("sympy.tensor.array.",$module,".",$class,".reshape"),$class,&[SELF,varargs("newshape",Ty::Any)],Ty::Any,reshape).borrow_objects();)*
 };
}
reshapes! {DENSE_RESHAPE,"DenseNDimArray","dense_ndim_array";SPARSE_RESHAPE,"SparseNDimArray","sparse_ndim_array";}
macro_rules! zeros {
 ($($s:ident,$class:literal,$module:literal;)*)=>{
 $(pub static $s:Op=Op::method(concat!($class,".zeros"),concat!("sympy.tensor.array.",$module,".",$class,".zeros"),$class,&[pos("cls",Ty::Any),varargs("shape",Ty::Any)],Ty::Any,zeros).classmethod().borrow_objects();)*
 };
}
zeros! {DENSE_ZEROS,"DenseNDimArray","dense_ndim_array";SPARSE_ZEROS,"SparseNDimArray","sparse_ndim_array";}
fn value(message: impl Into<String>) -> crate::NativeError {
    Error::InvalidArgument(message.into()).into()
}
fn dims(c: &Ctx<'_>, values: &[Value]) -> Result<Vec<usize>> {
    values
        .iter()
        .map(|v| {
            let n = c.host.index_integer(v)?.to_i64().ok_or_else(|| {
                Error::Overflow("Python int too large to convert to C long".into())
            })?;
            usize::try_from(n).map_err(|_| value("negative dimension"))
        })
        .collect()
}
pub fn output(c: &Ctx<'_>, array: Array, class: Class, source: Option<Value>) -> Result<Value> {
    if let Some(original) = &source
        && c.host.has_array_constructor(original)
    {
        let data = match &array.storage {
            Storage::Dense(values) => {
                Value::List(values.iter().cloned().map(Value::Expr).collect())
            }
            Storage::Sparse(values) => Value::Dict(
                values
                    .iter()
                    .map(|(&i, e)| (Value::int_u64(i as u64), Value::Expr(e.clone())))
                    .collect(),
            ),
        };
        let shape = Value::Tuple(
            array
                .shape
                .iter()
                .map(|&i| Value::int_u64(i as u64))
                .collect(),
        );
        return c.host.construct_array(original, data, shape);
    }
    let order = match &array.storage {
        Storage::Sparse(v) => v.keys().copied().collect(),
        _ => vec![],
    };
    Ok(bela_native_tensor_support::value(Arc::new(ArrayValue {
        live: Default::default(),
        snapshot: Snapshot::checked(array, order, class, false)?,
        source,
        raw: BTreeMap::new(),
    })))
}
fn transpose(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let x = super::array_of(c, &a.value(0))?;
    if x.snapshot.array.shape.len() != 2 {
        return Err(value("array rank not 2"));
    }
    let array = ar::ops::permute(c.core, &x.materialize(c)?, &[1, 0])?;
    output(c, array, x.snapshot.class, x.source.clone())
}
fn matrix(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let x = super::array_of(c, &a.value(0))?;
    let array = x.materialize(c)?;
    if array.shape.len() != 2 {
        return Err(value("Dimensions must be of size of 2"));
    }
    let data = ar::expr::dense(c.core, &array)?;
    Ok(matrix_owner::values::from_arc(Arc::new((
        bela_core::matrix_data::Matrix::new(array.shape[0], array.shape[1], data),
        if x.snapshot.class.sparse() {
            MatrixClass::MutableSparse
        } else {
            MatrixClass::MutableDense
        },
    ))))
}
fn reshape(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let x = super::array_of(c, &a.value(0))?;
    let mut array = x.materialize(c)?;
    if a.varargs.is_empty() {
        return Err(Error::Type("reduce() of empty iterable with no initial value".into()).into());
    }
    let shape = dims(c, &a.varargs)?;
    let n = ar::size(&shape).map_err(value)?;
    let old = ar::size(&array.shape).map_err(value)?;
    if n != old {
        if x.snapshot.class.sparse() {
            return Err(
                Error::Type("can only concatenate str (not \"tuple\") to str".into()).into(),
            );
        }
        return Err(value(format!(
            "Expecting reshape size to {old} but got prod({}) = {n}",
            c.host.to_str(&Value::Tuple(a.varargs.clone()))?
        )));
    }
    array.shape = shape;
    output(c, array, x.snapshot.class, x.source.clone())
}
fn convert(c: &Ctx<'_>, a: &Args, mutable: bool) -> Result<Value> {
    let x = super::array_of(c, &a.value(0))?;
    if x.snapshot.valueless {
        return Err(value("arrays without shape need one scalar value"));
    }
    let class = match (x.snapshot.class.sparse(), mutable) {
        (true, true) => Class::MutableSparse,
        (true, false) => Class::ImmutableSparse,
        (false, true) => Class::MutableDense,
        (false, false) => Class::ImmutableDense,
    };
    output(c, x.materialize(c)?, class, None)
}
fn zeros(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let cls = a.value(0);
    let name = match &cls {
        Value::Class(name) | Value::Str(name) => name.to_string(),
        _ => c.string(&c.host.get_attr(&cls, "__name__")?, "cls")?,
    };
    let class = match name.as_str() {
        "MutableDenseNDimArray" => Class::MutableDense,
        "MutableSparseNDimArray" => Class::MutableSparse,
        "ImmutableSparseNDimArray" | "SparseNDimArray" => Class::ImmutableSparse,
        _ if name.contains("Sparse") => Class::ImmutableSparse,
        _ => Class::ImmutableDense,
    };
    let shape = dims(c, &a.varargs)?;
    let n = ar::size(&shape).map_err(value)?;
    let storage = if class.sparse() {
        Storage::Sparse(BTreeMap::new())
    } else {
        Storage::Dense(vec![c.core.zero(); n])
    };
    let result = output(c, Array { shape, storage }, class, None)?;
    if !matches!(
        name.as_str(),
        "DenseNDimArray"
            | "SparseNDimArray"
            | "MutableDenseNDimArray"
            | "MutableSparseNDimArray"
            | "ImmutableDenseNDimArray"
            | "ImmutableSparseNDimArray"
    ) {
        let x = super::array_of(c, &result)?;
        let shape = Value::Tuple(
            x.snapshot
                .array
                .shape
                .iter()
                .map(|&n| Value::int_u64(n as u64))
                .collect(),
        );
        let data = if name.contains("Sparse") {
            Value::Dict(vec![])
        } else {
            Value::List(vec![Value::int(0); n])
        };
        return c.call_value(&cls, vec![data, shape]);
    }
    Ok(result)
}
