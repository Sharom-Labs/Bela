//! N1 descriptor-selected array payload and N2 compatibility codecs.
use std::sync::Arc;

use crate::arrays::ArrayValue;
use crate::{Ctx, Result, Value};
use bela_core::Error;
use bela_native_base::payload::{
    Attempt, CapabilityRequest, CapabilitySpec, CopyMemo, CopyMode, Exposure, Payload, PayloadSpec,
    PayloadType, Render, ValueProtocols,
};
use bela_tensor::array as ar;
use bela_tensor::array::snapshot::Snapshot;

fn data(p: &Payload) -> &ArrayValue {
    ARRAY.borrow(p).expect("array descriptor/token pair")
}

pub fn value(array: Arc<ArrayValue>) -> Value {
    ARRAY.value(array)
}

fn text(p: &Payload, _: Render) -> Result<String> {
    data(p).py_str()
}

fn truth(p: &Payload) -> Result<bool> {
    let a = data(p);
    Ok(!a.snapshot.valueless
        && ar::size(&a.snapshot.array.shape).map_err(Error::InvalidArgument)? != 0)
}

fn to_expr(p: &Payload, c: &Ctx<'_>) -> Result<Option<bela_core::Expr>> {
    let a = data(p);
    let ctx = c.core;
    if a.snapshot.valueless {
        return Err(
            Error::InvalidArgument("arrays without shape need one scalar value".into()).into(),
        );
    }
    let mut array = a.materialize(&crate::Ctx::new(ctx, &crate::NativeHost))?;
    match &mut array.storage {
        ar::Storage::Dense(cells) => {
            for cell in cells {
                *cell = ctx.import(cell)?;
            }
        }
        ar::Storage::Sparse(cells) => {
            for cell in cells.values_mut() {
                *cell = ctx.import(cell)?;
            }
        }
    }
    Ok(Some(ar::expr::pack_stored(ctx, array)?))
}

fn iterator(p: &Payload, _: &Ctx<'_>) -> Result<Value> {
    let array = ARRAY.retain_payload(p).expect("array token");
    let len = if array.snapshot.valueless {
        0
    } else {
        ar::size(&array.snapshot.array.shape).map_err(Error::InvalidArgument)?
    };
    let mut index = 0;
    Ok(Value::iter(move || {
        if index == len {
            return Ok(None);
        }
        let value = array.cell(index, false);
        index += 1;
        Ok(Some(value))
    }))
}

fn mro(p: &Payload) -> Vec<&'static str> {
    let array = data(p);
    let class = array.snapshot.class;
    let mut classes = vec![
        array.class_name(),
        if class.sparse() {
            "SparseNDimArray"
        } else {
            "DenseNDimArray"
        },
        if class.mutable() {
            "MutableNDimArray"
        } else {
            "ImmutableNDimArray"
        },
        "NDimArray",
    ];
    if !class.mutable() {
        classes.push("Basic");
    }
    classes
}

fn copy(p: &Payload, _: &Ctx<'_>, _: CopyMode, _: &mut CopyMemo) -> Result<Value> {
    // The previous array copy arm was the default Arc-preserving clone.
    Ok(Value::Payload(p.clone()))
}

static PROTOCOLS: ValueProtocols = ValueProtocols {
    mro: Some(mro),
    flags: bela_native_base::payload::ValueFlags::NATIVE_RESULT,
    type_name: |p| data(p).class_name(),
    class: |_| None,
    identity: |_| None,
    c_kind: |_| 25,
    render: |p, _, mode| text(p, mode),
    to_expr,
    truth: Some(|p, _| truth(p)),
    hash: None,
    compare: None,
    binary: None,
    unary: None,
    len: None,
    item: Some(|p, c, key| {
        let array = data(p);
        let current = crate::arrays::mutable::current(array);
        crate::indexed::item_snapshot(c, current.as_ref().unwrap_or(array), key)
    }),
    iter: Some(iterator),
    get_attr: Some(|p, _, name| {
        Ok(if name == "shape" {
            Attempt::Handled(Value::Tuple(
                data(p)
                    .snapshot
                    .array
                    .shape
                    .iter()
                    .map(|&n| Value::int_u64(n as u64))
                    .collect(),
            ))
        } else {
            Attempt::Declined
        })
    }),
    call_method: None,
    copy,
};

// A snapshot can retain raw None/Basic cells and a runtime source. Do not
// inherit the old closed-enum wildcard's unconditional detach permission.
fn primitive_root(value: &Value) -> bool {
    matches!(
        value,
        Value::None
            | Value::NotImplemented
            | Value::Bool(_)
            | Value::Int(_)
            | Value::Float(_)
            | Value::Str(_)
            | Value::Bytes(_)
            | Value::Expr(_)
    )
}

fn runtime_free(p: &Payload) -> bool {
    let array = data(p);
    if array.source.is_some() || !array.raw.values().all(primitive_root) {
        return false;
    }
    match array.live.get() {
        None => true,
        Some(state) => state
            .try_lock()
            .is_ok_and(|record| record.raw.values().all(primitive_root)),
    }
}

fn trace_unique(p: &Payload, visit: &mut dyn FnMut(&Value) -> bool) -> bool {
    let array = data(p);
    // A live record can be shared by distinct snapshots. Conservatively decline
    // collection instead of holding its mutex across the visitor or hiding roots.
    if array.live.get().is_some() {
        return false;
    }
    array.source.iter().chain(array.raw.values()).all(visit)
}

pub static ARRAY: PayloadType<ArrayValue> = PayloadType::new(PayloadSpec {
    stream: None,
    legacy_type_name: |p| Some(data(p).class_name()),
    key: "tensor.array.ArrayValue",
    exposure: Exposure::Public,
    protocols: &PROTOCOLS,
    legacy_mro: Some(mro),
    fallible_conversion: true,
    legacy_render: text,
    debug: |p, f| {
        let a = data(p);
        f.debug_tuple(a.class_name()).field(&a.snapshot).finish()
    },
    legacy_expr: |_| None,
    legacy_truth: Some(truth),
    context: |_, _| Ok(()),
    // The same allocation retains every live alias and source/raw root.
    runtime_free,
    trace_unique,
    clear_unique: None,
});

pub static SNAPSHOT: CapabilitySpec = CapabilitySpec {
    key: "tensor.array.snapshot",
    native: |_, v, _| {
        Ok(if ARRAY.get(v).is_some() {
            Attempt::Handled(v.clone())
        } else {
            Attempt::Declined
        })
    },
};

pub fn snapshot(c: &Ctx<'_>, value: &Value) -> Result<Option<Arc<ArrayValue>>> {
    if let Some(array) = ARRAY.retain(value) {
        return Ok(Some(array));
    }
    match c.host.capability(
        c.core,
        value,
        CapabilityRequest {
            spec: &SNAPSHOT,
            arguments: &[],
        },
    )? {
        Attempt::Declined => Ok(None),
        Attempt::Handled(value) => ARRAY
            .retain(&value)
            .map(Some)
            .ok_or_else(|| Error::Type("invalid array snapshot capability reply".into()).into()),
    }
}

pub fn array_of(ctx: &Ctx<'_>, value: &Value) -> Result<Arc<ArrayValue>> {
    if let Some(array) = ARRAY.retain(value) {
        if let Some(current) = crate::arrays::mutable::current(&array) {
            return Ok(Arc::new(current));
        }
        return Ok(array);
    }
    if let Some(array) = snapshot(ctx, value)? {
        return Ok(array);
    }
    if let Value::Expr(e) = value
        && ar::expr::is_array(e)
    {
        return Ok(Arc::new(ArrayValue {
            live: Default::default(),
            snapshot: Snapshot::from_packed(e)?,
            source: None,
            raw: Default::default(),
        }));
    }
    Err(Error::Type("expected an explicit array".into()).into())
}

/// Mechanical cell transport for the remaining legacy consumers. No typed
/// array, mathematical projection, or default Context crosses back.
pub static CELLS: CapabilitySpec = CapabilitySpec {
    key: "tensor.array.snapshot_cells",
    native: |c, v, _| {
        let array = array_of(c, v)?;
        let shape = array.snapshot.array.shape.clone();
        let len = ar::size(&shape).map_err(Error::InvalidArgument)?;
        Ok(Attempt::Handled(Value::Tuple(vec![
            Value::Tuple(
                shape
                    .into_iter()
                    .map(|n| Value::int_u64(n as u64))
                    .collect(),
            ),
            Value::List((0..len).map(|i| array.cell(i, false)).collect()),
        ])))
    },
};

pub static FROM_CELLS: CapabilitySpec = CapabilitySpec {
    key: "tensor.array.immutable_dense_cells",
    native: |c, v, args| {
        let Value::List(cells) = v else {
            return Err(Error::Type("array cells must be a list".into()).into());
        };
        let Some(Value::Tuple(shape)) = args.first() else {
            return Err(Error::Type("array shape must be a tuple".into()).into());
        };
        let shape = shape
            .iter()
            .map(|n| {
                usize::try_from(c.index_big(n, "array dimension")?)
                    .map_err(|_| Error::Overflow("array dimension is too large".into()).into())
            })
            .collect::<Result<Vec<_>>>()?;
        let mut raw = std::collections::BTreeMap::new();
        let mut nodes = Vec::new();
        for (i, value) in cells.iter().cloned().enumerate() {
            nodes.push(crate::arrays::normalize_cell(c, value, i, &mut raw)?);
        }
        let mut array = ArrayValue::from_cells(
            shape,
            nodes,
            None,
            ar::snapshot::Class::ImmutableDense,
            false,
        )?;
        array.raw = raw;
        Ok(Attempt::Handled(value(Arc::new(array))))
    },
};

pub static PACK_SNAPSHOT: CapabilitySpec = CapabilitySpec {
    key: "tensor.array.project_snapshot",
    native: |c, v, _| {
        Ok(if let Some(array) = ARRAY.get(v) {
            Attempt::Handled(Value::Expr(ar::expr::pack(
                c.core,
                array.snapshot.array.clone(),
            )?))
        } else {
            Attempt::Declined
        })
    },
};

/// Packed arrays keep their existing opaque kernel representation. Index
/// routing uses immutable owner metadata, not a runtime tensor dependency.
pub static EXPR_PROTOCOLS: ValueProtocols<bela_core::Expr> = ValueProtocols {
    mro: None,
    flags: bela_native_base::payload::ValueFlags::EMPTY,
    type_name: |e| {
        if matches!(e.node(), bela_core::Node::Opaque(c, _) if c.name() == "ImmutableSparseNDimArray")
        {
            "ImmutableSparseNDimArray"
        } else {
            "ImmutableDenseNDimArray"
        }
    },
    class: |_| None,
    identity: |_| None,
    c_kind: |_| 1,
    render: |e, _, mode| {
        Ok(match mode {
            Render::Str => e.to_string(),
            Render::Repr => bela_core::display::srepr(e),
        })
    },
    to_expr: |e, c| Ok(Some(c.core.import(e)?)),
    truth: None,
    hash: None,
    compare: None,
    binary: None,
    unary: None,
    len: None,
    item: Some(|e, c, key| crate::indexed::item(c, &Value::Expr(e.clone()), key)),
    iter: None,
    get_attr: None,
    call_method: None,
    copy: |e, _, _, _| Ok(Value::Expr(e.clone())),
};
