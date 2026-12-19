//! Explicit-array functionals: descriptor and mathematical policy shared by
//! both adapters. Host supplies storage capture and scalar/runtime protocols.
pub mod derivative;
pub mod methods;
pub use derivative::{DIFF, deferred_shape, evaluate_deferred};

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::arrays::{ArrayValue, normalize_cell, normalize_strict_cell};
use crate::op::pos;
use crate::{Args, Ctx, NativeError, Op, Result, Ty, Value};
use bela_core::Error;
use bela_tensor::array as ar;
use bela_tensor::array::Storage;
use bela_tensor::array::snapshot::Nested;
use bela_tensor::array::snapshot::Snapshot;

pub static RANK: Op = Op::method(
    "NDimArray.rank",
    "sympy.tensor.array.ndim_array.NDimArray.rank",
    "NDimArray",
    &[pos("self", Ty::Any)],
    Ty::Any,
    rank,
)
.borrow_objects();
pub static TOLIST: Op = Op::method(
    "NDimArray.tolist",
    "sympy.tensor.array.ndim_array.NDimArray.tolist",
    "NDimArray",
    &[pos("self", Ty::Any)],
    Ty::Any,
    tolist,
)
.borrow_objects();
pub static APPLYFUNC: Op = Op::method(
    "NDimArray.applyfunc",
    "sympy.tensor.array.ndim_array.NDimArray.applyfunc",
    "NDimArray",
    &[pos("self", Ty::Any), pos("f", Ty::Any)],
    Ty::Any,
    applyfunc,
)
.borrow_objects();

pub use bela_native_tensor_support::array_of;

fn rank(ctx: &Ctx<'_>, args: &Args) -> Result<Value> {
    Ok(Value::int_u64(
        array_of(ctx, &args.value(0))?.snapshot.rank() as u64,
    ))
}

fn list_value(nested: Nested<bela_core::Expr>, source: &ArrayValue, index: &mut usize) -> Value {
    match nested {
        Nested::Scalar(_) => {
            let value = source.cell(*index, false);
            *index += 1;
            value
        }
        Nested::List(values) => Value::List(
            values
                .into_iter()
                .map(|v| list_value(v, source, index))
                .collect(),
        ),
    }
}

fn tolist(ctx: &Ctx<'_>, args: &Args) -> Result<Value> {
    let array = array_of(ctx, &args.value(0))?;
    Ok(list_value(array.snapshot.tolist(ctx.core)?, &array, &mut 0))
}

/// Constructor flattening is shared policy; iterability/iteration itself is
/// a runtime protocol. Consume lazily so yield/coercion exceptions keep order.
fn flatten_result(
    ctx: &Ctx<'_>,
    value: Value,
    emit: &mut dyn FnMut(Value) -> Result<()>,
) -> Result<()> {
    if ctx.host.iterable(&value)? {
        let iterator = ctx.host.iterator(&value)?;
        while let Some(item) = ctx.host.next_object(&iterator)? {
            flatten_result(ctx, item, emit)?;
        }
        Ok(())
    } else {
        emit(value)
    }
}

fn map_length_error() -> NativeError {
    Error::Type("object of type 'map' has no len()".into()).into()
}

fn applyfunc(ctx: &Ctx<'_>, args: &Args) -> Result<Value> {
    let source = array_of(ctx, &args.value(0))?;
    let f = args.value(1);
    map_with_constructor(ctx, &source, Some(&f), |value| {
        if !ctx.host.is_callable(&f) {
            return Err(Error::Type(format!(
                "'{}' object is not callable",
                ctx.host.type_name(&f)
            ))
            .into());
        }
        ctx.host.array_callback(&f, vec![value])
    })
}

/// Default mapping is engine mathematics. A callback value remains raw until
/// its constructor actually needs a retained scalar expression.
pub fn map_values(
    ctx: &Ctx<'_>,
    source: &ArrayValue,
    f: impl FnMut(Value) -> Result<Value>,
) -> Result<Value> {
    map_with_constructor(ctx, source, None, f)
}

fn map_with_constructor(
    ctx: &Ctx<'_>,
    source: &ArrayValue,
    callback: Option<&Value>,
    mut f: impl FnMut(Value) -> Result<Value>,
) -> Result<Value> {
    let snapshot = &source.snapshot;
    let sparse = snapshot.class.sparse();
    let produced = ar::apply::sparse_map_values(
        ctx.core,
        &snapshot.array,
        &snapshot.order,
        |index, _| f(index.map_or_else(|| Value::Expr(ctx.core.zero()), |i| source.cell(i, false))),
        |value| ctx.host.eq(value, &Value::int(0)),
    )?;
    if let Some(original) = source
        .source
        .as_ref()
        .filter(|v| ctx.host.has_array_constructor(v))
    {
        let data = if let Some(produced) = produced {
            Value::Dict(
                produced
                    .into_iter()
                    .map(|(i, v)| (Value::int_u64(i as u64), v))
                    .collect(),
            )
        } else if let Some(callback) = callback {
            let source = source.clone();
            let n = if snapshot.valueless {
                0
            } else {
                ar::size(&snapshot.array.shape).map_err(Error::InvalidArgument)?
            };
            let mut i = 0;
            let iterator = Value::iter(move || {
                if i == n {
                    return Ok(None);
                }
                let v = source.cell(i, true);
                i += 1;
                Ok(Some(v))
            });
            ctx.host.mapping(callback, iterator)?
        } else {
            return Err(Error::Unsupported("mapped subclass without callable".into()).into());
        };
        return ctx.host.construct_array(
            original,
            data,
            if ctx.host.array_member_override(original, "shape") {
                ctx.host.get_attr(original, "shape")?
            } else {
                Value::Expr(
                    ctx.core.tuple(
                        &snapshot
                            .array
                            .shape
                            .iter()
                            .map(|n| ctx.core.integer(num_bigint::BigInt::from(*n)))
                            .collect::<Vec<_>>(),
                    )?,
                )
            },
        );
    }
    let mut raw = BTreeMap::new();
    let (storage, order) = if let Some(produced) = produced {
        if snapshot.array.shape.is_empty() && produced.len() != 1 && !snapshot.class.mutable() {
            return Err(Error::InvalidArgument(
                "arrays without shape need one scalar value".into(),
            )
            .into());
        }
        let mut values = BTreeMap::new();
        let mut order = Vec::new();
        for (i, value) in produced {
            let e = if snapshot.class.mutable() {
                // MutableSparseNDimArray(dict, shape) copies values verbatim.
                // Do not invoke sympification (or lose primitive provenance).
                let cached = value.as_expr().cloned().unwrap_or_else(|| ctx.core.zero());
                raw.insert(i, value);
                cached
            } else {
                normalize_cell(ctx, value, i, &mut raw)?
            };
            values.insert(i, e);
            order.push(i);
        }
        (Storage::Sparse(values), order)
    } else {
        let bad_flat_shape = (snapshot.array.shape.is_empty()
            && (sparse || !snapshot.class.mutable()))
            || (snapshot.array.shape == [0] && !snapshot.class.mutable());
        if bad_flat_shape {
            return Err(map_length_error());
        }
        let n = if snapshot.valueless {
            0
        } else {
            ar::size(&snapshot.array.shape).map_err(Error::InvalidArgument)?
        };
        let mut dense = Vec::new();
        let mut values = BTreeMap::new();
        let mut offset = 0;
        for i in 0..n {
            let value = f(source.cell(i, true))?;
            flatten_result(ctx, value, &mut |value| {
                let index = offset;
                offset += 1;
                if sparse && ctx.host.eq(&value, &Value::int(0))? {
                    return Ok(());
                }
                let e = if sparse {
                    normalize_strict_cell(ctx, value, index, &mut raw)?
                } else {
                    normalize_cell(ctx, value, index, &mut raw)?
                };
                if sparse {
                    values.insert(index, e);
                } else {
                    dense.push(e);
                }
                Ok(())
            })?;
        }
        if offset != n {
            return Err(Error::InvalidArgument(
                "Wrong number of elements for the given shape".into(),
            )
            .into());
        }
        if sparse {
            let order = values.keys().copied().collect();
            (Storage::Sparse(values), order)
        } else {
            (Storage::Dense(dense), vec![])
        }
    };
    let len = match &storage {
        Storage::Dense(v) => v.len(),
        Storage::Sparse(v) => v.len(),
    };
    let valueless = snapshot.array.shape.is_empty() && len == 0 && snapshot.class.mutable();
    let snapshot = Snapshot::checked(
        ar::Array {
            shape: snapshot.array.shape.clone(),
            storage,
        },
        order,
        snapshot.class,
        valueless,
    )?;
    Ok(bela_native_tensor_support::value(Arc::new(ArrayValue { live: Default::default(),
        snapshot,
        source: source.source.clone(),
        raw,
    })))
}
