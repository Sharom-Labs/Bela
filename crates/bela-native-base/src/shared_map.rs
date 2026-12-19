//! Engine-owned insertion-ordered mappings. Runtime hash/equality and value
//! finalizers are always invoked outside the state mutex.
use crate::{Host, Result, Value, shared::Shared};
use bela_core::{Context, Error};
#[derive(Clone, Debug)]
struct Entry {
    hash: i64,
    key: Value,
    value: Value,
    original_key: Option<Value>,
    original_value: Option<Value>,
}
#[derive(Clone)]
struct Key {
    hash: i64,
    key: Value,
    original_key: Option<Value>,
}
#[derive(Debug, Default)]
pub struct Mapping {
    entries: Vec<Entry>,
    structural_revision: u64,
}
pub type State = Shared<Mapping>;
pub fn new() -> State {
    Shared::new("Mapping", Mapping::default())
}
fn canonical(v: Value) -> Result<Value> {
    Ok(match v {
        Value::Expr(e) => {
            let target = Context::global();
            let imported = if target.owns(&e) {
                e
            } else if let Some(route) = crate::registry::expression_routes(&e)
                .iter()
                .find(|r| r.import.is_some())
            {
                (route.import.expect("selected owner import"))(target, &e)?
            } else {
                target.import(&e)?
            };
            Value::Expr(imported)
        }
        Value::Tuple(xs) => Value::Tuple(xs.into_iter().map(canonical).collect::<Result<_>>()?),
        v => v,
    })
}
fn snapshot(s: &State) -> Result<(u64, Vec<Key>)> {
    let g = s
        .lock()
        .map_err(|_| Error::Type("shared mapping poisoned".into()))?;
    Ok((
        g.structural_revision,
        g.entries
            .iter()
            .map(|e| Key {
                hash: e.hash,
                key: e.key.clone(),
                original_key: e.original_key.clone(),
            })
            .collect(),
    ))
}
fn data_snapshot(s: &State) -> Result<Vec<Entry>> {
    Ok(s.lock()
        .map_err(|_| Error::Type("shared mapping poisoned".into()))?
        .entries
        .clone())
}
fn key_hash(host: &(impl Host + ?Sized), key: &Value) -> Result<i64> {
    match key {
        Value::None if !host.runtime_mapping_keys() => Ok(0),
        Value::Tuple(xs) => Ok(bela_core::python_hash::tuple_hash_values(
            xs.iter()
                .map(|x| key_hash(host, x))
                .collect::<Result<Vec<_>>>()?,
        )),
        _ => host.hash_value(key),
    }
}
fn portable_key(v: &Value) -> bool {
    match v {
        Value::Foreign(_) => false,
        Value::Tuple(xs) => xs.iter().all(portable_key),
        _ => true,
    }
}
fn find(
    host: &(impl Host + ?Sized),
    entries: &[Key],
    hash: i64,
    key: &Value,
) -> Result<Option<usize>> {
    let native = portable_key(key);
    for (i, e) in entries.iter().enumerate() {
        let stored_native = portable_key(&e.key);
        // Builtin values have value semantics. Their equality is portable,
        // but a runtime's salted string/tuple hashes need not match C's.
        // Runtime-only keys keep their cached runtime hash and identity.
        let comparable = if native && stored_native {
            if host.runtime_mapping_keys() {
                let stored_hash = if e.original_key.is_some() {
                    e.hash
                } else {
                    host.hash_value(&e.key)?
                };
                stored_hash == hash
            } else {
                true
            }
        } else {
            if !host.runtime_mapping_keys() {
                return Err(Error::Type(
                    "runtime-only mapping key requires its runtime Host".into(),
                )
                .into());
            }
            let stored_hash = if stored_native && e.original_key.is_none() {
                host.hash_value(&e.key)?
            } else {
                e.hash
            };
            stored_hash == hash
        };
        let comparison_key = if host.runtime_mapping_keys() {
            e.original_key.as_ref().unwrap_or(&e.key)
        } else {
            &e.key
        };
        if comparable && (host.same_object(comparison_key, key) || host.eq(comparison_key, key)?) {
            return Ok(Some(i));
        }
    }
    Ok(None)
}
fn read(
    host: &(impl Host + ?Sized),
    s: &State,
    key: &Value,
    runtime: bool,
) -> Result<Option<Value>> {
    let key = canonical(key.clone())?;
    let hash = key_hash(host, &key)?;
    loop {
        let (revision, entries) = snapshot(s)?;
        let index = find(host, &entries, hash, &key)?;
        let result = {
            let g = s
                .lock()
                .map_err(|_| Error::Type("shared mapping poisoned".into()))?;
            if g.structural_revision != revision {
                continue;
            }
            index.map(|i| {
                if runtime {
                    g.entries[i]
                        .original_value
                        .clone()
                        .unwrap_or_else(|| g.entries[i].value.clone())
                } else {
                    g.entries[i].value.clone()
                }
            })
        };
        return Ok(result);
    }
}
pub fn get(host: &(impl Host + ?Sized), s: &State, key: &Value) -> Result<Option<Value>> {
    read(host, s, key, false)
}
pub fn set(host: &(impl Host + ?Sized), s: &State, key: Value, value: Value) -> Result<()> {
    set_with_origin(host, s, key, value, None, None)
}
pub fn set_with_origin(
    host: &(impl Host + ?Sized),
    s: &State,
    key: Value,
    value: Value,
    original_key: Option<Value>,
    original_value: Option<Value>,
) -> Result<()> {
    let key = canonical(key)?;
    let hash = key_hash(host, &key)?;
    loop {
        let (revision, entries) = snapshot(s)?;
        let index = find(host, &entries, hash, &key)?;
        let previous = {
            let mut g = s
                .lock()
                .map_err(|_| Error::Type("shared mapping poisoned".into()))?;
            if g.structural_revision != revision {
                continue;
            }
            if let Some(i) = index {
                Some((
                    std::mem::replace(&mut g.entries[i].value, value.clone()),
                    std::mem::replace(&mut g.entries[i].original_value, original_value.clone()),
                ))
            } else {
                g.structural_revision = g.structural_revision.wrapping_add(1);
                g.entries.push(Entry {
                    hash,
                    key: key.clone(),
                    value: value.clone(),
                    original_key: original_key.clone(),
                    original_value: original_value.clone(),
                });
                None
            }
        };
        drop(previous);
        return Ok(());
    }
}
pub fn remove(host: &(impl Host + ?Sized), s: &State, key: &Value) -> Result<Option<Value>> {
    let key = canonical(key.clone())?;
    let hash = key_hash(host, &key)?;
    loop {
        let (revision, entries) = snapshot(s)?;
        let Some(index) = find(host, &entries, hash, &key)? else {
            return Ok(None);
        };
        let removed = {
            let mut g = s
                .lock()
                .map_err(|_| Error::Type("shared mapping poisoned".into()))?;
            if g.structural_revision != revision {
                continue;
            }
            g.structural_revision = g.structural_revision.wrapping_add(1);
            g.entries.remove(index)
        };
        return Ok(Some(removed.value));
    }
}
pub fn items(s: &State) -> Result<Vec<(Value, Value)>> {
    Ok(data_snapshot(s)?
        .into_iter()
        .map(|e| (e.key, e.value))
        .collect())
}
pub fn len(s: &State) -> Result<usize> {
    Ok(s.lock()
        .map_err(|_| Error::Type("shared mapping poisoned".into()))?
        .entries
        .len())
}
pub fn clear(s: &State) -> Result<()> {
    let old = {
        let mut g = s
            .lock()
            .map_err(|_| Error::Type("shared mapping poisoned".into()))?;
        if !g.entries.is_empty() {
            g.structural_revision = g.structural_revision.wrapping_add(1);
        }
        std::mem::take(&mut g.entries)
    };
    drop(old);
    Ok(())
}
pub fn get_runtime(host: &(impl Host + ?Sized), s: &State, key: &Value) -> Result<Option<Value>> {
    read(host, s, key, true)
}
pub fn runtime_items(s: &State) -> Result<Vec<(Value, Value)>> {
    Ok(data_snapshot(s)?
        .into_iter()
        .map(|e| {
            (
                e.original_key.unwrap_or(e.key),
                e.original_value.unwrap_or(e.value),
            )
        })
        .collect())
}

/// Structural version, separate from value replacement for live iteration.
pub fn iteration(s: &State) -> Result<(u64, usize)> {
    let g = s
        .lock()
        .map_err(|_| Error::Type("shared mapping poisoned".into()))?;
    Ok((g.structural_revision, g.entries.len()))
}
pub fn iteration_key(s: &State, version: (u64, usize), index: usize) -> Result<Option<Value>> {
    Ok(iteration_entry_runtime(s, version, index, true)?.map(|(key, _)| key))
}

/// Read both fields under one version check. Value replacements do not change
/// the structural revision, so retained values/items views observe them.
pub fn iteration_entry(
    s: &State,
    version: (u64, usize),
    index: usize,
) -> Result<Option<(Value, Value)>> {
    iteration_entry_runtime(s, version, index, false)
}
pub fn iteration_entry_runtime(
    s: &State,
    version: (u64, usize),
    index: usize,
    runtime: bool,
) -> Result<Option<(Value, Value)>> {
    let g = s
        .lock()
        .map_err(|_| Error::Type("shared mapping poisoned".into()))?;
    if g.entries.len() != version.1 {
        return Err(Error::Runtime("dictionary changed size during iteration".into()).into());
    }
    if g.structural_revision != version.0 {
        return Err(Error::Runtime("dictionary keys changed during iteration".into()).into());
    }
    Ok(g.entries.get(index).map(|e| {
        (
            if runtime {
                e.original_key.clone().unwrap_or_else(|| e.key.clone())
            } else {
                e.key.clone()
            },
            if runtime {
                e.original_value.clone().unwrap_or_else(|| e.value.clone())
            } else {
                e.value.clone()
            },
        )
    }))
}
