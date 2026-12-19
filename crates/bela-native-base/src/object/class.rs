//! Native class descriptors (contract A7.1): one static [`ClassSpec`] per
//! class whose instances can be engine [`super::instance::Instance`]s.
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use crate::class_identity::{Class, Identity, Info, OwnedMetadata};
use crate::{Ctx, Op, Result, Value};

/// A data descriptor (a Python `property`) of a native class.
pub struct Property {
    pub name: &'static str,
    pub get: fn(&Ctx<'_>, &Value) -> Result<Value>,
    pub set: Option<fn(&Ctx<'_>, &Value, Value) -> Result<()>>,
}

pub struct ClassSpec {
    /// Stable unique key: SymPy's qualified name.
    pub key: &'static str,
    /// Source display name. Table namespaces may be qualified/disambiguated
    /// when unrelated source classes share this leaf name.
    pub name: &'static str,
    pub module: &'static str,
    pub properties: &'static [Property],
    /// Its methods (non-data descriptors), by short name.
    pub methods: &'static [&'static Op],
}

impl ClassSpec {
    pub fn property(&self, name: &str) -> Option<&'static Property> {
        self.properties.iter().find(|p| p.name == name)
    }

    pub fn method(&self, name: &str) -> Option<&'static Op> {
        self.methods
            .iter()
            .copied()
            .find(|op| op.short_name() == name)
            .or_else(|| {
                // The shared table is also the installed Python namespace.
                // Keep native instances in step when a family's previously
                // migrated methods were registered before its object layout.
                type Methods = HashMap<&'static str, &'static Op>;
                type Namespaces = HashMap<(&'static str, &'static str), Methods>;
                static INDEX: OnceLock<Namespaces> = OnceLock::new();
                INDEX
                    .get_or_init(|| {
                        let mut index: Namespaces = HashMap::new();
                        for op in crate::ops::TABLE.iter().copied() {
                            if let Some(receiver) = op.receiver
                                && let Some((owner, _)) = op.sympy.rsplit_once('.')
                            {
                                index
                                    .entry((receiver, owner))
                                    .or_default()
                                    .entry(op.short_name())
                                    .or_insert(op);
                            }
                        }
                        index
                    })
                    .get(&(self.name, self.key))
                    .and_then(|methods| methods.get(name))
                    .copied()
            })
    }

    /// The class's retained identity, built once per process.
    pub fn identity(&'static self) -> Class {
        static IDENTITIES: OnceLock<Mutex<HashMap<&'static str, Class>>> = OnceLock::new();
        let mut identities = IDENTITIES
            .get_or_init(Default::default)
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        identities
            .entry(self.key)
            .or_insert_with(|| {
                Identity::new(
                    Arc::new(OwnedMetadata {
                        info: Info {
                            name: self.name.into(),
                            module: self.module.into(),
                            qualname: self.name.into(),
                        },
                        bases: Vec::new(),
                    }),
                    crate::class_identity::Constructor::Native(construct),
                )
            })
            .clone()
    }
}

/// `Basic.__new__(cls, *args)` natively: a Basic-backed instance of `class`
/// on the node of `args`, with no other per-instance state. `Basic`
/// arguments are the node's; an argument that is not a `Basic` (a `str`,
/// an `int`, a list) is kept exactly, as `Basic.__new__` keeps it (contract
/// A7.3b, G16): `args` returns the given objects and equality and hash
/// compare them, while the node carries a stand-in for projection.
pub fn basic_new(
    c: &Ctx<'_>,
    spec: &'static ClassSpec,
    class: &Class,
    args: &[Value],
) -> Result<Value> {
    let mut raw = false;
    let mut exprs = Vec::with_capacity(args.len());
    for a in args {
        if let Some(e) = c.host.basic_expr(a)? {
            // A native classmethod may have produced an argument in another
            // context. Keep the Basic node in the constructor's own arena.
            exprs.push(c.core.import(&e)?);
        } else if super::instance::basic(a).is_some() {
            exprs.push(c.host.convert(c.core, a)?);
        } else {
            raw = true;
            exprs.push(raw_stand_in(c, a));
        }
    }
    let node = c.core.opaque(&node_class(spec), &exprs)?;
    Ok(Value::Shared(
        super::instance::new_basic_raw(spec, class.clone(), node, raw.then(|| args.to_vec()))
            .object(),
    ))
}

/// The node argument standing for a non-`Basic` argument: its conversion
/// when it has one (`2` as `Integer(2)`), else a symbol named by its text.
fn raw_stand_in(c: &Ctx<'_>, a: &Value) -> bela_core::Expr {
    if !matches!(a, Value::Str(_))
        && let Ok(e) = c.host.convert(c.core, a)
    {
        return e;
    }
    let text = super::repr::of(c, a).unwrap_or_else(|_| "?".into());
    c.core.symbol(&text)
}

/// `cls(*args, **kwargs)` for a native class: its `__new__` (a registered
/// `__new__` operation; otherwise `object.__new__`, or `Basic.__new__` for
/// a Basic-backed class), then its `__init__`.
fn construct(
    c: &Ctx<'_>,
    class: &Class,
    args: &[Value],
    kwargs: &crate::class_identity::Keywords,
) -> Result<Value> {
    construct_with_new(c, class, args, kwargs, None)
}

/// Mechanical native counterpart of a runtime's checked type-call program.
pub(crate) fn construct_program(
    c: &Ctx<'_>,
    class: &Value,
    expected: &'static Op,
    program: &'static Op,
    args: &[Value],
    kwargs: &[(String, Value)],
) -> Result<Option<Value>> {
    let Value::ClassIdentity(identity) = class else {
        return Ok(None);
    };
    if identity.original().is_some() {
        return Ok(None);
    }
    let info = identity.info()?;
    let Some(spec) = spec(&format!("{}.{}", info.module, info.name)) else {
        return Ok(None);
    };
    if !Identity::same(identity, &spec.identity()) {
        return Ok(None);
    }
    if let Some(view) = class_view(spec) {
        return view.construct_program(expected, program, args, kwargs);
    }
    if !find_method(spec, "__new__").is_some_and(|op| std::ptr::eq(op, expected))
        || super::dict::contains(c, &namespace(spec), &Value::str("__new__"))?
    {
        return Ok(None);
    }
    construct_with_new(c, identity, args, kwargs, Some(program)).map(Some)
}

fn construct_with_new(
    c: &Ctx<'_>,
    class: &Class,
    args: &[Value],
    kwargs: &[(String, Value)],
    program: Option<&'static Op>,
) -> Result<Value> {
    let key = format!("{}.{}", class.info()?.module, class.info()?.name);
    let spec =
        spec(&key).ok_or_else(|| bela_core::Error::Type(format!("unknown native class {key}")))?;
    let init = find_method(spec, "__init__");
    let builtin = matches!(layout(spec), Layout::DictSubclass | Layout::ListSubclass);
    let tuple = matches!(layout(spec), Layout::TupleSubclass { .. });
    let object = if let Some(new) = program.or_else(|| find_method(spec, "__new__")) {
        let positional = std::iter::once(Value::ClassIdentity(class.clone()))
            .chain(args.iter().cloned())
            .collect();
        let bound = crate::bind(
            new,
            positional,
            kwargs.iter().map(|(k, v)| (k.as_str(), v.clone())),
        )?;
        let object = new.run(c, &bound)?;
        // `__init__` runs only on an instance of the class.
        let ours = super::instance::of(&object)
            .map(|s| super::instance::spec(&s).map(|s| std::ptr::eq(s, spec)))
            .transpose()?
            .unwrap_or(false);
        if !ours {
            return Ok(object);
        }
        object
    } else if tuple {
        // The namedtuple's generated `__new__` (or `tuple.__new__`); the
        // inherited `object.__init__` then ignores the arguments.
        super::init::check_abstract(c, spec, &class.info()?.name)?;
        let positional: Vec<Value> = std::iter::once(Value::ClassIdentity(class.clone()))
            .chain(args.iter().cloned())
            .collect();
        super::tuple::new(c, &positional, kwargs)?
    } else if matches!(
        layout(spec),
        Layout::BasicBacked | Layout::BasicSlots { .. }
    ) {
        super::init::check_abstract(c, spec, &class.info()?.name)?;
        // The inherited `Basic.__new__(cls, *args)` takes no keywords
        // (G24); CPython names the first one.
        if let Some((k, _)) = kwargs.iter().next() {
            return Err(bela_core::Error::Type(format!(
                "Basic.__new__() got an unexpected keyword argument '{k}'"
            ))
            .into());
        }
        basic_new(c, spec, class, args)?
    } else {
        super::init::check_abstract(c, spec, &class.info()?.name)?;
        // `object.__new__` (contract A7.6): arguments with no `__init__` to
        // take them are an error, before allocation. `dict.__new__` and
        // `list.__new__` accept any arguments.
        if init.is_none() && !builtin {
            super::init::reject_arguments(&class.info()?.name, args.len(), kwargs.len())?;
        }
        Value::Shared(super::instance::new(spec, class.clone()).object())
    };
    if init.is_none() && builtin {
        // The inherited `dict.__init__`/`list.__init__` on the builtin part.
        super::init::builtin_init(c, &object, args, kwargs)?;
    }
    if let Some(init) = init {
        let positional = std::iter::once(object.clone())
            .chain(args.iter().cloned())
            .collect();
        let bound = crate::bind(
            init,
            positional,
            kwargs.iter().map(|(k, v)| (k.as_str(), v.clone())),
        )?;
        init.run(c, &bound)?;
    }
    Ok(object)
}

/// Recover a slotted Basic node's live Source instance, or reconstruct
/// constructor-initialized slots for an immutable legacy node snapshot.
pub fn legacy_instance(c: &Ctx<'_>, value: &Value) -> Result<Option<Value>> {
    let Value::Expr(node) = value else {
        return Ok(None);
    };
    let name = bela_core::order::class_name(node);
    let Some(spec) =
        all().find(|spec| spec.name == name && matches!(layout(spec), Layout::BasicSlots { .. }))
    else {
        return Ok(None);
    };
    if let Some(live) = super::instance::live_for_node(spec, node) {
        return Ok(Some(live));
    }
    let args = bela_core::order::sympy_args_iter(node)
        .cloned()
        .map(Value::Expr)
        .collect::<Vec<_>>();
    crate::class_identity::Identity::construct(&spec.identity(), c, &args, &[]).map(Some)
}

pub fn spec(key: &str) -> Option<&'static ClassSpec> {
    static INDEX: std::sync::OnceLock<std::collections::HashMap<&'static str, &'static ClassSpec>> =
        std::sync::OnceLock::new();
    INDEX
        .get_or_init(|| {
            let mut index = std::collections::HashMap::new();
            for spec in all() {
                // Preserve the registry's original first-entry precedence.
                index.entry(spec.key).or_insert(spec);
            }
            index
        })
        .get(key)
        .copied()
}

// New class modules prefer `crate::register_classes! { CLASS, }` at the
// start of a line in their module under `src/ops/`, which edits no shared
// list.
include!(concat!(env!("OUT_DIR"), "/registered_classes.rs"));

/// Registers a module's native classes without a shared list: write
/// `crate::register_classes! { CLASS, OTHER, }` at the start of a line in
/// any module under `src/ops/` (the build script collects them).
#[macro_export]
#[doc(hidden)]
macro_rules! register_classes {
    ($($class:path),* $(,)?) => {
        pub static REGISTERED_CLASSES: &[&$crate::object::class::ClassSpec] =
            &[$(&$class),*];
    };
}

/// Registers [`NodeKind`]s, as [`register_classes!`] does classes.
#[macro_export]
#[doc(hidden)]
macro_rules! register_node_kinds {
    ($($kind:path),* $(,)?) => {
        pub static REGISTERED_NODE_KINDS: &[&$crate::object::class::NodeKind] =
            &[$(&$kind),*];
    };
}

/// Which `Basic` subclass the nodes of a Basic-backed class are (contract
/// A7.3a, G15): `Del`, `CoordSys3D` and the control objects are `Basic`
/// but not `Expr`. A class without one inherits its native bases' kind;
/// the default is `Expr`. Registered with `crate::register_node_kinds! {
/// KIND, }` at the start of a line in an `src/ops/` module.
pub struct NodeKind {
    pub class: &'static ClassSpec,
    pub kind: bela_core::opaque::OpaqueKind,
}

/// The node kind of `spec`: the first registration along its native MRO,
/// else `Expr`.
pub fn node_kind(spec: &'static ClassSpec) -> bela_core::opaque::OpaqueKind {
    mro(spec)
        .find_map(|s| {
            NODE_KIND_GROUPS
                .iter()
                .flat_map(|g| g.iter())
                .find(|k| std::ptr::eq(k.class, s))
                .map(|k| k.kind)
        })
        .unwrap_or(bela_core::opaque::OpaqueKind::Expr)
}

/// Registers [`ClassAttrs`], as [`register_classes!`] does classes.
#[macro_export]
#[doc(hidden)]
macro_rules! register_class_attrs {
    ($($attrs:path),* $(,)?) => {
        pub static REGISTERED_CLASS_ATTRS: &[&$crate::object::class::ClassAttrs] =
            &[$(&$attrs),*];
    };
}

/// Registers [`Shape`]s, as [`register_classes!`] does classes.
#[macro_export]
#[doc(hidden)]
macro_rules! register_shapes {
    ($($shape:path),* $(,)?) => {
        pub static REGISTERED_SHAPES: &[&$crate::object::class::Shape] =
            &[$(&$shape),*];
    };
}

/// The registered [`super::value::ValueAttrs`] groups.
pub fn value_attr_groups() -> &'static [&'static [&'static super::value::ValueAttrs]] {
    VALUE_ATTR_GROUPS
}

pub fn runtime_object_repr_groups() -> &'static [&'static [&'static crate::runtime_object::Repr]] {
    crate::registry::REGISTRY.runtime_object_repr_groups
}

/// Every native class: the owner-contributed legacy prefix, then the groups.
pub fn all() -> impl Iterator<Item = &'static ClassSpec> {
    crate::registry::legacy_classes()
        .iter()
        .copied()
        .chain(CLASS_GROUPS.iter().flat_map(|g| g.iter().copied()))
}

/// Static layout membership for expression boxing. Registry names need only
/// schema facts, not a fresh scan of every operation crate on each allocation.
/// Runtime class views and instance dictionaries are deliberately not cached.
pub fn has_basic_slots(name: &str) -> bool {
    static NAMES: OnceLock<std::collections::HashSet<&'static str>> = OnceLock::new();
    NAMES
        .get_or_init(|| {
            all()
                .filter(|spec| matches!(layout(spec), Layout::BasicSlots { .. }))
                .map(|spec| spec.name)
                .collect()
        })
        .contains(name)
}

#[cfg(test)]
#[path = "class/layout_cache_tests.rs"]
mod layout_cache_tests;

/// How a native class's instances store their attributes (contract A7.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layout {
    /// An instance `__dict__` (the default).
    Dict,
    /// Real `__slots__` (the names of the whole native MRO, in declaration
    /// order) and no `__dict__`, unless `dict` (a class in the MRO that adds
    /// a `__dict__`, as a dict-layout subclass of a slotted base does).
    Slots {
        names: &'static [&'static str],
        dict: bool,
    },
    /// A `Basic` subclass whose instances carry per-instance state beyond
    /// their arguments (Quaternion's `_norm`): each instance points at an
    /// interned, immutable node (its arguments) and owns its `__dict__`.
    /// Identity is the instance's; equality and hash are the node's
    /// (contract A7.3, Q5).
    BasicBacked,
    /// Basic-backed identity and arguments with real slots. Like Slots,
    /// a subclass may add a dictionary without changing its node ownership.
    BasicSlots {
        names: &'static [&'static str],
        dict: bool,
    },
    /// A `dict` subclass (SymPy's `SubsSet(dict)`): the instance is a dict
    /// (an engine dict holds its items natively) and has a `__dict__`.
    DictSubclass,
    /// A `list` subclass, likewise.
    ListSubclass,
    /// A `tuple` subclass (contract A7.3c, G17): the instance's builtin part
    /// is an immutable tuple given by `tuple.__new__`, next to its
    /// optional `__dict__`. A `namedtuple(typename, fields)` base is described here
    /// rather than as a native class (it shares its subclass's name):
    /// `typename` names its generated `__new__` in messages and `fields`
    /// are its read-only field descriptors. An empty `typename` is a plain
    /// `tuple` subclass.
    TupleSubclass {
        typename: &'static str,
        fields: &'static [&'static str],
        /// Real dictionary layout, independent of the immutable tuple payload.
        dict: bool,
    },
}

/// Class facts beyond a [`ClassSpec`]: its native bases and its layout.
/// Kept separate (and registered with `register_shapes!`) so every
/// `ClassSpec` literal stays valid; a class without a shape is a dict-layout
/// class with no native base.
pub struct Shape {
    pub class: &'static ClassSpec,
    /// The class's native bases in MRO order (`type(self).__mro__[1:]`
    /// without non-native classes such as `object` or an ABC), for native
    /// method resolution, explicit base calls and `super()`.
    pub mro: &'static [&'static ClassSpec],
    pub layout: Layout,
}

fn shapes() -> impl Iterator<Item = &'static Shape> {
    SHAPE_GROUPS.iter().flat_map(|g| g.iter().copied())
}

/// A native class's class attributes (recipe gate "class attributes and
/// shared class state"): SymPy's class-body assignments
/// (`_unit_systems = {}`, mutable defaults), made once per process into the
/// class's native namespace. With a runtime, kernels reach the Python
/// class's own attributes instead (`base::class_get`/`class_set`).
pub struct ClassAttrs {
    pub class: &'static ClassSpec,
    pub attrs: &'static [(&'static str, fn() -> Value)],
}

/// The native namespace of `spec`'s class (its class attributes), made on
/// first use from its registered [`ClassAttrs`]. Shared by every native
/// instance, as a Python class `__dict__` is.
pub fn namespace(spec: &'static ClassSpec) -> super::dict::State {
    static NAMESPACES: OnceLock<Mutex<HashMap<&'static str, super::dict::State>>> = OnceLock::new();
    let namespaces = NAMESPACES.get_or_init(Default::default);
    if let Some(found) = namespaces
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get(spec.key)
    {
        return found.clone();
    }
    // The registered factories run with no lock held (a factory may itself
    // read a class namespace); the first namespace published wins.
    let d = super::dict::new(super::dict::Flavor::Dict);
    let native = crate::protocols::native_ctx();
    for group in CLASS_ATTR_GROUPS {
        for attrs in group.iter().filter(|a| std::ptr::eq(a.class, spec)) {
            for (name, make) in attrs.attrs {
                let _ = super::dict::set_item(&native, &d, Value::str(name), make());
            }
        }
    }
    namespaces
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .entry(spec.key)
        .or_insert(d)
        .clone()
}

/// A runtime class object that is a native class's namespace authority
/// (contract A7.7): once a runtime has installed the Python class, its
/// class attributes are that class object's, read and written under the
/// runtime lease, whoever the caller is. Each method is one whole runtime
/// operation.
pub trait HostClass: Send + Sync + std::fmt::Debug {
    /// Resume a checked constructor program under the class's runtime lease.
    fn construct_program(
        &self,
        _expected: &'static Op,
        _program: &'static Op,
        _args: &[Value],
        _kwargs: &[(String, Value)],
    ) -> Result<Option<Value>> {
        Ok(None)
    }
    /// Consume a runtime-owned special-method result as text. Attribute reads
    /// themselves retain the original object, including immutable strings.
    fn string_result(&self, _value: &Value, _slot: &str) -> Result<Option<String>> {
        Ok(None)
    }
    /// `getattr(cls, name)`, None on `AttributeError`.
    fn get(&self, name: &str) -> Result<Option<Value>>;
    /// `setattr(cls, name, value)`.
    fn set(&self, name: &str, value: Value) -> Result<()>;
    /// `delattr(cls, name)`.
    fn del(&self, name: &str) -> Result<()>;
}

type ClassViews = HashMap<&'static str, Arc<dyn HostClass>>;
static CLASS_VIEWS: OnceLock<Mutex<ClassViews>> = OnceLock::new();

/// Make the runtime's class object `view` the namespace authority of
/// `spec` (called when a runtime installs the Python class).
pub fn set_class_view(spec: &'static ClassSpec, view: Arc<dyn HostClass>) {
    CLASS_VIEWS
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .insert(spec.key, view);
}

/// The runtime class object that holds `spec`'s class namespace, if a
/// runtime installed it.
pub fn class_view(spec: &'static ClassSpec) -> Option<Arc<dyn HostClass>> {
    CLASS_VIEWS
        .get()?
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get(spec.key)
        .cloned()
}

/// The class attribute `name` along `spec`'s native MRO, if any: the first
/// class with a runtime view answers for itself and its bases (the runtime
/// class's own MRO lookup); classes before it answer from their native
/// namespaces.
pub fn class_attr(c: &Ctx<'_>, spec: &'static ClassSpec, name: &str) -> Result<Option<Value>> {
    let key = Value::str(name);
    for s in mro(spec) {
        if let Some(view) = class_view(s) {
            return view.get(name);
        }
        if !matches!(first_entry(s, name), Some(Entry::Attr)) {
            continue;
        }
        let d = namespace(s);
        if super::dict::contains(c, &d, &key)? {
            return super::dict::get_item(c, &d, &key).map(Some);
        }
    }
    Ok(None)
}

/// The native node class of a Basic-backed class: the class its nodes are
/// interned under when no runtime made them (a C caller's instance). One per
/// class key, created on first use; nodes print as `Name(args)`.
pub fn node_class(spec: &'static ClassSpec) -> bela_core::opaque::OpaqueClass {
    if let Some(host) = HOST_NODE_CLASSES.get().and_then(|m| {
        m.lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(spec.key)
            .cloned()
    }) {
        return host;
    }
    use bela_core::opaque::{ClassSpec as NodeSpec, OpaqueClass};
    static CLASSES: OnceLock<Mutex<HashMap<&'static str, OpaqueClass>>> = OnceLock::new();
    let mut classes = CLASSES
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    classes
        .entry(spec.key)
        .or_insert_with(|| {
            OpaqueClass::new(
                NodeSpec {
                    name: spec.name.into(),
                    class_key: (5, 0),
                    kind: node_kind(spec),
                    precedence: None,
                    given: class_facts(spec),
                    fact_hooks: 0,
                    // Its registered `_eval_subs`/`_eval_derivative` (G26).
                    hooks: super::node_hooks::bits(spec),
                },
                Box::new(super::node_hooks::NodeHooks { spec }),
            )
            .expect("consistent class assumptions")
        })
        .clone()
}

/// The class's declared assumptions (`is_commutative = False` in its
/// body, registered as a native class attribute along its MRO), which a
/// natively made node carries as SymPy's `default_assumptions` (object-M,
/// G3 residue: Quaternion, the QExpr family).
fn class_facts(spec: &'static ClassSpec) -> Vec<(bela_core::assume::Fact, bool)> {
    let c = crate::protocols::native_ctx();
    bela_core::assume::Fact::ALL
        .into_iter()
        .filter_map(
            |fact| match class_attr(&c, spec, &format!("is_{}", fact.name())) {
                Ok(Some(Value::Bool(b))) => Some((fact, b)),
                _ => None,
            },
        )
        .collect()
}

static HOST_NODE_CLASSES: OnceLock<Mutex<HashMap<&'static str, bela_core::opaque::OpaqueClass>>> =
    OnceLock::new();

/// Record the runtime's node class for a Basic-backed class (the Python
/// class's own, registered when its methods are installed), so nodes made
/// natively in that process are the nodes the runtime makes: one class and
/// node identity, and one hash domain, across creation and publication.
pub fn set_host_node_class(spec: &'static ClassSpec, class: bela_core::opaque::OpaqueClass) {
    HOST_NODE_CLASSES
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .insert(spec.key, class);
}

/// The registered shape of `spec`, if any.
pub fn shape(spec: &'static ClassSpec) -> Option<&'static Shape> {
    static INDEX: std::sync::OnceLock<std::collections::HashMap<usize, &'static Shape>> =
        std::sync::OnceLock::new();
    INDEX
        .get_or_init(|| {
            let mut index = std::collections::HashMap::new();
            for shape in shapes() {
                index
                    .entry(shape.class as *const ClassSpec as usize)
                    .or_insert(shape);
            }
            index
        })
        .get(&(spec as *const ClassSpec as usize))
        .copied()
}

/// `spec`'s layout (dict unless its shape says otherwise).
pub fn layout(spec: &'static ClassSpec) -> Layout {
    shape(spec).map_or(Layout::Dict, |s| s.layout)
}

/// `spec` followed by its native bases (its native MRO).
pub fn mro(spec: &'static ClassSpec) -> impl Iterator<Item = &'static ClassSpec> {
    std::iter::once(spec).chain(shape(spec).into_iter().flat_map(|s| s.mro.iter().copied()))
}

/// The method `name` as the native MRO of `spec` finds it.
pub fn find_method(spec: &'static ClassSpec, name: &str) -> Option<&'static Op> {
    match first_entry(spec, name) {
        Some(Entry::Method(op)) => Some(op),
        _ => None,
    }
}

/// What the first class along the native MRO that defines `name` holds
/// there (CPython's `_PyType_Lookup`: the earliest class dict entry wins,
/// whatever its kind; its descriptor precedence applies afterwards).
#[derive(Clone, Copy)]
pub enum Entry {
    Property(&'static Property),
    /// A slot member descriptor (slots belong to the class's own layout).
    Slot,
    Method(&'static Op),
    /// A class attribute in a native class namespace.
    Attr,
}

pub fn first_entry(spec: &'static ClassSpec, name: &str) -> Option<Entry> {
    let key = Value::str(name);
    let native = crate::protocols::native_ctx();
    for s in mro(spec) {
        if std::ptr::eq(s, spec) && super::instance::slot_index(spec, name).is_some() {
            return Some(Entry::Slot);
        }
        if let Some(p) = s.property(name) {
            return Some(Entry::Property(p));
        }
        if let Some(op) = s.method(name) {
            return Some(Entry::Method(op));
        }
        // String keys: a callback-free lookup in the class namespace.
        if super::dict::contains(&native, &namespace(s), &key).unwrap_or(false) {
            return Some(Entry::Attr);
        }
    }
    None
}

/// The property `name` as the native MRO of `spec` finds it.
pub fn find_property(spec: &'static ClassSpec, name: &str) -> Option<&'static Property> {
    match first_entry(spec, name) {
        Some(Entry::Property(p)) => Some(p),
        _ => None,
    }
}

#[cfg(test)]
#[path = "class/method_index_tests.rs"]
mod method_index_tests;

/// Immutable compatibility facts for source records replacing closed carriers.
/// Owners register this service; adapters do not recognize concrete classes.
pub struct LegacyKinds(pub &'static [(&'static ClassSpec, u32)]);

pub fn legacy_c_kind(value: &crate::Value) -> Option<u32> {
    let state = super::instance::of(value)?;
    let spec = super::instance::spec(&state).ok()?;
    for class in mro(spec) {
        for group in crate::registry::services::<LegacyKinds>() {
            if let Some((_, kind)) = group
                .0
                .iter()
                .find(|(candidate, _)| std::ptr::eq(*candidate, class))
            {
                return Some(*kind);
            }
        }
    }
    None
}
