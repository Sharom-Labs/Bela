//! Structural state transfer for C (contract A5, Q4): an engine object
//! graph as an in-memory, versioned record, and back. Not pickle: no byte
//! format, no persistence or security promise.
//!
//! `graph = (schema, nodes)`, `schema = 1`, `nodes` a tuple of
//! `(id, class_key, payload)`; node 0 is the root. Every value is tagged:
//! `("value", v)` for an immutable native value, `("tuple", (tagged, ...))`
//! for a tuple holding references, `("ref", id)` for another node, and
//! `("unset",)` for an unset slot. So a literal `('ref', 0)` tuple is
//! `("value", ('ref', 0))`. Payloads:
//!
//! - `builtins.list`: `(tagged, ...)`;
//! - `builtins.dict`, `collections.OrderedDict`: `((tagged key, tagged
//!   value), ...)` (any native key, so non-string instance-dict keys
//!   survive);
//! - `collections.defaultdict`: `(tagged default_factory, (tagged key,
//!   tagged value), ...)`;
//! - `builtins.set`, `builtins.frozenset`: `(tagged, ...)`;
//! - a registered class key: `(dict, slots, base, node)`: its `__dict__`
//!   (`("ref", id)`, the dict being its own node so `[a, vars(a)]` keeps its
//!   alias, or `("value", None)` without one), its slots in layout order,
//!   its builtin part (`("ref", id)` for a dict/list subclass, else
//!   `("value", None)`), and a Basic-backed instance's node (`("value", e)`
//!   or `("value", None)`).
//!
//! [`to_state`] is an independent snapshot (Hosted nodes are read through
//! their runtime, a Hosted instance by its *current* class). [`from_state`]
//! allocates every node first, running no constructor or reducer, then
//! fills them; internal aliases and cycles survive and nothing mutable is
//! shared with the source. Unknown class keys, an unsupported schema,
//! runtime-only (Foreign) or unregistered engine values anywhere, and
//! dangling, duplicate or missing ids are `TypeError`s.
use std::collections::HashMap;

use crate::{Ctx, Result, Value};
use bela_core::Error;

use super::{class, dict, instance, list, set};

pub const SCHEMA: i64 = 1;

fn type_error(message: impl Into<String>) -> crate::NativeError {
    Error::Type(message.into()).into()
}

fn tag(name: &str, v: Value) -> Value {
    Value::Tuple(vec![Value::str(name), v])
}

fn none() -> Value {
    tag("value", Value::None)
}

/// The engine graph reachable from `root`, as a schema-1 record.
pub fn to_state(c: &Ctx<'_>, root: &Value) -> Result<Value> {
    let mut walk = Walk::default();
    if walk.node_id(c, root)?.is_none() {
        return Err(type_error(
            "state transfer needs an engine list, dict, set or instance",
        ));
    }
    while let Some((id, value)) = walk.pending.pop() {
        let (key, payload) = walk.payload(c, &value)?;
        walk.nodes.push((id, key, payload));
    }
    walk.nodes.sort_by_key(|(id, _, _)| *id);
    let nodes = walk
        .nodes
        .into_iter()
        .map(|(id, key, payload)| {
            Value::Tuple(vec![Value::int(id as i64), Value::str(&key), payload])
        })
        .collect();
    Ok(Value::Tuple(vec![Value::int(SCHEMA), Value::Tuple(nodes)]))
}

#[derive(Default)]
struct Walk {
    ids: HashMap<usize, usize>,
    pending: Vec<(usize, Value)>,
    nodes: Vec<(usize, String, Value)>,
}

impl Walk {
    /// The node id of an engine node (allocating one), None for a leaf.
    fn node_id(&mut self, _c: &Ctx<'_>, v: &Value) -> Result<Option<usize>> {
        let Value::Shared(o) = v else {
            return Ok(None);
        };
        let node = list::of(v).is_some()
            || dict::of(v).is_some()
            || set::of(v).is_some()
            || instance::of(v).is_some();
        if !node {
            return Err(type_error(format!(
                "cannot transfer an engine '{}' value",
                o.kind()
            )));
        }
        let next = self.ids.len();
        let id = *self.ids.entry(o.identity()).or_insert(next);
        if id == next {
            self.pending.push((id, v.clone()));
        }
        Ok(Some(id))
    }

    fn tagged(&mut self, c: &Ctx<'_>, v: &Value) -> Result<Value> {
        if let Some(id) = self.node_id(c, v)? {
            return Ok(tag("ref", Value::int(id as i64)));
        }
        match v {
            Value::Foreign(_) => Err(type_error("cannot transfer a runtime object")),
            Value::Tuple(items) if items.iter().any(holds_node) => {
                let items = items
                    .iter()
                    .map(|x| self.tagged(c, x))
                    .collect::<Result<_>>()?;
                Ok(tag("tuple", Value::Tuple(items)))
            }
            Value::List(_) | Value::Dict(_) | Value::Set(_) | Value::FrozenSet(_) => Err(
                type_error("cannot transfer a snapshot container (adopt it first)"),
            ),
            Value::Tuple(items) => {
                for x in items {
                    leaf(x)?;
                }
                Ok(tag("value", v.clone()))
            }
            v => {
                leaf(v)?;
                Ok(tag("value", v.clone()))
            }
        }
    }

    fn payload(&mut self, c: &Ctx<'_>, v: &Value) -> Result<(String, Value)> {
        if let Some(l) = list::of(v) {
            let items = list::items(&l)?;
            let items = items
                .iter()
                .map(|x| self.tagged(c, x))
                .collect::<Result<_>>()?;
            return Ok(("builtins.list".into(), Value::Tuple(items)));
        }
        if let Some(d) = dict::of(v) {
            let flavor = dict::flavor(&d)?;
            let key = match flavor {
                dict::Flavor::Dict => "builtins.dict",
                dict::Flavor::OrderedDict => "collections.OrderedDict",
                dict::Flavor::DefaultDict => "collections.defaultdict",
            };
            let mut pairs = Vec::new();
            if flavor == dict::Flavor::DefaultDict {
                pairs.push(self.tagged(c, &dict::default_factory(&d)?)?);
            }
            for (k, x) in dict::items(c, &d)? {
                pairs.push(Value::Tuple(vec![self.tagged(c, &k)?, self.tagged(c, &x)?]));
            }
            return Ok((key.into(), Value::Tuple(pairs)));
        }
        if let Some(s) = set::of(v) {
            let key = match set::flavor(&s)? {
                set::Flavor::Set => "builtins.set",
                set::Flavor::FrozenSet => "builtins.frozenset",
            };
            let items = set::items(c, &s)?;
            let items = items
                .iter()
                .map(|x| self.tagged(c, x))
                .collect::<Result<_>>()?;
            return Ok((key.into(), Value::Tuple(items)));
        }
        let state = instance::of(v).expect("a node");
        match instance::split(&state)? {
            instance::Split::Native(_, spec, d) => {
                let dict = if instance::has_dict(spec) {
                    self.tagged(c, &Value::Shared(d.object()))?
                } else {
                    none()
                };
                let slots = instance::slots(&state)?
                    .iter()
                    .map(|s| match s {
                        Some(x) => self.tagged(c, x),
                        None => Ok(Value::Tuple(vec![Value::str("unset")])),
                    })
                    .collect::<Result<_>>()?;
                let base = match instance::base(v)? {
                    Some(b) => self.tagged(c, &b)?,
                    None => none(),
                };
                let node = match instance::node(&state)? {
                    Some(e) => tag("value", Value::Expr(e)),
                    None => none(),
                };
                Ok((
                    spec.key.into(),
                    Value::Tuple(vec![dict, Value::Tuple(slots), base, node]),
                ))
            }
            instance::Split::Hosted(view) => {
                // By its current class; its state read through its runtime.
                let class = view.class()?;
                let info = class.info()?;
                let key = format!("{}.{}", info.module, info.name);
                let spec = class::spec(&key)
                    .ok_or_else(|| type_error(format!("cannot transfer an instance of {key}")))?;
                let layout = class::layout(spec);
                if matches!(
                    layout,
                    class::Layout::DictSubclass
                        | class::Layout::ListSubclass
                        | class::Layout::TupleSubclass { .. }
                ) {
                    return Err(type_error(format!(
                        "cannot transfer a Python-backed {key} (a builtin subclass)"
                    )));
                }
                let dict = if instance::has_dict(spec) {
                    self.tagged(c, &view.get_attr("__dict__")?)?
                } else {
                    none()
                };
                let mut slots = Vec::new();
                for name in instance::slot_names(spec) {
                    slots.push(match view.get_attr(name) {
                        Ok(x) => self.tagged(c, &x)?,
                        Err(_) => Value::Tuple(vec![Value::str("unset")]),
                    });
                }
                let node = match view.node()? {
                    Some(e)
                        if matches!(
                            layout,
                            class::Layout::BasicBacked | class::Layout::BasicSlots { .. }
                        ) =>
                    {
                        tag("value", Value::Expr(e))
                    }
                    _ => none(),
                };
                Ok((
                    key,
                    Value::Tuple(vec![dict, Value::Tuple(slots), none(), node]),
                ))
            }
        }
    }
}

fn holds_node(v: &Value) -> bool {
    match v {
        Value::Shared(_) => true,
        Value::Tuple(items) => items.iter().any(holds_node),
        _ => false,
    }
}

/// A transferable leaf: an immutable native value.
fn leaf(v: &Value) -> Result<()> {
    match v {
        Value::Foreign(_) => Err(type_error("cannot transfer a runtime object")),
        Value::Shared(o) => Err(type_error(format!(
            "cannot transfer an engine '{}' value",
            o.kind()
        ))),
        Value::List(_) | Value::Dict(_) | Value::Set(_) | Value::FrozenSet(_) | Value::Iter(_) => {
            Err(type_error("cannot transfer a mutable snapshot or iterator"))
        }
        Value::Tuple(items) => items.iter().try_for_each(leaf),
        _ => Ok(()),
    }
}

/// One node of a record, parsed.
struct Parsed {
    key: String,
    payload: Vec<Value>,
}

fn items(v: &Value, what: &str) -> Result<Vec<Value>> {
    match v {
        Value::Tuple(items) | Value::List(items) => Ok(items.clone()),
        _ => Err(type_error(format!("state record: {what} must be a tuple"))),
    }
}

fn text(v: &Value, what: &str) -> Result<String> {
    match v {
        Value::Str(s) => Ok(s.to_string()),
        _ => Err(type_error(format!("state record: {what} must be a string"))),
    }
}

fn int(v: &Value, what: &str) -> Result<i64> {
    match v {
        Value::Int(i) => num_traits::ToPrimitive::to_i64(&i.to_big())
            .ok_or_else(|| type_error(format!("state record: {what} out of range"))),
        _ => Err(type_error(format!("state record: {what} must be an int"))),
    }
}

/// Rebuild the graph of a schema-1 record; returns the root.
pub fn from_state(c: &Ctx<'_>, graph: &Value) -> Result<Value> {
    let top = items(graph, "the graph")?;
    let [schema, nodes] = <[Value; 2]>::try_from(top)
        .map_err(|_| type_error("state record: expected (schema, nodes)"))?;
    if int(&schema, "the schema")? != SCHEMA {
        return Err(type_error("state record: unsupported schema version"));
    }
    let mut parsed: HashMap<usize, Parsed> = HashMap::new();
    for node in items(&nodes, "nodes")? {
        let [id, key, payload] = <[Value; 3]>::try_from(items(&node, "a node")?)
            .map_err(|_| type_error("state record: a node is (id, class_key, payload)"))?;
        let id = int(&id, "a node id")?;
        let id = usize::try_from(id).map_err(|_| type_error("state record: negative node id"))?;
        let entry = Parsed {
            key: text(&key, "a class key")?,
            payload: items(&payload, "a payload")?,
        };
        if parsed.insert(id, entry).is_some() {
            return Err(type_error(format!("state record: duplicate node id {id}")));
        }
    }
    if !parsed.contains_key(&0) {
        return Err(type_error("state record: no root node 0"));
    }
    // 1. Allocate every list, dict and instance, empty (no constructor).
    let mut built: HashMap<usize, Value> = HashMap::new();
    for (&id, p) in &parsed {
        let v = match p.key.as_str() {
            "builtins.list" => Value::Shared(list::new(Vec::new()).object()),
            "builtins.dict" => Value::Shared(dict::new(dict::Flavor::Dict).object()),
            "collections.OrderedDict" => {
                Value::Shared(dict::new(dict::Flavor::OrderedDict).object())
            }
            "collections.defaultdict" => Value::Shared(dict::new_default(Value::None).object()),
            "builtins.set" | "builtins.frozenset" => continue,
            key => {
                let spec = class::spec(key)
                    .ok_or_else(|| type_error(format!("state record: unknown class {key}")))?;
                let [_, _, _, node] = <[Value; 4]>::try_from(p.payload.clone()).map_err(|_| {
                    type_error("state record: an instance payload is (dict, slots, base, node)")
                })?;
                let node = match untag(&node)? {
                    Tagged::Value(Value::Expr(e)) => Some(e),
                    Tagged::Value(Value::None) => None,
                    _ => return Err(type_error("state record: a node must be an expression")),
                };
                let state = match node {
                    Some(e)
                        if matches!(
                            class::layout(spec),
                            class::Layout::BasicBacked | class::Layout::BasicSlots { .. }
                        ) =>
                    {
                        instance::new_basic(spec, spec.identity(), e)
                    }
                    Some(_) => return Err(type_error(format!("state record: {key} has no node"))),
                    None => instance::new(spec, spec.identity()),
                };
                Value::Shared(state.object())
            }
        };
        built.insert(id, v);
    }
    // 2. Sets, born with their items (frozensets in dependency order).
    loop {
        let mut progressed = false;
        let mut waiting = false;
        for (&id, p) in &parsed {
            let flavor = match p.key.as_str() {
                "builtins.set" => set::Flavor::Set,
                "builtins.frozenset" => set::Flavor::FrozenSet,
                _ => continue,
            };
            if built.contains_key(&id) {
                continue;
            }
            let resolved = p
                .payload
                .iter()
                .map(|x| resolve(x, &built, &parsed))
                .collect::<std::result::Result<Vec<_>, Pending>>();
            match resolved {
                Ok(items) => {
                    let s = set::from_items(c, flavor, items)?;
                    built.insert(id, Value::Shared(s.object()));
                    progressed = true;
                }
                Err(Pending::Waiting) => waiting = true,
                Err(Pending::Error(e)) => return Err(e),
            }
        }
        if !waiting {
            break;
        }
        if !progressed {
            return Err(type_error("state record: a cycle through sets"));
        }
    }
    let get = |x: &Value| resolve(x, &built, &parsed).map_err(Pending::into_error);
    // 3. Fill lists, dicts and instances.
    for (&id, p) in &parsed {
        let node = &built[&id];
        match p.key.as_str() {
            "builtins.list" => {
                let l = list::of(node).expect("a list");
                for x in &p.payload {
                    list::append(&l, get(x)?)?;
                }
            }
            "builtins.dict" | "collections.OrderedDict" | "collections.defaultdict" => {
                let d = dict::of(node).expect("a dict");
                let mut pairs = p.payload.as_slice();
                if p.key == "collections.defaultdict" {
                    let (factory, rest) = pairs.split_first().ok_or_else(|| {
                        type_error("state record: a defaultdict payload starts with its factory")
                    })?;
                    dict::set_default_factory(&d, get(factory)?)?;
                    pairs = rest;
                }
                for pair in pairs {
                    let [k, x] = <[Value; 2]>::try_from(items(pair, "a dict entry")?)
                        .map_err(|_| type_error("state record: a dict entry is (key, value)"))?;
                    dict::set_item(c, &d, get(&k)?, get(&x)?)?;
                }
            }
            "builtins.set" | "builtins.frozenset" => {}
            _ => {
                let state = instance::of(node).expect("an instance");
                let spec = instance::spec(&state)?;
                let [d, slots, base, _] =
                    <[Value; 4]>::try_from(p.payload.clone()).expect("checked");
                match get(&d)? {
                    Value::None => {}
                    v => {
                        let d = dict::of(&v).ok_or_else(|| {
                            type_error("state record: __dict__ must be a dict node")
                        })?;
                        if !instance::has_dict(spec) {
                            return Err(type_error(format!(
                                "state record: {} has no __dict__",
                                spec.key
                            )));
                        }
                        instance::set_dict(&state, d)?;
                    }
                }
                let slots = items(&slots, "slots")?;
                if slots.len() != instance::slot_names(spec).len() {
                    return Err(type_error(format!("state record: {} slot count", spec.key)));
                }
                for (i, s) in slots.iter().enumerate() {
                    let unset = matches!(s, Value::Tuple(t) if t.len() == 1 && matches!(&t[0], Value::Str(x) if &**x == "unset"));
                    let value = if unset { None } else { Some(get(s)?) };
                    drop(instance::set_slot(&state, i, value)?);
                }
                match get(&base)? {
                    Value::None => {}
                    b if instance::base(node)?.is_some() => {
                        let kind_ok = match class::layout(spec) {
                            class::Layout::DictSubclass => dict::of(&b).is_some(),
                            class::Layout::ListSubclass => list::of(&b).is_some(),
                            class::Layout::TupleSubclass { .. } => matches!(b, Value::Tuple(_)),
                            _ => false,
                        };
                        if !kind_ok {
                            return Err(type_error(
                                "state record: a builtin part of the wrong kind",
                            ));
                        }
                        instance::set_base(&state, b)?;
                    }
                    _ => {
                        return Err(type_error(format!(
                            "state record: {} has no builtin part",
                            spec.key
                        )));
                    }
                }
            }
        }
    }
    Ok(built[&0].clone())
}

enum Tagged {
    Value(Value),
    Ref(usize),
    Tuple(Vec<Value>),
}

fn untag(v: &Value) -> Result<Tagged> {
    let t = items(v, "a tagged value")?;
    match t.as_slice() {
        [Value::Str(s), x] if &**s == "value" => {
            leaf(x)?;
            Ok(Tagged::Value(x.clone()))
        }
        [Value::Str(s), x] if &**s == "ref" => {
            let id = int(x, "a reference")?;
            Ok(Tagged::Ref(usize::try_from(id).map_err(|_| {
                type_error("state record: negative reference")
            })?))
        }
        [Value::Str(s), x] if &**s == "tuple" => Ok(Tagged::Tuple(items(x, "a tuple")?)),
        _ => Err(type_error(
            "state record: a value is ('value', v), ('ref', id) or ('tuple', items)",
        )),
    }
}

enum Pending {
    Waiting,
    Error(crate::NativeError),
}
impl Pending {
    fn into_error(self) -> crate::NativeError {
        match self {
            Pending::Error(e) => e,
            Pending::Waiting => type_error("state record: unresolved reference"),
        }
    }
}
impl From<crate::NativeError> for Pending {
    fn from(e: crate::NativeError) -> Self {
        Pending::Error(e)
    }
}

fn resolve(
    v: &Value,
    built: &HashMap<usize, Value>,
    parsed: &HashMap<usize, Parsed>,
) -> std::result::Result<Value, Pending> {
    match untag(v)? {
        Tagged::Value(x) => Ok(x),
        Tagged::Ref(id) => match built.get(&id) {
            Some(x) => Ok(x.clone()),
            None if parsed.contains_key(&id) => Err(Pending::Waiting),
            None => Err(Pending::Error(type_error(format!(
                "state record: dangling reference {id}"
            )))),
        },
        Tagged::Tuple(xs) => Ok(Value::Tuple(
            xs.iter()
                .map(|x| resolve(x, built, parsed))
                .collect::<std::result::Result<_, _>>()?,
        )),
    }
}
