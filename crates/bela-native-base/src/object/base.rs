//! Explicit base-class calls through the live binding (contract A6.1):
//! what `Base.m(self, ...)` and `super().m(...)` do in SymPy's source.
//!
//! - [`call_on_class`] is `Base.m(self, ...)`: the source names the class
//!   by its module global, so the runtime reads that global and then its
//!   attribute `m` at the call, and calls whatever it finds (a replaced
//!   `Base.m`, a descriptor, a metaclass hook act as in Python).
//! - [`call_super`] is `super().m(...)` inside a method of class `Cls`:
//!   zero-argument `super()` uses the class that defined the method (its
//!   `__class__` cell), not the module global, then the MRO of
//!   `type(self)` after it.
//!
//! With a runtime, both always run the runtime's own operations, whether
//! the receiver is a view or a native instance (contract A4.3: object-model
//! operations run with the host attached). Only without a runtime, where
//! nothing can replace a binding, do they resolve natively over the native
//! MRO ([`super::class::mro`]) and invoke the table method.
use std::sync::Arc;

use crate::{Ctx, Result, Value};
use bela_core::Error;

use super::class::{self, ClassSpec};
use super::instance;

/// A class a source call site names explicitly.
#[derive(Clone, Copy)]
pub enum Base {
    /// A native class (an object-model [`ClassSpec`]).
    Native(&'static ClassSpec),
    /// Any other class, by SymPy module and qualified name:
    /// `Base::Named("builtins", "dict")`,
    /// `Base::Named("collections.abc", "MutableMapping")`.
    Named(&'static str, &'static str),
    /// A native class as the *calling* module spells it
    /// (`from base_mod import Base` in `derived`):
    /// `Base::Imported("sympy.derived", "Base", &BASE)`. With a runtime the
    /// call site's global is read; natively the class resolves by its spec.
    Imported(&'static str, &'static str, &'static ClassSpec),
}

impl Base {
    fn display(self) -> &'static str {
        match self {
            Base::Native(spec) | Base::Imported(_, _, spec) => spec.name,
            Base::Named(_, qualname) => qualname.rsplit('.').next().unwrap_or(qualname),
        }
    }
}

/// The runtime's class object for `base` as a source module global names
/// it (`sympy.x.Cls` is read from bela's `sympy_bela.x` module).
fn global(c: &Ctx<'_>, base: Base) -> Result<Value> {
    let (module, qualname) = match base {
        Base::Native(spec) => (spec.module, spec.name),
        Base::Named(module, qualname) | Base::Imported(module, qualname, _) => (module, qualname),
    };
    let mut parts = qualname.split('.');
    let head = parts.next().unwrap_or(qualname);
    let mut object = c.host.module_value(module, head, Value::None)?;
    for part in parts {
        object = c.host.borrow_attr(&object, part)?;
    }
    Ok(object)
}

/// The class object a method of `base` was defined in (`__class__`): the
/// class `_native_install` registered for a native class.
fn defining(c: &Ctx<'_>, base: Base) -> Result<Value> {
    match base {
        Base::Native(spec) => match c.host.native_class_object(spec)? {
            Some(class) => Ok(class),
            None => global(c, base),
        },
        Base::Imported(_, _, spec) => defining(c, Base::Native(spec)),
        Base::Named(..) => global(c, base),
    }
}

/// The module and qualified name a runtime reads for `base`.
fn spelling(base: Base) -> (&'static str, &'static str) {
    match base {
        Base::Native(spec) => (spec.module, spec.name),
        Base::Named(module, qualname) | Base::Imported(module, qualname, _) => (module, qualname),
    }
}

/// The view of a Hosted instance receiver: a native caller's base call on
/// it runs on its owning runtime, so a Python replacement is honoured.
fn hosted_receiver(v: Option<&Value>) -> Result<Option<Arc<dyn instance::HostView>>> {
    let Some(state) = v.and_then(instance::of) else {
        return Ok(None);
    };
    instance::view(&state)
}

fn no_class_attribute(base: Base, name: &str) -> crate::NativeError {
    Error::Attribute(format!(
        "type object '{}' has no attribute '{name}'",
        base.display()
    ))
    .into()
}

/// `Base.name(*args, **kwargs)`, where `args[0]` is usually `self`.
pub fn call_on_class(
    c: &Ctx<'_>,
    base: Base,
    name: &str,
    args: Vec<Value>,
    kwargs: Vec<(String, Value)>,
) -> Result<Value> {
    if c.host.exports_containers() {
        let class = global(c, base)?;
        let function = c.host.borrow_attr(&class, name)?;
        return c.host.call_kw_preserving(&function, args, kwargs);
    }
    if let Some(view) = hosted_receiver(args.first())? {
        let (module, qualname) = spelling(base);
        return view.call_on_class(module, qualname, name, args[1..].to_vec(), kwargs);
    }
    native_on_class(c, base, name, args, kwargs)
}

/// Without a runtime: the table method the native MRO of `base` finds.
fn native_on_class(
    c: &Ctx<'_>,
    base: Base,
    name: &str,
    args: Vec<Value>,
    kwargs: Vec<(String, Value)>,
) -> Result<Value> {
    match base {
        Base::Native(spec) | Base::Imported(_, _, spec) => match class::find_method(spec, name) {
            Some(op) => run(c, op, args, kwargs),
            // A tuple subclass inherits its namedtuple's `__new__` (A7.3c).
            None if name == "__new__" && super::tuple::layout(spec).is_some() => {
                super::tuple::new(c, &args, &kwargs)
            }
            None => native_object_method(c, name, &args, &kwargs)
                .unwrap_or_else(|| Err(no_class_attribute(base, name))),
        },
        Base::Named("builtins", builtin @ ("dict" | "list")) if name == "__new__" => {
            builtin_new(c, builtin, &args)
        }
        Base::Named("builtins", "tuple") if name == "__new__" => {
            super::tuple::tuple_new(c, &args, &kwargs)
        }
        Base::Named("builtins", "object") => native_object_method(c, name, &args, &kwargs)
            .unwrap_or_else(|| Err(no_class_attribute(base, name))),
        Base::Named("builtins", "dict" | "list") | Base::Named("collections", "OrderedDict") => {
            builtin_descriptor(c, base, name, args, kwargs)
        }
        Base::Named(module, qualname) => Err(Error::Unsupported(format!(
            "{module}.{qualname}.{name} without a Python runtime"
        ))
        .into()),
    }
}

/// The few `object` methods a native class inherits and a source calls
/// explicitly: `object.__init__(self)`, which accepts no further arguments
/// once a class defines its own `__init__`.
fn native_object_method(
    c: &Ctx<'_>,
    name: &str,
    args: &[Value],
    kwargs: &[(String, Value)],
) -> Option<Result<Value>> {
    match name {
        // `object.__setattr__`/`__delattr__`: the generic setter, which a
        // class's own `__setattr__` reaches explicitly (A6.7).
        "__setattr__" if args.len() == 3 && kwargs.is_empty() => {
            let name = match &args[1] {
                Value::Str(s) => s.to_string(),
                v => {
                    return Some(Err(Error::Type(format!(
                        "attribute name must be string, not '{}'",
                        c.host.type_name(v)
                    ))
                    .into()));
                }
            };
            Some(
                super::attr::generic_set(c, &args[0], &name, args[2].clone()).map(|()| Value::None),
            )
        }
        "__delattr__" if args.len() == 2 && kwargs.is_empty() => {
            let name = match &args[1] {
                Value::Str(s) => s.to_string(),
                v => {
                    return Some(Err(Error::Type(format!(
                        "attribute name must be string, not '{}'",
                        c.host.type_name(v)
                    ))
                    .into()));
                }
            };
            Some(super::attr::generic_del(c, &args[0], &name).map(|()| Value::None))
        }
        "__init__" if args.is_empty() => Some(Err(Error::Type(
            "descriptor '__init__' of 'object' object needs an argument".into(),
        )
        .into())),
        "__init__" if args.len() == 1 && kwargs.is_empty() => Some(Ok(Value::None)),
        "__init__" => {
            // CPython names the receiver's class when it inherits
            // `object.__init__` (contract A7.6).
            let inherited = receiver_spec(&args[0])
                .is_some_and(|spec| class::find_method(spec, "__init__").is_none());
            let owner = match receiver_spec(&args[0]) {
                Some(spec) if inherited => spec.name,
                _ => "object",
            };
            Some(Err(Error::Type(format!(
                "{owner}.__init__() takes exactly one argument (the instance to initialize)"
            ))
            .into()))
        }
        "__new__" => Some(object_new(c, args, kwargs)),
        // `object.__hash__(self)`: the identity hash (contract A2.4), what
        // `super().__hash__()` reaches.
        "__hash__" if args.len() == 1 && kwargs.is_empty() => Some(match &args[0] {
            Value::Shared(o) => Ok(Value::int((o.identity() >> 4) as i64)),
            v => Err(Error::Unsupported(format!(
                "object.__hash__ of a native {} value",
                v.builtin_type_name().unwrap_or("object")
            ))
            .into()),
        }),
        "__hash__" => Some(Err(wrapper_arity("__hash__", args, 0))),
        // `object.__eq__`/`__ne__`: identity, else NotImplemented.
        "__eq__" | "__ne__" if args.len() == 2 && kwargs.is_empty() => {
            let same = match (&args[0], &args[1]) {
                (Value::Shared(x), Value::Shared(y)) => x.is(y),
                _ => false,
            };
            Some(Ok(match (name, same) {
                (_, false) => Value::NotImplemented,
                ("__eq__", true) => Value::Bool(true),
                _ => Value::Bool(false),
            }))
        }
        "__eq__" | "__ne__" => Some(Err(wrapper_arity(name, args, 1))),
        _ => None,
    }
}

/// A slot wrapper's arity error (`object.__hash__(a, b)`), `expected`
/// arguments after the receiver.
fn wrapper_arity(name: &str, args: &[Value], expected: usize) -> crate::NativeError {
    if args.is_empty() {
        return Error::Type(format!(
            "descriptor '{name}' of 'object' object needs an argument"
        ))
        .into();
    }
    let plural = if expected == 1 { "" } else { "s" };
    Error::Type(format!(
        "expected {expected} argument{plural}, got {}",
        args.len() - 1
    ))
    .into()
}

/// The native class of an engine instance.
fn receiver_spec(v: &Value) -> Option<&'static ClassSpec> {
    instance::of(v).and_then(|s| instance::spec(&s).ok())
}

/// `object.__new__(cls, *args, **kwargs)` natively (contract A7.6): CPython's
/// `object_new` checks, then a plain instance of the registered class.
fn builtin_new(c: &Ctx<'_>, builtin: &str, args: &[Value]) -> Result<Value> {
    let Some(first) = args.first() else {
        return Err(Error::Type(format!("{builtin}.__new__(): not enough arguments")).into());
    };
    let empty = || match builtin {
        "dict" => Value::Shared(super::dict::new(super::dict::Flavor::Dict).object()),
        _ => Value::Shared(super::list::new(Vec::new()).object()),
    };
    let (spec, identity, name) = match first {
        Value::ClassIdentity(identity) => {
            let info = identity.info()?;
            if info.module.as_ref() == "builtins" && info.name.as_ref() == builtin {
                return Ok(empty());
            }
            (
                class::spec(&format!("{}.{}", info.module, info.name)),
                identity.clone(),
                info.name,
            )
        }
        Value::Class(name) if &**name == builtin => return Ok(empty()),
        Value::Builtin(name) if *name == builtin => return Ok(empty()),
        Value::Builtin(name)
            if matches!(
                super::value::attribute(c, first, "__class__")?,
                Some(Value::Builtin("type"))
            ) =>
        {
            return Err(Error::Type(format!(
                "{builtin}.__new__({name}): {name} is not a subtype of {builtin}"
            ))
            .into());
        }
        Value::Class(name) => {
            let spec = class::all().find(|spec| spec.name == &**name || spec.key == &**name);
            let Some(spec) = spec else {
                return Err(Error::Type(format!(
                    "{builtin}.__new__({name}): {name} is not a subtype of {builtin}"
                ))
                .into());
            };
            (Some(spec), spec.identity(), std::sync::Arc::from(spec.name))
        }
        _ => {
            return Err(Error::Type(format!(
                "{builtin}.__new__(X): X is not a type object ({})",
                c.host.type_name(first)
            ))
            .into());
        }
    };
    let Some(spec) = spec.filter(|spec| match builtin {
        "dict" => class::layout(spec) == class::Layout::DictSubclass,
        _ => class::layout(spec) == class::Layout::ListSubclass,
    }) else {
        return Err(Error::Type(format!(
            "{builtin}.__new__({name}): {name} is not a subtype of {builtin}"
        ))
        .into());
    };
    // These allocators deliberately bypass __new__, __init__ and abstract
    // checks. Extra positional/keyword arguments are ignored, as in CPython.
    Ok(Value::Shared(instance::new(spec, identity).object()))
}

fn object_new(c: &Ctx<'_>, args: &[Value], kwargs: &[(String, Value)]) -> Result<Value> {
    let Some(first) = args.first() else {
        return Err(Error::Type("object.__new__(): not enough arguments".into()).into());
    };
    let Value::ClassIdentity(cls) = first else {
        let kind = match first {
            Value::Shared(o) => o.kind().to_string(),
            v => v.builtin_type_name().unwrap_or("object").to_string(),
        };
        return Err(Error::Type(format!(
            "object.__new__(X): X is not a type object ({kind})"
        ))
        .into());
    };
    let info = cls.info()?;
    let key = format!("{}.{}", info.module, info.name);
    let spec = class::spec(&key)
        .ok_or_else(|| Error::Unsupported(format!("object.__new__({key}) natively")))?;
    super::init::check_abstract(c, spec, &info.name)?;
    if args.len() > 1 || !kwargs.is_empty() {
        if class::find_method(spec, "__new__").is_some() {
            return Err(Error::Type(
                "object.__new__() takes exactly one argument (the type to instantiate)".into(),
            )
            .into());
        }
        if class::find_method(spec, "__init__").is_none() {
            super::init::reject_arguments(&info.name, args.len() - 1, kwargs.len())?;
        }
    }
    match class::layout(spec) {
        class::Layout::DictSubclass | class::Layout::ListSubclass => {
            let builtin = if class::layout(spec) == class::Layout::DictSubclass {
                "dict"
            } else {
                "list"
            };
            return Err(Error::Type(format!(
                "object.__new__({}) is not safe, use {builtin}.__new__()",
                info.name
            ))
            .into());
        }
        class::Layout::TupleSubclass { .. } => {
            return Err(Error::Type(format!(
                "object.__new__({}) is not safe, use tuple.__new__()",
                info.name
            ))
            .into());
        }
        // A Basic-backed instance needs its node (`Basic.__new__`).
        class::Layout::BasicBacked | class::Layout::BasicSlots { .. } => {
            return Err(Error::Unsupported(format!(
                "object.__new__({}) of a Basic-backed class natively",
                info.name
            ))
            .into());
        }
        _ => {}
    }
    Ok(Value::Shared(instance::new(spec, cls.clone()).object()))
}

fn run(
    c: &Ctx<'_>,
    op: &'static crate::Op,
    args: Vec<Value>,
    kwargs: Vec<(String, Value)>,
) -> Result<Value> {
    let bound = crate::bind(
        op,
        args,
        kwargs.iter().map(|(k, v)| (k.as_str(), v.clone())),
    )?;
    op.run(c, &bound)
}

/// `super().name(*args, **kwargs)` in a method that `defined_in` defines,
/// with receiver `this` (bound: `self` is not repeated in `args`).
pub fn call_super(
    c: &Ctx<'_>,
    this: &Value,
    defined_in: Base,
    name: &str,
    args: Vec<Value>,
    kwargs: Vec<(String, Value)>,
) -> Result<Value> {
    if (this.is_none() || c.host.same_object(this, &Value::None))
        && let Base::Native(spec) | Base::Imported(_, _, spec) = defined_in
    {
        return Err(Error::Type(format!(
            "super(type, obj): obj (instance of NoneType) is not an instance or subtype of type ({}).",
            spec.name
        ))
        .into());
    }
    if c.host.exports_containers() {
        let class = defining(c, defined_in)?;
        // A super proxy is an opaque runtime object, not a mathematical
        // result to normalize and then immediately convert back for lookup.
        let constructor = c
            .host
            .module_value("builtins", "super", Value::Builtin("super"))?;
        let proxy = c
            .host
            .call_kw_preserving(&constructor, vec![class, this.clone()], vec![])?;
        let function = c.host.borrow_attr(&proxy, name)?;
        // __new__ is static: unlike an ordinary bound super method it
        // receives the class explicitly, as in the native branch below.
        let args = if name == "__new__" {
            std::iter::once(this.clone()).chain(args).collect()
        } else {
            args
        };
        return c.host.call_kw_preserving(&function, args, kwargs);
    }
    if let Some(view) = hosted_receiver(Some(this))? {
        let defined = match defined_in {
            Base::Native(spec) | Base::Imported(_, _, spec) => spec,
            Base::Named(..) => {
                return Err(Error::Unsupported("super() of a named class natively".into()).into());
            }
        };
        return view.call_super(defined, name, args, kwargs);
    }
    let (Base::Native(spec) | Base::Imported(_, _, spec)) = defined_in else {
        return Err(Error::Unsupported(format!(
            "super() in {} without a Python runtime",
            defined_in.display()
        ))
        .into());
    };
    // `super().__new__(cls, ...)`: the receiver is the class (A7.3c).
    if let Value::ClassIdentity(cls) = this {
        let info = cls.info()?;
        let receiver = class::spec(&format!("{}.{}", info.module, info.name)).ok_or_else(|| {
            Error::Type("super(type, obj): obj must be an instance or subtype of type".into())
        })?;
        let mut after = class::mro(receiver).skip_while(|s| !std::ptr::eq(*s, spec));
        if after.next().is_none() {
            return Err(Error::Type(
                "super(type, obj): obj must be an instance or subtype of type".into(),
            )
            .into());
        }
        let positional: Vec<Value> = if name == "__new__" {
            std::iter::once(this.clone()).chain(args).collect()
        } else {
            args
        };
        for base in after {
            if let Some(op) = base.method(name) {
                return run(c, op, positional, kwargs);
            }
        }
        if name == "__new__" {
            if super::tuple::layout(receiver).is_some() {
                return super::tuple::new(c, &positional, &kwargs);
            }
            return object_new(c, &positional, &kwargs);
        }
        return Err(Error::Attribute(format!("'super' object has no attribute '{name}'")).into());
    }
    // `type(self).__mro__` after `spec`, natively.
    let receiver = instance::of(this)
        .map(|s| instance::spec(&s))
        .transpose()?
        .ok_or_else(|| {
            Error::Type("super(type, obj): obj must be an instance or subtype of type".into())
        })?;
    let mut after = class::mro(receiver).skip_while(|s| !std::ptr::eq(*s, spec));
    if after.next().is_none() {
        return Err(Error::Type(
            "super(type, obj): obj must be an instance or subtype of type".into(),
        )
        .into());
    }
    let positional = std::iter::once(this.clone())
        .chain(args)
        .collect::<Vec<_>>();
    for base in after {
        if let Some(op) = base.method(name) {
            return run(c, op, positional, kwargs);
        }
    }
    // Past the native classes: a `dict`/`list` subclass's builtin base.
    // Initializers are descriptors, not ordinary builtin methods. In
    // particular dict.__init__ accepts keyword fields and list.__init__
    // replaces its storage; use the same implementation as explicit bases.
    if name == "__init__"
        && let Some(items) = super::instance::base(this)?
    {
        super::init::builtin_init(c, &items, &positional[1..], &kwargs)?;
        return Ok(Value::None);
    }
    if kwargs.is_empty()
        && let Some(items) = super::instance::base(this)?
        && let Some(r) = super::builtins::call(c, &items, name, &positional[1..])?
    {
        return Ok(r);
    }
    native_object_method(c, name, &positional, &kwargs).unwrap_or_else(|| {
        Err(Error::Attribute(format!("'super' object has no attribute '{name}'")).into())
    })
}

/// `Base.name` read on the class (recipe gate "class attributes"): the
/// runtime's class attribute, or natively the native class namespace.
pub fn class_get(c: &Ctx<'_>, base: Base, name: &str) -> Result<Value> {
    if c.host.exports_containers() {
        return c.host.borrow_attr(&global(c, base)?, name);
    }
    if let Base::Native(spec) | Base::Imported(_, _, spec) = base
        && let Some(v) = class::class_attr(c, spec, name)?
    {
        return Ok(v);
    }
    Err(no_class_attribute(base, name))
}

/// `del Base.name` on the class.
pub fn class_del(c: &Ctx<'_>, base: Base, name: &str) -> Result<()> {
    if c.host.exports_containers() {
        return c
            .host
            .call_function(
                "builtins",
                "delattr",
                vec![global(c, base)?, Value::str(name)],
                vec![],
            )
            .map(drop);
    }
    match base {
        Base::Native(spec) | Base::Imported(_, _, spec) => {
            if let Some(view) = class::class_view(spec) {
                return view.del(name);
            }
            super::type_attrs::check_del(spec.name, name)?;
            super::dict::del_item(c, &class::namespace(spec), &Value::str(name))
                .map_err(|_| no_class_attribute(base, name))
        }
        Base::Named(module, qualname) => Err(Error::Unsupported(format!(
            "deleting {module}.{qualname}.{name} without a Python runtime"
        ))
        .into()),
    }
}

/// `Base.name = value` on the class.
pub fn class_set(c: &Ctx<'_>, base: Base, name: &str, value: Value) -> Result<()> {
    if c.host.exports_containers() {
        return c.host.set_attr(&global(c, base)?, name, value);
    }
    match base {
        Base::Native(spec) | Base::Imported(_, _, spec) => match class::class_view(spec) {
            // The runtime's class object, once installed (contract A7.7).
            Some(view) => view.set(name, value),
            None => {
                super::type_attrs::check_set(c, spec.name, name, &value)?;
                super::dict::set_item(c, &class::namespace(spec), Value::str(name), value)
            }
        },
        Base::Named(module, qualname) => Err(Error::Unsupported(format!(
            "setting {module}.{qualname}.{name} without a Python runtime"
        ))
        .into()),
    }
}

/// A module global the source reads at the call (recipe gate "live
/// constructor bindings"): `OrderedDict`, `Dummy`, `SubsSet`. The runtime's
/// current binding of `module.name` (`sympy.` read from bela's module), or
/// `native` without a runtime.
pub fn global_value(c: &Ctx<'_>, module: &str, name: &str, native: Value) -> Result<Value> {
    c.host.module_value(module, name, native)
}

/// `name(*args, **kwargs)` for a module global the source calls: its live
/// binding with a runtime, `native` otherwise.
pub fn call_global(
    c: &Ctx<'_>,
    module: &str,
    name: &str,
    args: Vec<Value>,
    kwargs: Vec<(String, Value)>,
    native: impl FnOnce(&Ctx<'_>, Vec<Value>) -> Result<Value>,
) -> Result<Value> {
    if c.host.exports_containers() {
        let f = c.host.module_value(module, name, Value::None)?;
        return c.host.call_kw_preserving(&f, args, kwargs);
    }
    native(c, args)
}

/// A module-level helper the source calls (recipe gate "helper
/// functions"): the shared kernel `native` while the module's binding is
/// still the table operation `op_name` (or no runtime exists), and the
/// replacement, called with the source's arguments, once a caller rebound
/// it.
pub fn call_helper(
    c: &Ctx<'_>,
    module: &str,
    op_name: &'static str,
    args: Vec<Value>,
    native: impl FnOnce(&Ctx<'_>, Vec<Value>) -> Result<Value>,
) -> Result<Value> {
    match c.host.module_operation(module, op_name)? {
        Value::Builtin(_) => native(c, args),
        replaced => c.host.call_object(&replaced, args),
    }
}

/// `type(obj)`: the class object a kernel constructs through
/// (`type(self)(...)`, a classmethod's `cls(...)`), live for runtime objects.
pub fn type_of(c: &Ctx<'_>, obj: &Value) -> Result<Value> {
    if let Some(state) = instance::of(obj) {
        return match instance::split(&state)? {
            instance::Split::Native(class, ..) => Ok(Value::ClassIdentity(class)),
            instance::Split::Hosted(view) => c.host.borrow_attr(&view.object()?, "__class__"),
        };
    }
    c.host.borrow_attr(obj, "__class__")
}

/// `cls(*args, **kwargs)` for a class value (a classmethod's `cls`, or
/// [`type_of`]): the class's own construction, subclasses included.
pub fn construct(
    c: &Ctx<'_>,
    cls: &Value,
    args: Vec<Value>,
    kwargs: Vec<(String, Value)>,
) -> Result<Value> {
    if !c.host.exports_containers() {
        // Retained native functions/methods and constructors must execute in
        // this caller's context. Host's generic fallback has no Ctx argument
        // and otherwise reconstructs one with NativeHost, losing callbacks.
        if let Value::ClassIdentity(class) = cls {
            return crate::class_identity::Identity::construct(class, c, &args, &kwargs);
        }
        if let Some(result) = super::callable::call(c, cls, &args, &kwargs) {
            return result;
        }
    }
    if !c.host.exports_containers()
        && let Value::Class(name) = cls
    {
        if let Some(spec) = super::class::all().find(|spec| spec.name == name.as_ref()) {
            return crate::class_identity::Identity::construct(&spec.identity(), c, &args, &kwargs);
        }
        // Immutable mathematical classes can expose a shared __new__ without
        // needing an instance layout. Resolve their constructor from the same
        // operation table as their ordinary class methods.
        if let Some(op) = crate::ops::find(&format!("{name}.__new__"))
            && op.staticmethod
        {
            let positional = std::iter::once(cls.clone()).chain(args).collect();
            return op.run(c, &crate::bind(op, positional, kwargs)?);
        }
    }
    c.host.call_kw_preserving(cls, args, kwargs)
}

/// The methods the native builtins implement, by class.
const DICT_METHODS: &[&str] = &[
    "__eq__",
    "__ne__",
    "__init__",
    "update",
    "get",
    "pop",
    "popitem",
    "clear",
    "keys",
    "values",
    "items",
    "copy",
    "__iter__",
    "__repr__",
    "__len__",
    "__getitem__",
    "__setitem__",
    "__contains__",
];
const ORDERED_METHODS: &[&str] = &["move_to_end"];
const LIST_METHODS: &[&str] = &[
    "__init__",
    "extend",
    "append",
    "reverse",
    "sort",
    "insert",
    "pop",
    "remove",
    "clear",
    "copy",
    "index",
    "__iter__",
    "__repr__",
    "__len__",
    "__getitem__",
];

/// Resolve an inherited builtin descriptor before evaluating arguments.
/// Argument callbacks may subsequently shadow the method on the instance.
pub fn builtin_method_base(part: &Value, name: &str) -> Result<Option<Base>> {
    if let Some(d) = super::dict::of(part) {
        if DICT_METHODS.contains(&name) {
            return Ok(Some(Base::Named("builtins", "dict")));
        }
        if super::dict::flavor(&d)? == super::dict::Flavor::OrderedDict
            && ORDERED_METHODS.contains(&name)
        {
            return Ok(Some(Base::Named("collections", "OrderedDict")));
        }
    }
    if super::list::of(part).is_some() && LIST_METHODS.contains(&name) {
        return Ok(Some(Base::Named("builtins", "list")));
    }
    Ok(None)
}

/// `dict.m(self, ...)` / `list.m(...)` / `OrderedDict.m(...)` natively: the
/// named class's own descriptor, with CPython's receiver checks, then the
/// builtin implementation on the receiver (a builtin subclass instance's
/// builtin part).
fn builtin_descriptor(
    c: &Ctx<'_>,
    base: Base,
    name: &str,
    args: Vec<Value>,
    kwargs: Vec<(String, Value)>,
) -> Result<Value> {
    let class = base.display();
    let known = match class {
        "dict" => DICT_METHODS.contains(&name),
        "OrderedDict" => DICT_METHODS.contains(&name) || ORDERED_METHODS.contains(&name),
        _ => LIST_METHODS.contains(&name),
    };
    if !known {
        return Err(no_class_attribute(base, name));
    }
    // Slot wrappers (`dict.__init__`, `list.__len__`) word their receiver
    // errors differently from method descriptors (`dict.get`).
    let wrapper = matches!(
        name,
        "__init__" | "__iter__" | "__repr__" | "__len__" | "__setitem__" | "__eq__" | "__ne__"
    );
    let Some(receiver) = args.first() else {
        return Err(Error::Type(if wrapper {
            format!("descriptor '{name}' of '{class}' object needs an argument")
        } else {
            format!("unbound method {class}.{name}() needs an argument")
        })
        .into());
    };
    if !kwargs.is_empty() && !matches!(name, "__init__" | "update") {
        return Err(Error::Type(format!("{class}.{name}() takes no keyword arguments")).into());
    }
    let target = super::instance::base(receiver)?.unwrap_or_else(|| receiver.clone());
    let applies = match class {
        "dict" => super::dict::of(&target).is_some(),
        "OrderedDict" => super::dict::of(&target)
            .map(|d| super::dict::flavor(&d))
            .transpose()?
            .is_some_and(|f| f == super::dict::Flavor::OrderedDict),
        _ => super::list::of(&target).is_some(),
    };
    if !applies {
        let kind = match receiver {
            Value::Shared(o) => o.kind().to_string(),
            v => v.builtin_type_name().unwrap_or("object").to_string(),
        };
        return Err(Error::Type(if wrapper {
            format!("descriptor '{name}' requires a '{class}' object but received a '{kind}'")
        } else {
            format!("descriptor '{name}' for '{class}' objects doesn't apply to a '{kind}' object")
        })
        .into());
    }
    // The initializers and `dict.update` take keywords (contract A7.6).
    match (name, super::dict::of(&target), super::list::of(&target)) {
        ("__init__", ..) => {
            super::init::builtin_init(c, &target, &args[1..], &kwargs)?;
            return Ok(Value::None);
        }
        ("update", Some(d), _) => {
            super::init::dict_update(c, &d, "update", &args[1..], &kwargs)?;
            return Ok(Value::None);
        }
        ("extend", _, Some(l)) => {
            if args.len() != 2 {
                return Err(Error::Type(format!(
                    "list.extend() takes exactly one argument ({} given)",
                    args.len() - 1
                ))
                .into());
            }
            super::init::list_extend(c, &l, &args[1])?;
            return Ok(Value::None);
        }
        _ => {}
    }
    super::builtins::call(c, &target, name, &args[1..])?
        .ok_or_else(|| no_class_attribute(base, name))
}

/// `func(*star, **kwargs)` (G20): `star` unpacked as CPython does, with
/// its diagnostic for a non-iterable (`sympy.functions.elementary.
/// trigonometric.sin() argument after * must be an iterable, not
/// NoneType`), then the call (a function class's `evaluate=` keyword is
/// honoured natively).
pub fn call_star(
    c: &Ctx<'_>,
    func: &Value,
    star: &Value,
    kwargs: Vec<(String, Value)>,
) -> Result<Value> {
    let args = star_items(c, func, star)?;
    if kwargs.is_empty() {
        return c.host.call_object(func, args);
    }
    c.host.call_kw_preserving(func, args, kwargs)
}

/// The items of `*star` in a call of `func`.
pub fn star_items(c: &Ctx<'_>, func: &Value, star: &Value) -> Result<Vec<Value>> {
    match star {
        Value::Tuple(items) | Value::List(items) => return Ok(items.clone()),
        _ => {}
    }
    if let Some(items) = super::tuple::items(star)? {
        return Ok(items);
    }
    if let Some(l) = super::list::of(star) {
        return super::list::items(&l);
    }
    let iterable = !matches!(
        star,
        Value::None | Value::NotImplemented | Value::Bool(_) | Value::Int(_) | Value::Float(_)
    );
    let it = if iterable {
        match super::iter::of(c, star) {
            Ok(it) => Some(it),
            Err(crate::NativeError::Core(Error::Type(_))) => None,
            Err(e) => return Err(e),
        }
    } else {
        None
    };
    let Some(it) = it else {
        return Err(Error::Type(format!(
            "{} argument after * must be an iterable, not {}",
            function_str(c, func),
            c.host.type_name(star)
        ))
        .into());
    };
    let mut out = Vec::new();
    while let Some(v) = c.host.next_object(&it)? {
        out.push(v);
    }
    Ok(out)
}

/// CPython's `_PyObject_FunctionStr`: `module.qualname()`, without the
/// module for builtins.
pub fn function_str(c: &Ctx<'_>, func: &Value) -> String {
    let text = |name: &str| -> Option<String> {
        super::attr::get(c, func, name)
            .ok()
            .and_then(|v| c.host.format_object(&v).ok())
    };
    let qualname = text("__qualname__").unwrap_or_else(|| match func {
        Value::Function(f) => f.name().to_string(),
        v => c.host.type_name(v),
    });
    match text("__module__") {
        Some(m) if m != "builtins" => format!("{m}.{qualname}()"),
        _ => format!("{qualname}()"),
    }
}

#[cfg(test)]
#[path = "base/caller_context_tests.rs"]
mod caller_context_tests;
