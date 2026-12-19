//! Neutral retained builtin-container storage and origin transport.
//!
//! Origins transport builtin container data only, never mathematical methods.
//! They preserve caller-owned list/dict aliases. Standalone native containers
//! have no origin and require no interpreter. No origin or value finalizer runs
//! while the state mutex is held.
use std::sync::Arc;

use crate::{
    Result, Value,
    shared::{Shared, SharedObject},
};
use bela_core::Error;

pub trait Origin: Send + Sync + std::fmt::Debug {
    fn read(&self) -> Result<Value>;
    fn write(&self, value: &Value) -> Result<()>;
    fn object(&self) -> Value;
    /// Optional live builtin-data operations. Never default library math.
    fn item(&self, _index: &Value) -> Option<Result<Value>> {
        None
    }
    fn set_item(&self, _index: &Value, _value: &Value) -> Option<Result<()>> {
        None
    }
    fn mapping_iter(
        &self,
        _projection: crate::container_protocol::Projection,
    ) -> Option<Result<Value>> {
        None
    }
}

#[derive(Debug)]
pub struct Container {
    value: Value,
    origin: Option<Arc<dyn Origin>>,
}
pub type State = Shared<Container>;

/// Owner-selected legacy builtin-container names and protocol table.
pub struct Policy {
    pub list: &'static str,
    pub dict: &'static str,
    pub tuple: &'static str,
    pub protocols: &'static crate::protocols::Protocols,
}
// A Base-only table still owns genuine builtin data, without linking an area
// or inventing a mathematical fixture. The complete facade selects the original
// physics layout policy below via metadata, so its public names stay unchanged.
static BUILTINS: Policy = Policy {
    list: "list",
    dict: "dict",
    tuple: "tuple",
    protocols: &BUILTIN_PROTOCOLS,
};
static BUILTIN_PROTOCOLS: crate::protocols::Protocols = crate::protocols::Protocols {
    name: "owned_data",
    repr: Some(|object, _| {
        py_repr(
            &object
                .typed::<Container>()
                .ok_or_else(|| Error::Type("expected retained builtin data".into()))?,
        )
    }),
    len: Some(|object, c| {
        c.host.sequence_len(&read(
            &object
                .typed::<Container>()
                .ok_or_else(|| Error::Type("expected retained builtin data".into()))?,
        )?)
    }),
    iter: Some(|object, _| iter(object)),
    mapping_iter: Some(|object, _, projection| mapping_iter(object, projection)),
    ..crate::protocols::Protocols::EMPTY
};
fn policy() -> &'static Policy {
    static POLICY: std::sync::OnceLock<&'static Policy> = std::sync::OnceLock::new();
    POLICY.get_or_init(|| {
        let mut policies = crate::registry::extensions()
            .iter()
            .flat_map(|e| e.owned_containers);
        let policy = policies.next().copied().unwrap_or(&BUILTINS);
        assert!(
            policies.next().is_none(),
            "ambiguous owned-container policy"
        );
        policy
    })
}

pub fn new(value: Value) -> Result<State> {
    let kind = match &value {
        Value::List(_) => policy().list,
        Value::Dict(_) => policy().dict,
        Value::Tuple(_) => policy().tuple,
        _ => return Err(Error::Type("expected physics container data".into()).into()),
    };
    Ok(Shared::with_protocols(
        kind,
        policy().protocols,
        Container {
            value,
            origin: None,
        },
    ))
}

pub fn origin(state: &State) -> Result<Option<Arc<dyn Origin>>> {
    Ok(state
        .lock()
        .map_err(|_| Error::Type("physics data poisoned".into()))?
        .origin
        .clone())
}

pub fn attach(state: &State, origin: Arc<dyn Origin>) -> Result<()> {
    let previous = {
        let mut guard = state
            .lock()
            .map_err(|_| Error::Type("physics data poisoned".into()))?;
        guard.origin.replace(origin)
    };
    drop(previous);
    Ok(())
}

fn cache_graph() -> &'static std::sync::Mutex<()> {
    static GRAPH: std::sync::Mutex<()> = std::sync::Mutex::new(());
    &GRAPH
}
fn reaches(
    value: &Value,
    target: usize,
    seen: &mut std::collections::HashSet<usize>,
    held: &mut Vec<Value>,
) -> Result<bool> {
    match value {
        Value::Shared(object) => {
            let id = object.identity();
            if id == target {
                return Ok(true);
            }
            if !seen.insert(id) {
                return Ok(false);
            }
            if let Some(state) = object.typed::<Container>() {
                let cached = state
                    .lock()
                    .map_err(|_| Error::Type("physics data poisoned".into()))?
                    .value
                    .clone();
                let result = reaches(&cached, target, seen, held);
                held.push(cached);
                return result;
            }
            Ok(false)
        }
        Value::List(items) | Value::Tuple(items) => {
            for item in items {
                if reaches(item, target, seen, held)? {
                    return Ok(true);
                }
            }
            Ok(false)
        }
        Value::Dict(items) => {
            for (key, value) in items {
                if reaches(key, target, seen, held)? || reaches(value, target, seen, held)? {
                    return Ok(true);
                }
            }
            Ok(false)
        }
        _ => Ok(false),
    }
}
pub fn read(state: &State) -> Result<Value> {
    if let Some(origin) = origin(state)? {
        let value = origin.read()?;
        // Cache acyclic child owners to keep nested runtime views alive, but
        // never publish a native strong cycle. No runtime read/drop under the
        // graph lock; concurrent origin readers serialize only publication.
        let mut held = Vec::new();
        let graph = cache_graph()
            .lock()
            .map_err(|_| Error::Type("container graph poisoned".into()))?;
        let cached = if reaches(
            &value,
            state.object().identity(),
            &mut Default::default(),
            &mut held,
        )? {
            match &value {
                Value::List(_) => Value::List(vec![]),
                Value::Tuple(_) => Value::Tuple(vec![]),
                Value::Dict(_) => Value::Dict(vec![]),
                _ => unreachable!("container shape"),
            }
        } else {
            value.clone()
        };
        let previous = {
            let mut guard = state
                .lock()
                .map_err(|_| Error::Type("physics data poisoned".into()))?;
            std::mem::replace(&mut guard.value, cached)
        };
        drop(graph);
        drop((previous, held));
        return Ok(value);
    }
    Ok(state
        .lock()
        .map_err(|_| Error::Type("physics data poisoned".into()))?
        .value
        .clone())
}

pub fn write(state: &State, value: Value) -> Result<()> {
    if state.object().kind() == policy().tuple {
        return Err(Error::Type("physics tuples are immutable".into()).into());
    }
    if let Some(origin) = origin(state)? {
        return origin.write(&value);
    }
    let old = {
        let mut guard = state
            .lock()
            .map_err(|_| Error::Type("physics data poisoned".into()))?;
        if std::mem::discriminant(&guard.value) != std::mem::discriminant(&value) {
            return Err(Error::Type("physics container kind cannot change".into()).into());
        }
        std::mem::replace(&mut guard.value, value.clone())
    };
    drop(old);
    Ok(())
}

/// Own nested containers, leaving immutable tuple shape intact.
pub fn own(value: Value) -> Result<Value> {
    Ok(match value {
        Value::List(items) => Value::Shared(
            new(Value::List(
                items.into_iter().map(own).collect::<Result<_>>()?,
            ))?
            .object(),
        ),
        Value::Dict(items) => Value::Shared(
            new(Value::Dict(
                items
                    .into_iter()
                    .map(|(k, v)| Ok((k, own(v)?)))
                    .collect::<Result<_>>()?,
            ))?
            .object(),
        ),
        Value::Tuple(items) => Value::Shared(
            new(Value::Tuple(
                items.into_iter().map(own).collect::<Result<_>>()?,
            ))?
            .object(),
        ),
        value => value,
    })
}

/// The public builtin class of an owned container, without reading its data.
pub fn builtin_class(value: &Value) -> Option<&'static str> {
    let Value::Shared(object) = value else {
        return None;
    };
    object.typed::<Container>()?;
    let policy = policy();
    match object.kind() {
        kind if kind == policy.list => Some("list"),
        kind if kind == policy.dict => Some("dict"),
        kind if kind == policy.tuple => Some("tuple"),
        _ => None,
    }
}

pub fn projection(value: &Value) -> Result<Value> {
    if let Value::Shared(object) = value
        && let Some(state) = object.typed::<Container>()
    {
        read(&state)
    } else {
        Ok(value.clone())
    }
}

#[cfg(test)]
mod tests;

/// Clone portable container graphs, retaining repeated child aliases within
/// the copy but never retaining a mutable runtime origin from the input.
pub fn deep_copy(
    value: Value,
    memo: &mut std::collections::HashMap<usize, crate::shared::SharedObject>,
) -> Result<Value> {
    if let Value::Shared(object) = &value
        && let Some(state) = object.typed::<Container>()
    {
        if let Some(copied) = memo.get(&object.identity()) {
            return Ok(Value::Shared(copied.clone()));
        }
        let input = read(&state)?;
        let empty = match &input {
            Value::List(_) => Value::List(vec![]),
            Value::Dict(_) => Value::Dict(vec![]),
            Value::Tuple(_) => Value::Tuple(vec![]),
            _ => unreachable!("container payload"),
        };
        let copy = new(empty)?;
        memo.insert(object.identity(), copy.object());
        let copied = deep_copy(input, memo)?;
        copy.lock()
            .map_err(|_| Error::Type("physics data poisoned".into()))?
            .value = copied;
        return Ok(Value::Shared(copy.object()));
    }
    Ok(match value {
        Value::List(xs) => Value::List(
            xs.into_iter()
                .map(|x| deep_copy(x, memo))
                .collect::<Result<_>>()?,
        ),
        Value::Tuple(xs) => Value::Tuple(
            xs.into_iter()
                .map(|x| deep_copy(x, memo))
                .collect::<Result<_>>()?,
        ),
        Value::Dict(xs) => Value::Dict(
            xs.into_iter()
                .map(|(k, v)| Ok((deep_copy(k, memo)?, deep_copy(v, memo)?)))
                .collect::<Result<_>>()?,
        ),
        Value::Foreign(_) => {
            return Err(Error::Unsupported("deepcopy of runtime-only physics data".into()).into());
        }
        value => value,
    })
}

thread_local! {
    static RENDERING: std::cell::RefCell<std::collections::HashSet<usize>> =
        std::cell::RefCell::new(std::collections::HashSet::new());
}

/// Builtin container text without replacing its retained mutable handle.
/// A caller may create cycles through the value API, just as in Python.
pub fn py_repr(state: &State) -> Result<String> {
    let identity = state.object().identity();
    let inserted = RENDERING.with(|rendering| rendering.borrow_mut().insert(identity));
    if !inserted {
        return Ok(match state.object().kind() {
            kind if kind == policy().dict => "{...}",
            kind if kind == policy().tuple => "(...)",
            _ => "[...]",
        }
        .into());
    }
    struct Guard(usize);
    impl Drop for Guard {
        fn drop(&mut self) {
            RENDERING.with(|rendering| rendering.borrow_mut().remove(&self.0));
        }
    }
    let _guard = Guard(identity);
    read(state)?.py_repr()
}

#[cfg(test)]
mod repr_tests;

/// A physics list or tuple's live cursor (reads the retained storage at
/// each step: appends before exhaustion are seen, as a list iterator's); a
/// physics dict is not iterable this way.
pub fn iter(o: &SharedObject) -> crate::Result<Value> {
    if o.kind() != policy().list && o.kind() != policy().tuple {
        return Err(
            bela_core::Error::Type(format!("'{}' object is not iterable", o.kind())).into(),
        );
    }
    let state = o
        .typed::<crate::owned_data::Container>()
        .expect("physics data");
    let mut index = 0;
    let mut done = false;
    Ok(Value::iter(move || {
        if done {
            return Ok(None);
        }
        let value = crate::owned_data::read(&state)?;
        let (Value::List(items) | Value::Tuple(items)) = value else {
            return Err(bela_core::Error::Type("sequence storage changed kind".into()).into());
        };
        let item = items.get(index).cloned();
        if item.is_some() {
            index += 1
        } else {
            done = true
        }
        Ok(item)
    }))
}

/// A physics container's live mapping view, through its runtime origin
/// (none without one).
pub fn mapping_iter(
    o: &SharedObject,
    projection: crate::container_protocol::Projection,
) -> crate::Result<Value> {
    let state = o
        .typed::<crate::owned_data::Container>()
        .expect("physics data");
    if let Some(origin) = crate::owned_data::origin(&state)?
        && let Some(iterator) = origin.mapping_iter(projection)
    {
        return iterator;
    }
    Err(crate::container_protocol::no_mapping())
}
