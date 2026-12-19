//! Export of a native component to a runtime, published atomically
//! (contract A2.3).
//!
//! 1. Collect every Native list/dict reachable from the root, snapshotting
//!    each node's `generation` and items (Hosted nodes are leaves).
//! 2. Build one private runtime candidate per node: all empty first, then
//!    filled, child references replaced by their candidates.
//! 3. Reserve every node in ascending identity order, checking its `generation`;
//!    then swap all of them to Hosted, or release and retry.
//!
//! No published node can point at a losing candidate; a failed build
//! publishes nothing. Displaced entries and losing candidates are dropped
//! after every lock is released.
use std::collections::HashMap;
use std::sync::Arc;

use crate::shared::SharedObject;
use crate::{Ctx, Result, Value};
use bela_core::Error;

use super::{Store, dict, list, poisoned};

/// A runtime's constructor of private candidates (the Python adapter's).
pub trait Builder {
    /// Whether the runtime object of the engine expression `key` hashes
    /// and compares with the engine's own `__hash__`/`__eq__` (no override
    /// along its runtime class's MRO), so inserting it into a candidate
    /// runs no user code (contract A2.4, decision G12). No by default.
    fn native_key(&mut self, _key: &Value) -> Result<bool> {
        Ok(false)
    }
    fn list(&mut self) -> Result<Arc<dyn list::HostList>>;
    fn dict(&mut self, flavor: dict::Flavor) -> Result<Arc<dyn dict::HostMap>>;
    /// `set()` / `set(items)` / `frozenset(items)`: a set is born with its
    /// items (a frozenset cannot be filled later).
    fn set(
        &mut self,
        _flavor: super::set::Flavor,
        _items: Option<Value>,
    ) -> Result<Arc<dyn super::set::HostSet>> {
        Err(Error::Unsupported("this runtime has no sets".into()).into())
    }
    /// Fill a mutable set after every instance's fields have been installed.
    /// Marked keys must prove a descriptor-declared, already populated integer
    /// hash cache, without adopting a candidate. Reject hash collisions involving
    /// such keys before inserting anything: their equality may call user code.
    /// Unmarked keys have passed the ordinary A2.4/G12 checks.
    fn fill_cached_set(
        &mut self,
        _view: &Arc<dyn super::set::HostSet>,
        _items: Vec<(Value, Option<&'static crate::Op>)>,
    ) -> Result<()> {
        Err(Error::Unsupported("this runtime has no cached-key set publication".into()).into())
    }
    /// Project an immutable native bound method/lexical function after its
    /// receiver/captures have been replaced by private component candidates.
    /// Prepare (but do not publish) any weak identity-cache entry here.
    fn callable(&mut self, _node: &SharedObject, _rebound: Value) -> Result<Value> {
        Err(Error::Unsupported("this runtime has no callable projections".into()).into())
    }
    /// A private, empty instance of `spec` (its runtime class: the native
    /// class's view, or the retained runtime subclass), not initialized.
    fn instance(
        &mut self,
        _spec: &'static super::class::ClassSpec,
        _class: &crate::class_identity::Class,
    ) -> Result<Arc<dyn super::instance::HostView>> {
        Err(Error::Unsupported("this runtime has no instance views".into()).into())
    }
    /// A private instance of a Basic-backed class on `node`'s arguments
    /// (`Basic.__new__(cls, *args)`: no class `__new__`, no `__init__`).
    fn basic_instance(
        &mut self,
        _spec: &'static super::class::ClassSpec,
        _class: &crate::class_identity::Class,
        _node: bela_core::Expr,
    ) -> Result<Arc<dyn super::instance::HostView>> {
        Err(Error::Unsupported("this runtime has no Basic-backed views".into()).into())
    }
    /// A private instance of a Basic-backed class on its exact arguments
    /// (`Basic.__new__(cls, *args)` with non-`Basic` arguments, A7.3b):
    /// immutable native values and expressions only.
    fn basic_instance_args(
        &mut self,
        _spec: &'static super::class::ClassSpec,
        _class: &crate::class_identity::Class,
        _args: Vec<Value>,
    ) -> Result<Arc<dyn super::instance::HostView>> {
        Err(Error::Unsupported("this runtime has no Basic-backed views".into()).into())
    }
    /// A private instance of a `tuple` subclass born with `items`
    /// (`tuple.__new__(cls, items)`: no class `__new__`, no `__init__`;
    /// A7.3c). Items are candidates or immutable values.
    fn tuple_instance(
        &mut self,
        _spec: &'static super::class::ClassSpec,
        _class: &crate::class_identity::Class,
        _items: Vec<Value>,
    ) -> Result<Arc<dyn super::instance::HostView>> {
        Err(Error::Unsupported("this runtime has no tuple subclasses".into()).into())
    }
    /// Make `dict` (a candidate dict) the candidate view's `__dict__`:
    /// representation, not `__init__` or per-field `setattr`.
    fn install_dict(
        &mut self,
        _view: &Arc<dyn super::instance::HostView>,
        _dict: &Value,
    ) -> Result<()> {
        Err(Error::Unsupported("this runtime has no instance views".into()).into())
    }
    /// The builtin part of a `dict` subclass candidate: whole operations on
    /// `view` through the genuine `dict` methods (`dict.__setitem__(view,
    /// k, v)`, never an override).
    fn builtin_dict(
        &mut self,
        _view: &Arc<dyn super::instance::HostView>,
    ) -> Result<Arc<dyn dict::HostMap>> {
        Err(Error::Unsupported("this runtime has no builtin subclasses".into()).into())
    }
    /// The builtin part of a `list` subclass candidate, likewise.
    fn builtin_list(
        &mut self,
        _view: &Arc<dyn super::instance::HostView>,
    ) -> Result<Arc<dyn list::HostList>> {
        Err(Error::Unsupported("this runtime has no builtin subclasses".into()).into())
    }
    /// Fill a `dict`/`list` subclass candidate's builtin part
    /// (`dict.__setitem__` / `list.append`, never an overridden method):
    /// `items` is a `Value::Dict` or `Value::List` of candidate values.
    fn install_items(
        &mut self,
        _view: &Arc<dyn super::instance::HostView>,
        _items: Value,
    ) -> Result<()> {
        Err(Error::Unsupported("this runtime has no builtin subclasses".into()).into())
    }
    /// Set the candidate view's slots (representation: the slot member
    /// descriptors, not a user `__setattr__`).
    fn install_slots(
        &mut self,
        _view: &Arc<dyn super::instance::HostView>,
        _slots: &[(&'static str, Value)],
    ) -> Result<()> {
        Err(Error::Unsupported("this runtime has no instance views".into()).into())
    }
    /// Record a published node in the runtime's adoption registry. Called
    /// while every component node is locked (lock order: component nodes,
    /// then the registry), so it must be infallible, callback-free native
    /// bookkeeping; anything fallible is prepared when the candidate is built.
    fn publish(&mut self, node: &SharedObject, object: &Value);
}

enum Snapshot {
    // These carriers are immutable after construction. Their referenced state
    // nodes participate in the same component/generation check.
    Bound(Value, &'static crate::Op),
    Function(super::callable::Function),
    List(list::State, Vec<Value>),
    /// A dict: its flavor, items and (a `defaultdict`'s) factory.
    Dict(dict::State, dict::Flavor, Vec<(Value, Value)>, Value),
    Set(super::set::State, super::set::Flavor, Vec<Value>),
    Instance(
        super::instance::State,
        &'static super::class::ClassSpec,
        crate::class_identity::Class,
        Value,
        Vec<Option<Value>>,
    ),
}

struct Node {
    object: SharedObject,
    generation: u64,
    snapshot: Snapshot,
}
enum Candidate {
    Callable(Value),
    List(Arc<dyn list::HostList>),
    Dict(Arc<dyn dict::HostMap>),
    Set(Arc<dyn super::set::HostSet>),
    Instance(Arc<dyn super::instance::HostView>),
}
impl Candidate {
    fn object(&self) -> Result<Value> {
        match self {
            Candidate::Callable(value) => Ok(value.clone()),
            Candidate::List(h) => h.object(),
            Candidate::Dict(h) => h.object(),
            Candidate::Set(h) => h.object(),
            Candidate::Instance(h) => h.object(),
        }
    }
}

/// A Hosted leaf met during collection: its store, whose runtime object is
/// resolved only after every node lock is released.
enum Leaf {
    List(Arc<dyn list::HostList>),
    Dict(Arc<dyn dict::HostMap>),
    Set(Arc<dyn super::set::HostSet>),
    Instance(Arc<dyn super::instance::HostView>),
}
impl Leaf {
    fn object(&self) -> Result<Value> {
        match self {
            Leaf::List(h) => h.object(),
            Leaf::Dict(h) => h.object(),
            Leaf::Set(h) => h.object(),
            Leaf::Instance(h) => h.object(),
        }
    }
}

thread_local! {
    /// Test failpoint between build and commit (A8 rows 26 and 36).
    pub static BEFORE_COMMIT: std::cell::RefCell<Option<Box<dyn FnMut()>>> =
        const { std::cell::RefCell::new(None) };
}

/// Export `root` (an engine list or dict) and return its runtime object.
pub fn export(c: &Ctx<'_>, root: &Value) -> Result<Value> {
    let mut builder = c.host.container_builder()?;
    loop {
        let (nodes, leaves) = collect(root)?;
        // Runtime objects are resolved with no node lock held (A1.3).
        let hosted = leaves
            .into_iter()
            .map(|(id, leaf)| Ok((id, leaf.object()?)))
            .collect::<Result<HashMap<_, _>>>()?;
        let Some(&root_index) = nodes_index(&nodes).get(&identity(root)?) else {
            // The root was already hosted.
            return hosted
                .get(&identity(root)?)
                .cloned()
                .ok_or_else(|| Error::Type("not an engine container".into()).into());
        };
        // Everything fallible (candidates and their runtime objects) is
        // prepared before the commit's first swap.
        let (candidates, objects) = build(&mut *builder, &nodes, &hosted)?;
        BEFORE_COMMIT.with(|hook| {
            if let Some(hook) = hook.borrow_mut().as_mut() {
                hook()
            }
        });
        if let Some(displaced) = commit(&nodes, &candidates, &objects, &mut *builder)? {
            // Old entries' finalizers run only now, with every lock released.
            drop(displaced);
            return Ok(objects[root_index].clone());
        }
        // Retry: candidates are dropped here, with no lock held.
    }
}

fn identity(value: &Value) -> Result<usize> {
    match value {
        Value::Shared(o) => Ok(o.identity()),
        _ => Err(Error::Type("not an engine container".into()).into()),
    }
}

fn nodes_index(nodes: &[Node]) -> HashMap<usize, usize> {
    nodes
        .iter()
        .enumerate()
        .map(|(i, n)| (n.object.identity(), i))
        .collect()
}

/// Every Native node reachable from `root`, and the runtime objects of the
/// Hosted leaves met on the way.
fn collect(root: &Value) -> Result<(Vec<Node>, HashMap<usize, Leaf>)> {
    let mut nodes = Vec::new();
    let mut hosted = HashMap::new();
    let mut seen = std::collections::HashSet::new();
    let mut pending = vec![root.clone()];
    while let Some(value) = pending.pop() {
        let Value::Shared(object) = &value else {
            // Immutable and snapshot carriers can hold engine references:
            // their contents belong to the component too.
            match &value {
                Value::Tuple(items)
                | Value::List(items)
                | Value::Set(items)
                | Value::FrozenSet(items) => pending.extend(items.iter().cloned()),
                Value::Dict(items) => {
                    for (k, v) in items {
                        pending.push(k.clone());
                        pending.push(v.clone());
                    }
                }
                _ => {}
            }
            continue;
        };
        if !seen.insert(object.identity()) {
            continue;
        }
        if let Some(owner) = super::instance::part_owner(&value) {
            // A builtin part travels with its instance.
            pending.push(owner);
        }
        if let Some(state) = list::of(&value) {
            let guard = state.lock().map_err(poisoned)?;
            match &guard.store {
                Store::Hosted(h) => {
                    hosted.insert(object.identity(), Leaf::List(h.clone()));
                }
                Store::Native(items) => {
                    pending.extend(items.iter().cloned());
                    let generation = guard.gate.generation;
                    let items = items.clone();
                    drop(guard);
                    nodes.push(Node {
                        object: object.clone(),
                        generation,
                        snapshot: Snapshot::List(state.clone(), items),
                    });
                }
            }
        } else if let Some(state) = dict::of(&value) {
            let guard = state.lock().map_err(poisoned)?;
            match &guard.store {
                Store::Hosted(h) => {
                    hosted.insert(object.identity(), Leaf::Dict(h.clone()));
                }
                Store::Native(_) if guard.gate.live_iterators > 0 => {
                    drop(guard);
                    return Err(Error::Runtime(
                        "cannot publish a dict while a native iterator over it is live".into(),
                    )
                    .into());
                }
                Store::Native(entries) => {
                    let items = entries.items();
                    // A2.4: a natively created dict may hold keys outside the
                    // publishable domain (G12: export-safe values and engine
                    // expressions); it is not exported (no key conversion
                    // that could run runtime code).
                    if let Some((k, _)) = items.iter().find(|(k, _)| !super::key::publishable(k)) {
                        // A callback-free placeholder, built after unlocking:
                        // a key's repr could re-enter this very dict.
                        let kind = match k {
                            Value::Shared(o) => o.kind(),
                            k => k.builtin_type_name().unwrap_or("runtime"),
                        };
                        drop(guard);
                        return Err(Error::Type(format!(
                            "cannot export a natively created dict with a '{kind}' key"
                        ))
                        .into());
                    }
                    for (k, v) in &items {
                        pending.push(k.clone());
                        pending.push(v.clone());
                    }
                    let (generation, flavor) = (guard.gate.generation, guard.flavor);
                    let factory = guard.factory.clone();
                    drop(guard);
                    pending.push(factory.clone());
                    nodes.push(Node {
                        object: object.clone(),
                        generation,
                        snapshot: Snapshot::Dict(state.clone(), flavor, items, factory),
                    });
                }
            }
        } else if let Some(state) = super::set::of(&value) {
            let guard = state.lock().map_err(poisoned)?;
            match &guard.store {
                Store::Hosted(h) => {
                    hosted.insert(object.identity(), Leaf::Set(h.clone()));
                }
                Store::Native(_) if guard.gate.live_iterators > 0 => {
                    drop(guard);
                    return Err(Error::Runtime(
                        "cannot publish a set while a native iterator over it is live".into(),
                    )
                    .into());
                }
                Store::Native(table) => {
                    let items: Vec<Value> = table.iter().map(|k| k.0.clone()).collect();
                    let (generation, flavor) = (guard.gate.generation, guard.flavor);
                    drop(guard);
                    // A runtime set hashes its elements while it is built:
                    // only callback-free elements (the export-safe values
                    // and Native-born frozensets of them) may be exported,
                    // so no user hash or eq runs on a provisional candidate.
                    if let Some(bad) = items.iter().find(|v| {
                        !set_element_safe(v)
                            && !(flavor == super::set::Flavor::Set
                                && cached_set_operation(v).is_some())
                    }) {
                        let kind = match bad {
                            Value::Shared(o) => o.kind(),
                            v => v.builtin_type_name().unwrap_or("runtime"),
                        };
                        return Err(Error::Type(format!(
                            "cannot export a natively created set with a '{kind}' element"
                        ))
                        .into());
                    }
                    pending.extend(items.iter().cloned());
                    nodes.push(Node {
                        object: object.clone(),
                        generation,
                        snapshot: Snapshot::Set(state.clone(), flavor, items),
                    });
                }
            }
        } else if let Some(state) = super::instance::of(&value) {
            let guard = state.lock().map_err(poisoned)?;
            match &guard.store {
                Store::Hosted(v) => {
                    hosted.insert(object.identity(), Leaf::Instance(v.clone()));
                }
                Store::Native(n) => {
                    let spec = guard.spec;
                    // A slotted class without `__dict__` exports its slots only.
                    let dict = if super::instance::has_dict(spec) {
                        Value::Shared(n.dict.object())
                    } else {
                        Value::None
                    };
                    let (generation, class, slots, base) = (
                        guard.gate.generation,
                        n.class.clone(),
                        n.slots.clone(),
                        n.base.clone(),
                    );
                    // Exact Basic arguments (A7.3b) are in the component:
                    // a list argument is built before its instance.
                    let raw = n.raw_args.as_ref().map(|args| args.to_vec());
                    drop(guard);
                    pending.extend(raw.into_iter().flatten());
                    // A builtin subclass's items are a component node of
                    // their own (validated, locked and swapped with the
                    // rest); its candidate is the instance's view itself.
                    if let Some(b) = &base {
                        pending.push(b.clone());
                    }
                    if !matches!(dict, Value::None) {
                        pending.push(dict.clone());
                    }
                    pending.extend(slots.iter().flatten().cloned());
                    nodes.push(Node {
                        object: object.clone(),
                        generation,
                        snapshot: Snapshot::Instance(state.clone(), spec, class, dict, slots),
                    });
                }
            }
        } else if let Some((receiver, operation)) = super::callable::of(&value) {
            pending.push(receiver.clone());
            nodes.push(Node {
                object: object.clone(),
                generation: 0,
                snapshot: Snapshot::Bound(receiver, operation),
            });
        } else if let Some(function) = super::callable::function_of(&value) {
            pending.push(function.captures.clone());
            pending.extend(function.defaults.iter().cloned());
            nodes.push(Node {
                object: object.clone(),
                generation: 0,
                snapshot: Snapshot::Function(function),
            });
        }
    }
    Ok((nodes, hosted))
}

fn build(
    builder: &mut dyn Builder,
    nodes: &[Node],
    hosted: &HashMap<usize, Value>,
) -> Result<(Vec<Candidate>, Vec<Value>)> {
    let index = nodes_index(nodes);
    let mut candidates: Vec<Option<Candidate>> = Vec::with_capacity(nodes.len());
    let mut objects: Vec<Option<Value>> = Vec::with_capacity(nodes.len());
    // Builtin parts of instances in this component: part index → its
    // instance's index (the part's candidate is that instance's view).
    let mut parts: HashMap<usize, usize> = HashMap::new();
    for (i, node) in nodes.iter().enumerate() {
        if let Snapshot::Instance(state, ..) = &node.snapshot
            && let Some(part) = super::instance::base(&Value::Shared(state.object()))?
            && let Value::Shared(p) = &part
            && let Some(&j) = index.get(&p.identity())
        {
            parts.insert(j, i);
        }
    }
    // 1. Every list, dict and instance, empty.
    for (i, node) in nodes.iter().enumerate() {
        if parts.contains_key(&i) {
            candidates.push(None);
            objects.push(None);
            continue;
        }
        let candidate = match &node.snapshot {
            Snapshot::List(..) => Some(Candidate::List(builder.list()?)),
            Snapshot::Dict(_, flavor, ..) => Some(Candidate::Dict(builder.dict(*flavor)?)),
            Snapshot::Instance(state, spec, class, _, _) => {
                if born_with(state)?.is_some() {
                    // Born with its arguments, after them (step 2).
                    None
                } else {
                    Some(Candidate::Instance(match super::instance::node(state)? {
                        Some(node) => builder.basic_instance(spec, class, node)?,
                        None => builder.instance(spec, class)?,
                    }))
                }
            }
            Snapshot::Set(_, super::set::Flavor::Set, items)
                if items.iter().any(|v| cached_set_operation(v).is_some()) =>
            {
                Some(Candidate::Set(builder.set(super::set::Flavor::Set, None)?))
            }
            Snapshot::Set(..) | Snapshot::Bound(..) | Snapshot::Function(..) => None,
        };
        objects.push(candidate.as_ref().map(Candidate::object).transpose()?);
        candidates.push(candidate);
    }
    // 1b. Builtin parts: their instance's view, through the genuine
    //     builtin methods (never the subclass's overrides).
    for (&part, &owner) in &parts {
        let Some(Candidate::Instance(view)) = &candidates[owner] else {
            unreachable!("a builtin part's owner is an instance")
        };
        let view = view.clone();
        let candidate = match &nodes[part].snapshot {
            Snapshot::Dict(..) => Candidate::Dict(builder.builtin_dict(&view)?),
            Snapshot::List(..) => Candidate::List(builder.builtin_list(&view)?),
            _ => unreachable!("a builtin part is a dict or a list"),
        };
        objects[part] = Some(candidate.object()?);
        candidates[part] = Some(candidate);
    }
    // 2. Sets, born with their items: a set's items (instances, frozensets,
    //    tuples) reference only nodes already built, frozensets first.
    loop {
        let mut progressed = false;
        let mut waiting = false;
        for (i, node) in nodes.iter().enumerate() {
            if candidates[i].is_some() || parts.contains_key(&i) {
                continue;
            }
            let callable = match &node.snapshot {
                Snapshot::Bound(receiver, operation) => {
                    if unbuilt(receiver, &index, &objects) {
                        waiting = true;
                        continue;
                    }
                    Some(super::callable::bound(
                        substitute(receiver, &index, &objects, hosted),
                        operation,
                    ))
                }
                Snapshot::Function(function) => {
                    // A native environment list's runtime candidate is still
                    // empty until step 3. Closure binding reads its elements
                    // now, unlike a bound receiver which only retains identity.
                    // Read the generation-checked snapshot, substituting each
                    // cell's value without inspecting a provisional container.
                    let captures = match &function.captures {
                        Value::Shared(environment) => index
                            .get(&environment.identity())
                            .and_then(|&i| match &nodes[i].snapshot {
                                Snapshot::List(_, values) => Some(Value::Tuple(values.clone())),
                                _ => None,
                            })
                            .unwrap_or_else(|| function.captures.clone()),
                        value => value.clone(),
                    };
                    if unbuilt(&captures, &index, &objects)
                        || function
                            .defaults
                            .iter()
                            .any(|v| unbuilt(v, &index, &objects))
                    {
                        waiting = true;
                        continue;
                    }
                    let mut rebound = function.clone();
                    rebound.captures = substitute(&captures, &index, &objects, hosted);
                    rebound.defaults = function
                        .defaults
                        .iter()
                        .map(|v| substitute(v, &index, &objects, hosted))
                        .collect();
                    Some(super::callable::function(rebound))
                }
                _ => None,
            };
            if let Some(rebound) = callable {
                let object = builder.callable(&node.object, rebound)?;
                objects[i] = Some(object.clone());
                candidates[i] = Some(Candidate::Callable(object));
                progressed = true;
                continue;
            }
            if let Snapshot::Instance(state, spec, class, _, _) = &node.snapshot {
                let Some(born) = born_with(state)? else {
                    continue;
                };
                let args = match &born {
                    Born::Basic(a) | Born::Tuple(a) => a,
                };
                if args.iter().any(|v| unbuilt(v, &index, &objects)) {
                    waiting = true;
                    continue;
                }
                if let Some(bad) = args.iter().find(|v| !born_argument_ok(v, &index, hosted)) {
                    let kind = match bad {
                        Value::Shared(o) => o.kind(),
                        v => v.builtin_type_name().unwrap_or("runtime"),
                    };
                    let what = match born {
                        Born::Basic(_) => "Basic with a",
                        Born::Tuple(_) => "tuple subclass with a",
                    };
                    return Err(Error::Type(format!(
                        "cannot export a natively created {what} '{kind}' argument"
                    ))
                    .into());
                }
                let resolved: Vec<Value> = args
                    .iter()
                    .map(|v| substitute(v, &index, &objects, hosted))
                    .collect();
                let view = match born {
                    Born::Basic(_) => builder.basic_instance_args(spec, class, resolved)?,
                    Born::Tuple(_) => builder.tuple_instance(spec, class, resolved)?,
                };
                let candidate = Candidate::Instance(view);
                objects[i] = Some(candidate.object()?);
                candidates[i] = Some(candidate);
                progressed = true;
                continue;
            }
            let Snapshot::Set(_, flavor, items) = &node.snapshot else {
                continue;
            };
            if items.iter().any(|v| unbuilt(v, &index, &objects)) {
                waiting = true;
                continue;
            }
            for v in items {
                check_keys(builder, v, "set")?;
            }
            let resolved = items
                .iter()
                .map(|v| substitute(v, &index, &objects, hosted))
                .collect();
            let h = builder.set(*flavor, Some(Value::Tuple(resolved)))?;
            objects[i] = Some(h.object()?);
            candidates[i] = Some(Candidate::Set(h));
            progressed = true;
        }
        if !waiting {
            break;
        }
        if !progressed {
            return Err(Error::Type(
                "a cycle through frozensets or born-with-argument instances cannot be exported"
                    .into(),
            )
            .into());
        }
    }
    let candidates: Vec<Candidate> = candidates.into_iter().map(|c| c.expect("built")).collect();
    let objects: Vec<Value> = objects.into_iter().map(|o| o.expect("built")).collect();
    let resolve = |value: &Value| -> Value { substitute(value, &index, &objects, hosted) };
    // 3. Fill the lists, dicts and instances.
    for (node, candidate) in nodes.iter().zip(&candidates) {
        match (&node.snapshot, candidate) {
            (Snapshot::List(_, items), Candidate::List(h)) => {
                for item in items {
                    h.append(resolve(item))?;
                }
            }
            (Snapshot::Dict(_, flavor, items, factory), Candidate::Dict(h)) => {
                if *flavor == dict::Flavor::DefaultDict && !matches!(factory, Value::None) {
                    h.set_default_factory(resolve(factory))?;
                }
                for (k, v) in items {
                    check_keys(builder, k, "dict")?;
                    h.set_item(resolve(k), resolve(v))?;
                }
            }
            (Snapshot::Instance(_, spec, _, dict, slots), Candidate::Instance(view)) => {
                if !matches!(dict, Value::None) {
                    builder.install_dict(view, &resolve(dict))?;
                }
                let set: Vec<(&'static str, Value)> = super::instance::slot_names(spec)
                    .iter()
                    .zip(slots)
                    .filter_map(|(name, v)| v.as_ref().map(|v| (*name, resolve(v))))
                    .collect();
                if !set.is_empty() {
                    builder.install_slots(view, &set)?;
                }
            }
            (Snapshot::Set(..), Candidate::Set(_))
            | (Snapshot::Bound(..) | Snapshot::Function(..), Candidate::Callable(_)) => {}
            _ => unreachable!("candidate kinds follow snapshot kinds"),
        }
    }
    // 4. Only now can descriptor-declared hash caches be read. Every candidate
    // dictionary/slot (including cycles through this empty set) is installed.
    for (node, candidate) in nodes.iter().zip(&candidates) {
        if let (Snapshot::Set(_, super::set::Flavor::Set, items), Candidate::Set(view)) =
            (&node.snapshot, candidate)
            && items.iter().any(|v| cached_set_operation(v).is_some())
        {
            let mut resolved = Vec::with_capacity(items.len());
            for item in items {
                let operation = cached_set_operation(item);
                if operation.is_none() {
                    check_keys(builder, item, "set")?;
                }
                resolved.push((resolve(item), operation));
            }
            builder.fill_cached_set(view, resolved)?;
        }
    }
    Ok((candidates, objects))
}

/// A potential cached key, not permission to run its hash. The runtime must
/// still prove the exact descriptor/default lookup and populated integer cache.
fn cached_set_operation(key: &Value) -> Option<&'static crate::Op> {
    let state = super::instance::of(key)?;
    let spec = super::instance::spec(&state).ok()?;
    let operation = super::class::find_method(spec, "__hash__")?;
    operation.cached_hash_field.map(|_| operation)
}

/// Before a key or set element enters a candidate: every engine
/// expression in it must hash natively in the runtime (A2.4, G12), so no
/// user `__hash__`/`__eq__` runs on a provisional candidate.
fn check_keys(builder: &mut dyn Builder, key: &Value, kind: &str) -> Result<()> {
    match key {
        Value::Tuple(items) => items.iter().try_for_each(|k| check_keys(builder, k, kind)),
        Value::Expr(_) | Value::Function(_) if !builder.native_key(key)? => Err(Error::Type(
            format!("cannot export a natively created {kind} with an overridden key hash"),
        )
        .into()),
        _ => Ok(()),
    }
}

/// What an instance is born with (its runtime object cannot exist
/// before them): a Basic-backed instance's exact non-`Basic` arguments
/// (A7.3b), a tuple subclass's items (A7.3c).
enum Born {
    Basic(Vec<Value>),
    Tuple(Vec<Value>),
}

fn born_with(state: &super::instance::State) -> Result<Option<Born>> {
    if super::instance::node(state)?.is_some()
        && let Some(raw) = super::instance::raw_args(state)?
    {
        return Ok(Some(Born::Basic(raw)));
    }
    if let Some(Value::Tuple(items)) = super::instance::base(&Value::Shared(state.object()))? {
        return Ok(Some(Born::Tuple(items)));
    }
    Ok(None)
}

/// An argument a born-with-arguments candidate can take: a node of this
/// component (built, possibly still empty: a list argument is filled in
/// step 3, keeping its identity) or a Hosted leaf, an immutable native
/// value or an expression, nested in tuples (G16 follow-up).
fn born_argument_ok(
    v: &Value,
    index: &HashMap<usize, usize>,
    hosted: &HashMap<usize, Value>,
) -> bool {
    let ok = |x: &Value| born_argument_ok(x, index, hosted);
    match v {
        // Snapshot carriers become new runtime containers (no identity).
        Value::Tuple(items) | Value::List(items) => items.iter().all(ok),
        Value::Dict(items) => items.iter().all(|(k, x)| ok(k) && ok(x)),
        Value::Shared(o) => index.contains_key(&o.identity()) || hosted.contains_key(&o.identity()),
        Value::Expr(_) | Value::Float(_) | Value::Function(_) => true,
        v => super::key::export_safe(v),
    }
}

/// A set element whose runtime hash and equality run no user code.
fn set_element_safe(v: &Value) -> bool {
    match v {
        Value::Tuple(items) => items.iter().all(set_element_safe),
        Value::Shared(_) => {
            super::set::frozen(v).is_some_and(|t| t.iter().all(|k| set_element_safe(&k.0)))
        }
        v => super::key::publishable(v),
    }
}

/// Whether `value` reaches a component node not built yet.
fn unbuilt(value: &Value, index: &HashMap<usize, usize>, objects: &[Option<Value>]) -> bool {
    match value {
        Value::Shared(o) => index
            .get(&o.identity())
            .is_some_and(|&i| objects[i].is_none()),
        Value::Tuple(items) | Value::List(items) => {
            items.iter().any(|v| unbuilt(v, index, objects))
        }
        Value::Dict(items) => items
            .iter()
            .any(|(k, v)| unbuilt(k, index, objects) || unbuilt(v, index, objects)),
        _ => false,
    }
}

fn substitute<O: Object>(
    value: &Value,
    index: &HashMap<usize, usize>,
    objects: &[O],
    hosted: &HashMap<usize, Value>,
) -> Value {
    match value {
        Value::Shared(o) => {
            if let Some(&i) = index.get(&o.identity())
                && let Some(object) = objects[i].object()
            {
                return object;
            }
            hosted
                .get(&o.identity())
                .cloned()
                .unwrap_or_else(|| value.clone())
        }
        Value::Tuple(items) => Value::Tuple(
            items
                .iter()
                .map(|v| substitute(v, index, objects, hosted))
                .collect(),
        ),
        Value::List(items) => Value::List(
            items
                .iter()
                .map(|v| substitute(v, index, objects, hosted))
                .collect(),
        ),
        Value::Dict(items) => Value::Dict(
            items
                .iter()
                .map(|(k, v)| {
                    (
                        substitute(k, index, objects, hosted),
                        substitute(v, index, objects, hosted),
                    )
                })
                .collect(),
        ),
        other => other.clone(),
    }
}

/// A built candidate's runtime object (built or not yet, while sets build).
trait Object {
    fn object(&self) -> Option<Value>;
}
impl Object for Value {
    fn object(&self) -> Option<Value> {
        Some(self.clone())
    }
}
impl Object for Option<Value> {
    fn object(&self) -> Option<Value> {
        self.clone()
    }
}

type Displaced = Vec<Box<dyn std::any::Any>>;

/// The callback-free multi-node commit (the one audited exception to the
/// single-state-lock rule, contract A1.3): lock every component node in
/// ascending identity order, validate every `generation`, then swap every
/// node to Hosted and register it, all before any lock is released. Readers
/// therefore see the whole component either Native or Hosted. Nothing in
/// here can fail after the first swap; displaced entries are returned to
/// be dropped after unlocking.
fn commit(
    nodes: &[Node],
    candidates: &[Candidate],
    objects: &[Value],
    builder: &mut dyn Builder,
) -> Result<Option<Displaced>> {
    let mut order: Vec<usize> = (0..nodes.len()).collect();
    order.sort_by_key(|&i| nodes[i].object.identity());
    let mut lists = Vec::new();
    let mut dicts = Vec::new();
    let mut instances = Vec::new();
    let mut sets = Vec::new();
    for &i in &order {
        match &nodes[i].snapshot {
            Snapshot::List(state, _) => lists.push((i, state.lock().map_err(poisoned)?)),
            Snapshot::Dict(state, ..) => dicts.push((i, state.lock().map_err(poisoned)?)),
            Snapshot::Instance(state, ..) => instances.push((i, state.lock().map_err(poisoned)?)),
            Snapshot::Set(state, ..) => sets.push((i, state.lock().map_err(poisoned)?)),
            Snapshot::Bound(..) | Snapshot::Function(..) => {}
        }
    }
    let valid = lists.iter().all(|(i, g)| {
        matches!(g.store, Store::Native(_)) && g.gate.generation == nodes[*i].generation
    }) && dicts.iter().all(|(i, g)| {
        matches!(g.store, Store::Native(_))
            && g.gate.generation == nodes[*i].generation
            && g.gate.live_iterators == 0
    }) && instances.iter().all(|(i, g)| {
        matches!(g.store, Store::Native(_)) && g.gate.generation == nodes[*i].generation
    }) && sets.iter().all(|(i, g)| {
        matches!(g.store, Store::Native(_))
            && g.gate.generation == nodes[*i].generation
            && g.gate.live_iterators == 0
    });
    if !valid {
        return Ok(None);
    }
    let mut displaced: Displaced = Vec::new();
    for (i, guard) in lists.iter_mut() {
        let Candidate::List(h) = &candidates[*i] else {
            unreachable!("candidate kinds follow snapshot kinds")
        };
        displaced.push(Box::new(std::mem::replace(
            &mut guard.store,
            Store::Hosted(h.clone()),
        )));
        guard.gate.generation = guard.gate.generation.wrapping_add(1);
        builder.publish(&nodes[*i].object, &objects[*i]);
    }
    for (i, guard) in dicts.iter_mut() {
        let Candidate::Dict(h) = &candidates[*i] else {
            unreachable!("candidate kinds follow snapshot kinds")
        };
        displaced.push(Box::new(std::mem::replace(
            &mut guard.store,
            Store::Hosted(h.clone()),
        )));
        guard.gate.generation = guard.gate.generation.wrapping_add(1);
        builder.publish(&nodes[*i].object, &objects[*i]);
    }
    for (i, guard) in instances.iter_mut() {
        let Candidate::Instance(view) = &candidates[*i] else {
            unreachable!("candidate kinds follow snapshot kinds")
        };
        displaced.push(Box::new(std::mem::replace(
            &mut guard.store,
            Store::Hosted(view.clone()),
        )));
        guard.gate.generation = guard.gate.generation.wrapping_add(1);
        builder.publish(&nodes[*i].object, &objects[*i]);
    }
    for (i, guard) in sets.iter_mut() {
        let Candidate::Set(h) = &candidates[*i] else {
            unreachable!("candidate kinds follow snapshot kinds")
        };
        displaced.push(Box::new(std::mem::replace(
            &mut guard.store,
            Store::Hosted(h.clone()),
        )));
        guard.gate.generation = guard.gate.generation.wrapping_add(1);
        builder.publish(&nodes[*i].object, &objects[*i]);
    }
    for (i, node) in nodes.iter().enumerate() {
        if matches!(node.snapshot, Snapshot::Bound(..) | Snapshot::Function(..)) {
            builder.publish(&node.object, &objects[i]);
        }
    }
    drop(lists);
    drop(dicts);
    drop(instances);
    drop(sets);
    Ok(Some(displaced))
}
