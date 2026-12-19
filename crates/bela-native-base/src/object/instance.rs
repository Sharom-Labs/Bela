//! An engine instance of a native class (contract A7.2).
//!
//! Native: created by a native caller; its `__dict__` is an engine dict.
//! Hosted: a Python object (a plain view of the SymPy-named class) is the
//! only authority; the handle retains it and reaches it through whole
//! runtime operations ([`HostView`]), with no mirror of its fields.
use std::sync::Arc;

use crate::class_identity::Class;
use crate::shared::Shared;
use crate::{Ctx, Result, Value};

use super::class::ClassSpec;
use super::{Store, dict, gate, poisoned};

/// A runtime object that is a Hosted instance's authority. Each method is
/// one whole runtime operation under the runtime lease (contract A4.2);
/// results come back as engine values (adopted handles for containers and
/// views, native values otherwise), since only native callers use this.
pub trait HostView: Send + Sync + std::fmt::Debug {
    /// The view itself, obtained under the runtime lease.
    fn object(&self) -> Result<Value>;
    /// The view's current class (authoritative after `__class__` changes).
    fn class(&self) -> Result<Class>;
    /// Run an already-bound table operation with this view's runtime attached
    /// (A4.3). No lookup or rebinding: the operation remains `op`, even if
    /// a Python method or module global has since been replaced.
    /// Non-runtime test views can decline and use the native kernel instead.
    fn run_bound_operation(&self, _op: &crate::Op, _args: &crate::Args) -> Result<Option<Value>> {
        Ok(None)
    }
    /// Runtime hash-slot dispatch, not an instance attribute named __hash__.
    /// Native callers must retain the hosted value's actual content hash.
    fn hash_key(&self) -> Result<i64> {
        Err(bela_core::Error::Unsupported("hashing this view".into()).into())
    }
    fn get_attr(&self, name: &str) -> Result<Value>;
    fn set_attr(&self, name: &str, value: Value) -> Result<()>;
    fn del_attr(&self, name: &str) -> Result<()>;
    fn call_method(&self, name: &str, args: Vec<Value>) -> Result<Value>;
    /// `view(*args, **kwargs)`: runtime call-slot lookup, not an instance
    /// attribute named __call__. Needed by native callers after publication.
    fn invoke(&self, _args: Vec<Value>, _kwargs: Vec<(String, Value)>) -> Result<Value> {
        Err(bela_core::Error::Unsupported("calling this view".into()).into())
    }
    /// `view.name(*args, **kwargs)`.
    fn call_method_kw(
        &self,
        name: &str,
        args: Vec<Value>,
        kwargs: Vec<(String, Value)>,
    ) -> Result<Value> {
        if kwargs.is_empty() {
            return self.call_method(name, args);
        }
        Err(bela_core::Error::Unsupported("keyword arguments through this view".into()).into())
    }
    fn get_item(&self, key: Value) -> Result<Value>;
    fn set_item(&self, key: Value, value: Value) -> Result<()>;
    fn del_item(&self, key: Value) -> Result<()>;
    fn contains(&self, key: Value) -> Result<bool>;
    fn len(&self) -> Result<usize>;
    fn repr(&self) -> Result<String>;
    /// `Base.name(view, *args, **kwargs)` on the view's runtime, `Base` the
    /// global `module.qualname` (a SymPy module name) read at the call.
    fn call_on_class(
        &self,
        module: &str,
        qualname: &str,
        name: &str,
        _args: Vec<Value>,
        _kwargs: Vec<(String, Value)>,
    ) -> Result<Value> {
        Err(
            bela_core::Error::Unsupported(format!("{module}.{qualname}.{name} on this view"))
                .into(),
        )
    }
    /// `super(Cls, view).name(*args, **kwargs)` on the view's runtime, `Cls`
    /// the class registered for `defined_in`.
    fn call_super(
        &self,
        defined_in: &'static ClassSpec,
        name: &str,
        _args: Vec<Value>,
        _kwargs: Vec<(String, Value)>,
    ) -> Result<Value> {
        Err(bela_core::Error::Unsupported(format!(
            "super({}).{name} on this view",
            defined_in.name
        ))
        .into())
    }
    /// The expression of a Basic-backed view (None for any other view).
    fn node(&self) -> Result<Option<bela_core::Expr>> {
        Ok(None)
    }
    /// `iter(view)`: the runtime's own iterator (type-slot lookup).
    fn iterator(&self) -> Result<Value> {
        Err(bela_core::Error::Unsupported("iterating this view".into()).into())
    }
    /// `copy.copy` (`deep`: `copy.deepcopy`) by the runtime's own protocol.
    fn copy(&self, deep: bool) -> Result<Value>;
    /// The retained runtime object, for the runtime's own collector only
    /// (no runtime call; contract A3.4).
    fn gc_object(&self) -> Option<&(dyn std::any::Any + Send + Sync)> {
        None
    }
}

/// A runtime collector's visit of the view a sole-owned Hosted instance
/// handle retains (`object` is the instance's shared object, already known
/// to be uniquely owned). The lock is only tried.
pub fn gc_view<E>(
    object: &crate::shared::SharedObject,
    visit: super::generator::Visit<'_, E>,
) -> std::result::Result<(), E> {
    let Some(state) = object.typed::<Instance>() else {
        return Ok(());
    };
    let Some(guard) = state.try_lock() else {
        return Ok(());
    };
    if let Store::Hosted(view) = &guard.store
        && Arc::strong_count(view) == 1
        && let Some(retained) = view.gc_object()
    {
        return visit(retained);
    }
    Ok(())
}

pub struct Native {
    pub class: Class,
    /// The instance `__dict__` (an engine dict; unused, and invisible, for
    /// a slotted class without one, see [`has_dict`]).
    pub dict: dict::State,
    /// Slot values, by the class layout's slot names (`None`: unset).
    pub slots: Vec<Option<Value>>,
    /// The interned node of a Basic-backed instance (immutable).
    pub node: Option<bela_core::Expr>,
    /// A Basic-backed instance's exact arguments when one of them is not a
    /// `Basic` (`MediumN('m', 2).args == ('m', 2)`, contract A7.3b): `args`
    /// and reconstruction use them; None when the node's arguments are the
    /// arguments.
    pub raw_args: Option<Arc<[Value]>>,
    /// The builtin part of a `dict`/`list` subclass instance: its items, an
    /// engine dict or list (never exposed as a separate object).
    pub base: Option<Value>,
}

pub struct Instance {
    pub spec: &'static ClassSpec,
    pub gate: gate::Gate,
    pub store: Store<Native, Arc<dyn HostView>>,
}
pub type State = Shared<Instance>;

pub fn new(spec: &'static ClassSpec, class: Class) -> State {
    let state = Shared::with_protocols(
        spec.name,
        &super::PROTOCOLS,
        Instance {
            spec,
            gate: gate::Gate::default(),
            store: Store::Native(Native {
                class,
                dict: dict::new(dict::Flavor::Dict),
                slots: vec![None; slot_names(spec).len()],
                node: None,
                raw_args: None,
                base: match super::class::layout(spec) {
                    super::class::Layout::DictSubclass => {
                        Some(Value::Shared(dict::new(dict::Flavor::Dict).object()))
                    }
                    super::class::Layout::ListSubclass => {
                        Some(Value::Shared(super::list::new(Vec::new()).object()))
                    }
                    super::class::Layout::TupleSubclass { .. } => Some(Value::Tuple(Vec::new())),
                    _ => None,
                },
            }),
        },
    );
    if let Some(part) = base(&Value::Shared(state.object())).ok().flatten() {
        register_owner(&part, &state);
    }
    state
}

/// A Basic-backed instance: its own identity and `__dict__`, pointing at
/// the interned `node`.
pub fn new_basic(spec: &'static ClassSpec, class: Class, node: bela_core::Expr) -> State {
    new_basic_raw(spec, class, node, None)
}

/// A Basic-backed instance on `node` whose exact arguments are `raw` (some
/// of them not `Basic`; contract A7.3b).
pub fn new_basic_raw(
    spec: &'static ClassSpec,
    class: Class,
    node: bela_core::Expr,
    raw: Option<Vec<Value>>,
) -> State {
    let state = new(spec, class);
    let shared: Option<Arc<[Value]>> = raw.map(Into::into);
    if let Ok(mut guard) = state.lock()
        && let Store::Native(n) = &mut guard.store
    {
        n.node = Some(node.clone());
        n.raw_args = shared.clone();
    }
    let object = state.object();
    let mut displaced = Vec::new();
    {
        let mut registry = basic_registry().lock().unwrap_or_else(|e| e.into_inner());
        if registry.len() % 256 == 255 {
            let dead: Vec<usize> = registry
                .iter()
                .filter(|(_, (w, _, _, _))| !w.is_alive())
                .map(|(k, _)| *k)
                .collect();
            displaced.extend(dead.into_iter().filter_map(|k| registry.remove(&k)));
        }
        displaced.extend(registry.insert(
            object.identity(),
            (
                object.downgrade(),
                spec,
                node.downgrade(),
                shared.as_ref().map(Arc::downgrade),
            ),
        ));
    }
    // Displaced nodes are dropped after the registry lock is released.
    drop(displaced);
    state
}

type Basics = std::collections::HashMap<
    usize,
    (
        crate::shared::WeakObject,
        &'static ClassSpec,
        bela_core::WeakExpr,
        Option<std::sync::Weak<[Value]>>,
    ),
>;

/// The immutable class and node of every Native Basic-backed instance, by
/// identity (a leaf lock): key equality and hashing read them without
/// locking the instance, inside a container's lock.
fn basic_registry() -> &'static std::sync::Mutex<Basics> {
    static REGISTRY: std::sync::OnceLock<std::sync::Mutex<Basics>> = std::sync::OnceLock::new();
    REGISTRY.get_or_init(Default::default)
}

/// The class and node of a Native-born Basic-backed instance, unlocked.
pub fn basic(value: &Value) -> Option<(&'static ClassSpec, bela_core::Expr)> {
    let Value::Shared(object) = value else {
        return None;
    };
    let registry = basic_registry().lock().unwrap_or_else(|e| e.into_inner());
    let (weak, spec, node, _) = registry.get(&object.identity())?;
    weak.upgrade()
        .filter(|live| live.is(object))
        .and_then(|_| node.upgrade().map(|node| (*spec, node)))
}

/// An instance of `spec` on `node` (G26: the receiver of a node hook): a
/// live Native instance on that node when there is one (any of them: the
/// node no longer says which), else a new instance with no other state.
pub fn live_for_node(spec: &'static ClassSpec, node: &bela_core::Expr) -> Option<Value> {
    let live = {
        let registry = basic_registry().lock().unwrap_or_else(|e| e.into_inner());
        registry
            .values()
            .filter(|(_, s, n, _)| std::ptr::eq(*s, spec) && n.upgrade().as_ref() == Some(node))
            .find_map(|(w, ..)| w.upgrade())
    };
    live.map(Value::Shared)
}

pub fn for_node(spec: &'static ClassSpec, node: &bela_core::Expr) -> Value {
    live_for_node(spec, node)
        .unwrap_or_else(|| Value::Shared(new_basic(spec, spec.identity(), node.clone()).object()))
}

/// The exact arguments of a Native-born Basic-backed instance whose
/// arguments are not all `Basic` (contract A7.3b), unlocked; None
/// otherwise.
pub fn basic_raw_args(value: &Value) -> Option<Arc<[Value]>> {
    let Value::Shared(object) = value else {
        return None;
    };
    let registry = basic_registry().lock().unwrap_or_else(|e| e.into_inner());
    let (weak, _, _, raw) = registry.get(&object.identity())?;
    weak.upgrade().filter(|live| live.is(object))?;
    raw.as_ref().and_then(std::sync::Weak::upgrade)
}

/// The exact arguments of a Native Basic-backed instance with non-`Basic`
/// arguments (None for any other instance).
pub fn raw_args(state: &State) -> Result<Option<Vec<Value>>> {
    Ok(match &state.lock().map_err(poisoned)?.store {
        Store::Native(n) => n.raw_args.as_ref().map(|args| args.to_vec()),
        Store::Hosted(_) => None,
    })
}

/// The Native node (None when not Basic-backed) or, if Hosted, the view —
/// chosen in one lock acquisition.
#[allow(clippy::type_complexity)]
pub fn projection(
    state: &State,
) -> Result<std::result::Result<Option<bela_core::Expr>, Arc<dyn HostView>>> {
    Ok(match &state.lock().map_err(poisoned)?.store {
        Store::Native(n) => Ok(n.node.clone()),
        Store::Hosted(v) => Err(v.clone()),
    })
}

/// The node of a Native Basic-backed instance (None otherwise, and for a
/// Hosted one: its view is the runtime's own object).
pub fn node(state: &State) -> Result<Option<bela_core::Expr>> {
    Ok(match &state.lock().map_err(poisoned)?.store {
        Store::Native(n) => n.node.clone(),
        Store::Hosted(_) => None,
    })
}

/// The builtin part (items) of a Native `dict`/`list` subclass instance.
pub fn base(value: &Value) -> Result<Option<Value>> {
    let Some(state) = of(value) else {
        return Ok(None);
    };
    Ok(match &state.lock().map_err(poisoned)?.store {
        Store::Native(n) => n.base.clone(),
        Store::Hosted(_) => None,
    })
}

/// Replace the builtin part of a Native `dict`/`list` subclass instance
/// (copies; a mutation for publication).
pub fn set_base(state: &State, items: Value) -> Result<()> {
    let previous = {
        let mut guard = state.lock().map_err(poisoned)?;
        let instance = &mut *guard;
        match &mut instance.store {
            Store::Native(n) => {
                instance.gate.generation = instance.gate.generation.wrapping_add(1);
                std::mem::replace(&mut n.base, Some(items.clone()))
            }
            Store::Hosted(_) => None,
        }
    };
    drop(previous);
    if let Value::Tuple(t) = &items {
        // A tuple subclass's immutable items, for unlocked key reads.
        super::tuple::register(state, t.clone());
    }
    register_owner(&items, state);
    Ok(())
}

/// A Hosted instance of `spec` whose authority is a runtime view.
pub fn hosted(spec: &'static ClassSpec, view: Arc<dyn HostView>) -> State {
    Shared::with_protocols(
        spec.name,
        &super::PROTOCOLS,
        Instance {
            spec,
            gate: gate::Gate::default(),
            store: Store::Hosted(view),
        },
    )
}

pub fn of(value: &Value) -> Option<State> {
    match value {
        Value::Shared(object) => object.typed::<Instance>(),
        _ => None,
    }
}

pub fn spec(state: &State) -> Result<&'static ClassSpec> {
    Ok(state.lock().map_err(poisoned)?.spec)
}

/// The view of a Hosted instance.
pub fn view(state: &State) -> Result<Option<Arc<dyn HostView>>> {
    Ok(match &state.lock().map_err(poisoned)?.store {
        Store::Hosted(v) => Some(v.clone()),
        Store::Native(_) => None,
    })
}

/// One snapshot, under one lock, of which store an instance has: an
/// operation then runs on that store unlocked, never re-checking across a
/// publication in between.
pub enum Split {
    Hosted(Arc<dyn HostView>),
    Native(Class, &'static ClassSpec, dict::State),
}

pub fn split(state: &State) -> Result<Split> {
    let guard = state.lock().map_err(poisoned)?;
    Ok(match &guard.store {
        Store::Hosted(v) => Split::Hosted(v.clone()),
        Store::Native(n) => Split::Native(n.class.clone(), guard.spec, n.dict.clone()),
    })
}

/// Class, spec and dict of a Native instance; an error for a Hosted one
/// (callers check [`view`] first).
pub fn parts(state: &State) -> Result<(Class, &'static ClassSpec, dict::State)> {
    let guard = state.lock().map_err(poisoned)?;
    match &guard.store {
        Store::Native(n) => Ok((n.class.clone(), guard.spec, n.dict.clone())),
        Store::Hosted(_) => Err(bela_core::Error::Type(
            "a Python-backed instance has no engine fields".into(),
        )
        .into()),
    }
}

/// The current class: the native one, or the view's current type.
pub fn class(state: &State) -> Result<Class> {
    match split(state)? {
        Split::Hosted(v) => v.class(),
        Split::Native(class, ..) => Ok(class),
    }
}

/// Make `dict` the instance dict of a Native instance (deep copy).
pub fn set_dict(state: &State, dict: dict::State) -> Result<()> {
    let previous = {
        let mut guard = state.lock().map_err(poisoned)?;
        let instance = &mut *guard;
        match &mut instance.store {
            Store::Native(n) => {
                // A new dict pointer is a mutation for publication.
                instance.gate.generation = instance.gate.generation.wrapping_add(1);
                std::mem::replace(&mut n.dict, dict)
            }
            Store::Hosted(_) => {
                return Err(bela_core::Error::Type(
                    "a Python-backed instance has no engine fields".into(),
                )
                .into());
            }
        }
    };
    drop(previous);
    Ok(())
}

/// `vars(obj)` of a Native instance: the instance dict itself.
pub fn dict(state: &State) -> Result<dict::State> {
    let (_, spec, d) = parts(state)?;
    if !has_dict(spec) {
        return Err(
            bela_core::Error::Type("vars() argument must have __dict__ attribute".into()).into(),
        );
    }
    Ok(d)
}

/// The slot names of `spec`'s layout (none for a dict layout).
pub fn slot_names(spec: &'static ClassSpec) -> &'static [&'static str] {
    match super::class::layout(spec) {
        super::class::Layout::Slots { names, .. }
        | super::class::Layout::BasicSlots { names, .. } => names,
        _ => &[],
    }
}

/// Whether `spec`'s instances have a `__dict__`.
pub fn has_dict(spec: &'static ClassSpec) -> bool {
    match super::class::layout(spec) {
        super::class::Layout::Slots { dict, .. }
        | super::class::Layout::BasicSlots { dict, .. }
        | super::class::Layout::TupleSubclass { dict, .. } => dict,
        _ => true,
    }
}

/// The position of slot `name` in `spec`'s layout.
pub fn slot_index(spec: &'static ClassSpec, name: &str) -> Option<usize> {
    slot_names(spec).iter().position(|n| *n == name)
}

/// A slot operation's outcome: on the Native slot (its value, or the
/// displaced one, to drop after unlocking), or the view to delegate to.
pub enum SlotAccess {
    Native(Option<Value>),
    Hosted(Arc<dyn HostView>),
}

/// Read slot `i` (`write` None), or write it (`Some(Some(v))`) or clear it
/// (`Some(None)`), choosing Native versus Hosted in the same lock
/// acquisition as the access.
pub fn slot_access(state: &State, i: usize, write: Option<Option<Value>>) -> Result<SlotAccess> {
    let mut guard = state.lock().map_err(poisoned)?;
    let instance = &mut *guard;
    Ok(match &mut instance.store {
        Store::Hosted(v) => SlotAccess::Hosted(v.clone()),
        Store::Native(n) => match write {
            None => SlotAccess::Native(n.slots.get(i).cloned().flatten()),
            Some(value) => {
                instance.gate.generation = instance.gate.generation.wrapping_add(1);
                SlotAccess::Native(std::mem::replace(&mut n.slots[i], value))
            }
        },
    })
}

/// A Native instance's slot `i` (None: unset).
pub fn slot(state: &State, i: usize) -> Result<Option<Value>> {
    let guard = state.lock().map_err(poisoned)?;
    match &guard.store {
        Store::Native(n) => Ok(n.slots.get(i).cloned().flatten()),
        Store::Hosted(_) => Err(bela_core::Error::Type(
            "a Python-backed instance has no engine fields".into(),
        )
        .into()),
    }
}

/// Set (`Some`) or clear (`None`) slot `i`; returns the displaced value,
/// to be dropped by the caller after unlocking.
pub fn set_slot(state: &State, i: usize, value: Option<Value>) -> Result<Option<Value>> {
    let mut guard = state.lock().map_err(poisoned)?;
    let instance = &mut *guard;
    match &mut instance.store {
        Store::Native(n) => {
            instance.gate.generation = instance.gate.generation.wrapping_add(1);
            Ok(std::mem::replace(&mut n.slots[i], value))
        }
        Store::Hosted(_) => Err(bela_core::Error::Type(
            "a Python-backed instance has no engine fields".into(),
        )
        .into()),
    }
}

/// Every slot value, by position.
pub fn slots(state: &State) -> Result<Vec<Option<Value>>> {
    let guard = state.lock().map_err(poisoned)?;
    match &guard.store {
        Store::Native(n) => Ok(n.slots.clone()),
        Store::Hosted(_) => Ok(Vec::new()),
    }
}

/// Implicit `repr`: use the runtime slot or native class descriptor,
/// never an instance-dictionary override. Fall back to object repr.
pub fn repr(c: &Ctx<'_>, state: &State) -> Result<String> {
    if let Some(v) = view(state)? {
        return v.repr();
    }
    let spec = spec(state)?;
    let this = Value::Shared(state.object());
    // `repr(obj)` uses the class's `__repr__` (along the native MRO), then a
    // builtin base's.
    if let Some(op) = super::class::find_method(spec, "__repr__") {
        let value = super::attr::invoke(c, op, this, vec![])?;
        return match value {
            Value::Str(text) => Ok(text.to_string()),
            value => Err(bela_core::Error::Type(format!(
                "__repr__ returned non-string (type {})",
                c.host.type_name(&value)
            ))
            .into()),
        };
    }
    if let Some(text) = super::tuple::repr(c, &this, spec)? {
        return Ok(text);
    }
    if let Some(base) = base(&this)? {
        return super::repr::of(c, &base);
    }
    // Basic's inherited printer uses the expression node, not object's
    // identity repr. Registered __repr__ overrides above still win.
    if let Some(node) = node(state)? {
        return c.host.repr(&Value::Expr(node));
    }
    Ok(format!("<{}.{} object>", spec.module, spec.name))
}

type Owners =
    std::collections::HashMap<usize, (crate::shared::WeakObject, crate::shared::WeakObject)>;

/// Builtin part identity → (the part, its instance), weakly (a leaf lock):
/// export reaching a builtin part alone (through a `keys()` view) brings
/// its instance into the same component.
fn owners() -> &'static std::sync::Mutex<Owners> {
    static OWNERS: std::sync::OnceLock<std::sync::Mutex<Owners>> = std::sync::OnceLock::new();
    OWNERS.get_or_init(Default::default)
}

fn register_owner(part: &Value, owner: &State) {
    let Value::Shared(p) = part else { return };
    let mut displaced = Vec::new();
    {
        let mut owners = owners().lock().unwrap_or_else(|e| e.into_inner());
        if owners.len() % 256 == 255 {
            let dead: Vec<usize> = owners
                .iter()
                .filter(|(_, (w, _))| !w.is_alive())
                .map(|(k, _)| *k)
                .collect();
            displaced.extend(dead.into_iter().filter_map(|k| owners.remove(&k)));
        }
        displaced.extend(owners.insert(p.identity(), (p.downgrade(), owner.object().downgrade())));
    }
    drop(displaced);
}

/// The instance whose builtin part `part` is, if any (and alive).
pub fn part_owner(part: &Value) -> Option<Value> {
    let Value::Shared(p) = part else { return None };
    let owners = owners().lock().unwrap_or_else(|e| e.into_inner());
    let (weak, owner) = owners.get(&p.identity())?;
    weak.upgrade().filter(|live| live.is(p))?;
    owner.upgrade().map(Value::Shared)
}
