//! Live engine storage of mutable standalone array handles. Functional results
//! remain snapshots; retained aliases share writes. The record is owned by the
//! value, not a process registry, and dies with its last alias.
use super::ArrayValue;
use crate::{Result, Value};
use std::sync::{Arc, Mutex, OnceLock};
use bela_tensor::array::{snapshot::Snapshot, storage_record::StorageRecord};

pub type Live = OnceLock<Arc<Mutex<StorageRecord<Value>>>>;
pub fn record(value: &ArrayValue) -> StorageRecord<Value> {
    if let Some(state) = value.live.get() {
        return state.lock().unwrap_or_else(|p| p.into_inner()).clone();
    }
    StorageRecord {
        a: value.snapshot.array.clone(),
        order: value.snapshot.order.clone(),
        valueless: value.snapshot.valueless,
        raw: value.raw.clone(),
    }
}
pub fn current(value: &ArrayValue) -> Option<ArrayValue> {
    let state = value.live.get()?;
    let record = state.lock().unwrap_or_else(|p| p.into_inner()).clone();
    // Dense codec snapshots have no insertion-order field. The live record
    // still keeps latent order for a later sparse constructor, as Python does.
    let order = if value.snapshot.class.sparse() {
        record.order.clone()
    } else {
        vec![]
    };
    Some(ArrayValue {
        snapshot: Snapshot {
            array: record.a,
            order,
            class: value.snapshot.class,
            valueless: record.valueless,
        },
        source: value.source.clone(),
        raw: record.raw,
        live: Default::default(),
    })
}
pub fn assign(
    ctx: &crate::Ctx<'_>,
    value: &ArrayValue,
    ids: Vec<usize>,
    values: Vec<bela_core::Expr>,
) -> Result<()> {
    if !value.snapshot.class.mutable() {
        return Err(bela_core::Error::Type("immutable N-dim array".into()).into());
    }
    let state = value.live.get_or_init(|| {
        Arc::new(Mutex::new(StorageRecord {
            a: value.snapshot.array.clone(),
            order: value.snapshot.order.clone(),
            valueless: value.snapshot.valueless,
            raw: value.raw.clone(),
        }))
    });
    let removed = state
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .assign(ctx.core, ids, values);
    // Displaced expressions and raw runtime cells can release user owners.
    // Drop them only after the record guard has gone away.
    drop(removed);
    Ok(())
}
