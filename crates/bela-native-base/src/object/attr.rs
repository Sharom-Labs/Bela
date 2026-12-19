//! Ordinary attribute access (contract A6.1): what `obj.name`,
//! `obj.name = v`, `del obj.name` and `obj.name(*args)` do.
//!
//! A runtime object (a Python view, or any host object) uses the runtime's
//! own operations. A native instance resolves in CPython's order: a data
//! descriptor (spec property), then the instance dict, then a method (a
//! non-data descriptor), then `AttributeError`.
use crate::{Ctx, Op, Result, Value};
use bela_core::Error;

use super::{dict, instance};

fn no_attribute(state: &instance::State, name: &str) -> Result<crate::NativeError> {
    let class = instance::class(state)?;
    Ok(Error::Attribute(format!(
        "'{}' object has no attribute '{name}'",
        class.info()?.name
    ))
    .into())
}

/// Ordinary lookup with only AttributeError suppressed, preserving the
/// original object. Attached hosts can avoid constructing a missing-attribute
/// exception; native-only views still use their owning runtime's lookup.
pub fn optional(c: &Ctx<'_>, obj: &Value, name: &str) -> Result<Option<Value>> {
    if c.host.exports_containers() {
        return c.host.optional_attribute(obj, name);
    }
    match get(c, obj, name) {
        Ok(value) => Ok(Some(value)),
        Err(error) if crate::error::exception_class(&error) == Some("AttributeError") => Ok(None),
        Err(error) => Err(error),
    }
}

/// `getattr(obj, name)`.
pub fn get(c: &Ctx<'_>, obj: &Value, name: &str) -> Result<Value> {
    // Builtin integer metadata is intrinsic, also in an unattached runtime.
    // bool inherits these properties but its numerator is an int, not a bool.
    if !c.host.exports_containers() {
        match (obj, name) {
            (Value::Int(_), "numerator") => return Ok(obj.clone()),
            (Value::Bool(value), "numerator") => return Ok(Value::Int(i64::from(*value).into())),
            (Value::Int(_) | Value::Bool(_), "denominator") => return Ok(Value::Int(1.into())),
            _ => {}
        }
    }
    // An opaque owner's declared attribute protocol, without probing its
    // concrete type or manufacturing an adapter object to read metadata.
    if let Value::Payload(payload) = obj
        && let Some(get) = payload.descriptor().spec().protocols.get_attr
        && let crate::payload::Attempt::Handled(value) = get(payload, c, name)?
    {
        return Ok(value);
    }
    if !c.host.exports_containers()
        && let Some(result) = super::property::attribute(obj, name)
    {
        return result;
    }
    if !c.host.exports_containers()
        && let Some(function) = super::callable::function_of(obj)
    {
        match name {
            "__name__" => return Ok(Value::str(function.name)),
            "__qualname__" => return Ok(Value::str(function.qualname)),
            "__module__" => return Ok(Value::str(function.module)),
            _ => {}
        }
    }
    if !c.host.exports_containers()
        && let Some(instance) = super::class::legacy_instance(c, obj)?
    {
        return get(c, &instance, name);
    }
    if !c.host.exports_containers()
        && let Value::ClassIdentity(identity) = obj
    {
        let info = identity.info()?;
        let key = format!("{}.{}", info.module, info.qualname);
        let spec = super::class::spec(&key);
        return match name {
            "__class__" => c.host.class_of(obj),
            "__name__" => Ok(Value::str(&info.name)),
            "__qualname__" => Ok(Value::str(&info.qualname)),
            "__module__" => Ok(Value::str(&info.module)),
            "__bases__" => Ok(Value::Tuple(
                identity
                    .bases()?
                    .into_iter()
                    .map(Value::ClassIdentity)
                    .collect(),
            )),
            "__slots__" if spec.is_some() => Ok(Value::Tuple(
                instance::slot_names(spec.unwrap())
                    .iter()
                    .map(|s| Value::str(s))
                    .collect(),
            )),
            _ => {
                if let Some(spec) = spec {
                    if let Some(property) = super::class::find_property(spec, name) {
                        return Ok(super::property::descriptor(property));
                    }
                    if name == "_fields"
                        && let Some(fields) = super::tuple::class_field_names(spec)
                    {
                        return Ok(fields);
                    }
                    if let Some(op) = super::class::find_method(spec, name)
                        .filter(|op| !op.is_instance_protocol())
                    {
                        return Ok(if op.classmethod {
                            super::callable::bound(obj.clone(), op)
                        } else {
                            Value::Builtin(op.name)
                        });
                    }
                    if let Some(v) = super::class::class_attr(c, spec, name)? {
                        return Ok(v);
                    }
                    if name == "__new__"
                        && matches!(
                            super::class::layout(spec),
                            super::class::Layout::Dict | super::class::Layout::Slots { .. }
                        )
                    {
                        return Ok(super::callable::base_method(
                            super::base::Base::Native(spec),
                            "__new__",
                        ));
                    }
                }
                Err(Error::Attribute(format!(
                    "type object '{}' has no attribute '{name}'",
                    info.name
                ))
                .into())
            }
        };
    }
    if name == "default_factory"
        && let Some(d) = dict::of(obj)
        && dict::flavor(&d)? == dict::Flavor::DefaultDict
    {
        return dict::default_factory(&d);
    }
    let Some(state) = instance::of(obj) else {
        // Payload protocols must see the caller's arena. Other legacy values
        // keep Host's attribute precedence (notably old fraction fields).
        if !c.host.exports_containers()
            && matches!(obj, Value::Payload(_))
            && let Some(value) = super::value::attribute(c, obj, name)?
        {
            return Ok(value);
        }
        // Engine values have concrete class metadata too. Foreign and
        // runtime-record objects must still run their own lookup; general
        // instances are handled below, including hosted __class__ overrides.
        if !c.host.exports_containers()
            && name == "__class__"
            && !matches!(obj, Value::Foreign(_) | Value::RuntimeObject(_))
            && (matches!(obj, Value::Expr(_)) || obj.builtin_type_name().is_some())
        {
            // A primitive's builtin class (object-L, A6.4) keeps its own
            // metadata (`__name__`, `__module__`); an expression's class is
            // its SymPy class.
            if !matches!(obj, Value::Expr(_))
                && let Some(class) = super::value::attribute(c, obj, "__class__")?
            {
                return Ok(class);
            }
            return c.host.class_of(obj);
        }
        return c.host.borrow_attr(obj, name);
    };
    let (_, spec, d) = match instance::split(&state)? {
        instance::Split::Hosted(view) => {
            // Attached callers can retain the physical runtime result, just
            // like call()/call_kw(). Do not round-trip an attribute through
            // the native-only view codec (which snapshots tuples and views).
            if c.host.exports_containers() {
                return c.host.borrow_attr(obj, name);
            }
            return view.get_attr(name);
        }
        instance::Split::Native(class, spec, dict) => (class, spec, dict),
    };
    if name == "__class__" {
        return Ok(Value::ClassIdentity(instance::class(&state)?));
    }
    if let Some(property) = super::class::find_property(spec, name) {
        return (property.get)(c, obj);
    }
    // A namedtuple field: a read-only data descriptor (A7.3c).
    if let Some(v) = super::tuple::field(spec, obj, name)? {
        return Ok(v);
    }
    // `Basic.args` (a property): the node's arguments.
    if name == "args"
        && let Some(node) = instance::node(&state)?
    {
        if let Some(raw) = instance::raw_args(&state)? {
            return Ok(Value::Tuple(raw));
        }
        return Ok(Value::Tuple(
            node.args().iter().cloned().map(Value::Expr).collect(),
        ));
    }
    // Slots are data descriptors too: they win over the instance dict.
    if let Some(i) = instance::slot_index(spec, name) {
        // Native slot or Hosted delegation, chosen in one lock acquisition.
        return match instance::slot_access(&state, i, None)? {
            instance::SlotAccess::Hosted(view) => view.get_attr(name),
            instance::SlotAccess::Native(v) => {
                v.ok_or_else(|| no_attribute(&state, name).unwrap_or_else(|e| e))
            }
        };
    }
    // A dict-layout class's implicit __dict__ is a data descriptor, not an
    // entry in that dict. Explicit class definitions still take precedence.
    if name == "__dict__"
        && instance::has_dict(spec)
        && super::class::first_entry(spec, name).is_none()
    {
        return Ok(Value::Shared(d.object()));
    }
    let key = Value::str(name);
    if instance::has_dict(spec) && dict::contains(c, &d, &key)? {
        return dict::get_item(c, &d, &key);
    }
    // Basic's private argument descriptor reads the same retained arguments
    // as args, unless a non-default source-slot write stored an override.
    if name == "_args"
        && let Some(node) = instance::node(&state)?
    {
        if let Some(raw) = instance::raw_args(&state)? {
            return Ok(Value::Tuple(raw));
        }
        return Ok(Value::Tuple(
            node.args().iter().cloned().map(Value::Expr).collect(),
        ));
    }
    if let Some(op) = super::class::find_method(spec, name) {
        // A method (a non-data descriptor) bound to its receiver: the
        // instance, the class for a classmethod, nothing for a staticmethod.
        return Ok(super::callable::bound(receiver(&state, obj, op)?, op));
    }
    // A class attribute (shared class state) along the native MRO.
    if let Some(v) = super::class::class_attr(c, spec, name)? {
        return Ok(v);
    }
    if name == "_fields"
        && let Some(fields) = super::tuple::class_field_names(spec)
    {
        return Ok(fields);
    }
    Err(no_attribute(&state, name)?)
}

/// `setattr(obj, name, value)`.
pub fn set(c: &Ctx<'_>, obj: &Value, name: &str, value: Value) -> Result<()> {
    // A class `__setattr__` (a frozen dataclass's) is the type's slot
    // (contract A6.7): it runs instead of the generic setter.
    if let Some(op) = own_hook(obj, "__setattr__")? {
        return invoke(c, op, obj.clone(), vec![Value::str(name), value]).map(drop);
    }
    generic_set(c, obj, name, value)
}

/// The registered `hook` along the native MRO of a Native instance's class.
fn own_hook(obj: &Value, hook: &str) -> Result<Option<&'static Op>> {
    let Some(state) = instance::of(obj) else {
        return Ok(None);
    };
    Ok(match instance::split(&state)? {
        instance::Split::Native(_, spec, _) => super::class::find_method(spec, hook),
        instance::Split::Hosted(_) => None,
    })
}

/// `object.__setattr__(obj, name, value)`: the generic setter (data
/// descriptors, slots, then the instance dict), whatever the class's own
/// `__setattr__`.
/// The builtin class of a value that is a plain builtin object (no
/// instance `__dict__`): None, numbers, strings, bytes and the builtin
/// containers.
fn builtin_receiver(obj: &Value) -> Option<&'static str> {
    match obj {
        Value::None
        | Value::Bool(_)
        | Value::Int(_)
        | Value::Float(_)
        | Value::Str(_)
        | Value::Bytes(_)
        | Value::List(_)
        | Value::Tuple(_)
        | Value::Dict(_)
        | Value::Set(_)
        | Value::FrozenSet(_) => obj.builtin_type_name(),
        // (An `OrderedDict` has an instance `__dict__`; a `defaultdict`'s
        // class name is qualified: neither is answered here.)
        v if dict::of(v).is_some_and(|d| dict::flavor(&d).ok() == Some(dict::Flavor::Dict)) => {
            Some("dict")
        }
        v if super::list::of(v).is_some() => Some("list"),
        v if super::set::of(v).is_some() => v.builtin_type_name(),
        _ => None,
    }
}

pub fn generic_set(c: &Ctx<'_>, obj: &Value, name: &str, value: Value) -> Result<()> {
    if !c.host.exports_containers()
        && let Value::ClassIdentity(identity) = obj
    {
        let info = identity.info()?;
        if let Some(spec) = super::class::spec(&format!("{}.{}", info.module, info.qualname)) {
            return dict::set_item(c, &super::class::namespace(spec), Value::str(name), value);
        }
    }
    if name == "default_factory"
        && let Some(d) = dict::of(obj)
        && dict::flavor(&d)? == dict::Flavor::DefaultDict
    {
        return dict::set_default_factory(&d, value);
    }
    let Some(state) = instance::of(obj) else {
        return match c.host.set_attr(obj, name, value) {
            // A builtin value has no `__dict__` (G30, primitive
            // receivers): CPython's error, not "unsupported".
            Err(crate::NativeError::Core(Error::Unsupported(_)))
                if let Some(class) = builtin_receiver(obj) =>
            {
                let suffix = if c.host.cpython_minor() < 13 {
                    ""
                } else {
                    " and no __dict__ for setting new attributes"
                };
                Err(Error::Attribute(format!(
                    "'{class}' object has no attribute '{name}'{suffix}"
                ))
                .into())
            }
            other => other,
        };
    };
    let (class, spec, d) = match instance::split(&state)? {
        instance::Split::Hosted(view) => {
            return view.set_attr(name, value);
        }
        instance::Split::Native(class, spec, dict) => (class, spec, dict),
    };
    if let Some(property) = super::class::find_property(spec, name) {
        let set = property.set.ok_or_else(|| {
            Error::Attribute(format!(
                "property '{name}' of '{}' object has no setter",
                class.info().map(|i| i.name.to_string()).unwrap_or_default()
            ))
        })?;
        return set(c, obj, value);
    }
    if super::tuple::is_field(spec, name) {
        return Err(Error::Attribute("can't set attribute".into()).into());
    }
    if let Some(i) = instance::slot_index(spec, name) {
        return match instance::slot_access(&state, i, Some(Some(value.clone())))? {
            instance::SlotAccess::Hosted(view) => view.set_attr(name, value),
            instance::SlotAccess::Native(old) => {
                drop(old);
                Ok(())
            }
        };
    }
    if !instance::has_dict(spec) {
        return Err(Error::Attribute(format!(
            "'{}' object has no attribute '{name}' and no __dict__ for setting new attributes",
            class.info()?.name
        ))
        .into());
    }
    dict::set_item(c, &d, Value::str(name), value)
}

/// `delattr(obj, name)`.
pub fn del(c: &Ctx<'_>, obj: &Value, name: &str) -> Result<()> {
    if let Some(op) = own_hook(obj, "__delattr__")? {
        return invoke(c, op, obj.clone(), vec![Value::str(name)]).map(drop);
    }
    generic_del(c, obj, name)
}

/// `object.__delattr__(obj, name)`: the generic deleter.
pub fn generic_del(c: &Ctx<'_>, obj: &Value, name: &str) -> Result<()> {
    let Some(state) = instance::of(obj) else {
        return c.host.del_attr(obj, name);
    };
    let (class, spec, d) = match instance::split(&state)? {
        instance::Split::Hosted(view) => {
            return view.del_attr(name);
        }
        instance::Split::Native(class, spec, dict) => (class, spec, dict),
    };
    if super::class::find_property(spec, name).is_some() {
        // Data descriptors win over the instance dict, here a missing deleter.
        return Err(Error::Attribute(format!(
            "property '{name}' of '{}' object has no deleter",
            class.info()?.name
        ))
        .into());
    }
    if super::tuple::is_field(spec, name) {
        return Err(Error::Attribute("can't delete attribute".into()).into());
    }
    if let Some(i) = instance::slot_index(spec, name) {
        // An unset slot's deletion raises `AttributeError(name)`.
        return match instance::slot_access(&state, i, Some(None))? {
            instance::SlotAccess::Hosted(view) => view.del_attr(name),
            instance::SlotAccess::Native(Some(old)) => {
                drop(old);
                Ok(())
            }
            instance::SlotAccess::Native(None) => Err(Error::Attribute(name.into()).into()),
        };
    }
    let key = Value::str(name);
    if !instance::has_dict(spec) || !dict::contains(c, &d, &key)? {
        return Err(no_attribute(&state, name)?);
    }
    dict::del_item(c, &d, &key)
}

/// `obj.name(*args)`: the attribute as Python finds it, then called.
pub fn call(c: &Ctx<'_>, obj: &Value, name: &str, args: Vec<Value>) -> Result<Value> {
    if !c.host.exports_containers()
        && let Some(instance) = super::class::legacy_instance(c, obj)?
    {
        return call(c, &instance, name, args);
    }
    if c.host.exports_containers() {
        return c.host.call_method_preserving(obj, name, args, vec![]);
    }
    if !c.host.exports_containers() && matches!(obj, Value::ClassIdentity(_)) {
        return c.host.call_object(&get(c, obj, name)?, args);
    }
    if let Some(result) = super::builtins::call(c, obj, name, &args)? {
        return Ok(result);
    }
    let Some(state) = instance::of(obj) else {
        // A value's table method must run in the caller's context, rather
        // than the Host default's global context (notably stats nodes).
        return crate::method_dispatch::call(c, obj, name, args);
    };
    let (_, spec, d) = match instance::split(&state)? {
        instance::Split::Hosted(view) => {
            return view.call_method(name, args);
        }
        instance::Split::Native(class, spec, dict) => (class, spec, dict),
    };
    if super::class::find_property(spec, name).is_some()
        || instance::slot_index(spec, name).is_some()
    {
        let function = get(c, obj, name)?;
        return c.host.call_object(&function, args);
    }
    let key = Value::str(name);
    if instance::has_dict(spec) && dict::contains(c, &d, &key)? {
        let function = dict::get_item(c, &d, &key)?;
        return c.host.call_object(&function, args);
    }
    match super::class::find_method(spec, name) {
        Some(op) if op.staticmethod => {
            let bound = crate::bind(op, args, std::iter::empty::<(&str, Value)>())?;
            op.run(c, &bound)
        }
        Some(op) => invoke(c, op, receiver(&state, obj, op)?, args),
        None if super::class::class_attr(c, spec, name)?.is_some() => {
            let f = super::class::class_attr(c, spec, name)?.expect("present");
            c.host.call_object(&f, args)
        }
        None if super::tuple::layout(spec).is_some() => {
            super::tuple::call(c, obj, spec, name, &args, &[])?
                .ok_or_else(|| no_attribute(&state, name).unwrap_or_else(|e| e))
        }
        None => match instance::base(obj)? {
            // A `dict`/`list` subclass inherits the builtin methods.
            Some(base) => super::builtins::call(c, &base, name, &args)?
                .ok_or_else(|| no_attribute(&state, name).unwrap_or_else(|e| e)),
            None => Err(no_attribute(&state, name)?),
        },
    }
}

/// `obj.name(*args, **kwargs)`.
pub fn call_kw(
    c: &Ctx<'_>,
    obj: &Value,
    name: &str,
    args: Vec<Value>,
    kwargs: Vec<(String, Value)>,
) -> Result<Value> {
    if c.host.exports_containers() {
        return c.host.call_method_preserving(obj, name, args, kwargs);
    }
    if matches!(obj, Value::ClassIdentity(_)) {
        return c.host.call_kw(&get(c, obj, name)?, args, kwargs);
    }
    if kwargs.is_empty() {
        return call(c, obj, name, args);
    }
    if name == "sort"
        && let Some(l) = super::list::of(obj)
    {
        return super::builtins::sort_call(c, &l, &args, &kwargs);
    }
    let Some(state) = instance::of(obj) else {
        let function = c.host.borrow_attr(obj, name)?;
        return c.host.call_kw(&function, args, kwargs);
    };
    let (_, spec, d) = match instance::split(&state)? {
        instance::Split::Hosted(view) => {
            return view.call_method_kw(name, args, kwargs);
        }
        instance::Split::Native(class, spec, dict) => (class, spec, dict),
    };
    let key = Value::str(name);
    if super::class::find_property(spec, name).is_none()
        && instance::slot_index(spec, name).is_none()
        && !(instance::has_dict(spec) && dict::contains(c, &d, &key)?)
    {
        if let Some(op) = super::class::find_method(spec, name) {
            // Only once no instance entry shadows it: a classmethod binds
            // the class, a staticmethod nothing.
            let positional = if op.staticmethod {
                args
            } else {
                std::iter::once(receiver(&state, obj, op)?)
                    .chain(args)
                    .collect()
            };
            let bound = crate::bind(
                op,
                positional,
                kwargs.iter().map(|(k, v)| (k.as_str(), v.clone())),
            )?;
            return op.run(c, &bound);
        }
        if super::class::class_attr(c, spec, name)?.is_none()
            && let Some(v) = super::tuple::call(c, obj, spec, name, &args, &kwargs)?
        {
            return Ok(v);
        }
    }
    let function = get(c, obj, name)?;
    c.host.call_kw(&function, args, kwargs)
}

/// What a table method binds: the instance, or its class for a classmethod.
fn receiver(state: &instance::State, obj: &Value, op: &'static Op) -> Result<Value> {
    Ok(if op.classmethod {
        Value::ClassIdentity(instance::class(state)?)
    } else {
        obj.clone()
    })
}

/// Bind and run a table method on `receiver` (a native class's binding,
/// which nothing can replace natively).
pub fn invoke(c: &Ctx<'_>, op: &'static Op, receiver: Value, args: Vec<Value>) -> Result<Value> {
    let positional = if op.staticmethod {
        args
    } else {
        std::iter::once(receiver).chain(args).collect()
    };
    let bound = crate::bind(op, positional, std::iter::empty::<(&str, Value)>())?;
    op.run(c, &bound)
}

/// Resolve a method before evaluating its arguments (`obj.m(expr)`).
/// Keeping argument evaluation deferred preserves runtime lookup hooks and
/// retains the selected callable even if those arguments replace the method.
pub fn call_lazy(
    c: &Ctx<'_>,
    obj: &Value,
    name: &str,
    args: impl FnOnce() -> Result<Vec<Value>>,
) -> Result<Value> {
    if c.host.exports_containers() {
        let function = c.host.borrow_attr(obj, name)?;
        return c.host.call_kw_preserving(&function, args()?, vec![]);
    }
    if matches!(obj, Value::ClassIdentity(_)) {
        let function = get(c, obj, name)?;
        return c.host.call_kw_preserving(&function, args()?, vec![]);
    }
    if super::list::of(obj).is_some()
        || super::dict::of(obj).is_some()
        || (matches!(obj, Value::Dict(_)) && name == "get")
    {
        // These are exact builtins: their method descriptors cannot change.
        return call(c, obj, name, args()?);
    }
    if let Some(state) = instance::of(obj) {
        if let Some(view) = instance::view(&state)? {
            let function = view.get_attr(name)?;
            return c.host.call_object(&function, args()?);
        }
        let (_, spec, d) = instance::parts(&state)?;
        if super::class::find_property(spec, name).is_some()
            || instance::slot_index(spec, name).is_some()
            || (instance::has_dict(spec) && dict::contains(c, &d, &Value::str(name))?)
        {
            let function = get(c, obj, name)?;
            return c.host.call_object(&function, args()?);
        }
        return match super::class::find_method(spec, name) {
            Some(op) => invoke(c, op, receiver(&state, obj, op)?, args()?),
            None => {
                if let Some(part) = instance::base(obj)?
                    && let Some(base) = super::base::builtin_method_base(&part, name)?
                {
                    let positional = std::iter::once(obj.clone()).chain(args()?).collect();
                    return super::base::call_on_class(c, base, name, positional, vec![]);
                }
                Err(no_attribute(&state, name)?)
            }
        };
    }
    let function = c.host.borrow_attr(obj, name)?;
    c.host.call_object(&function, args()?)
}

/// `hasattr` without materializing a native bound-method value.
/// Native function handles carry a call protocol even though their legacy
/// attribute transport cannot yet return that protocol as a bound method.
pub fn has(c: &Ctx<'_>, obj: &Value, name: &str) -> Result<bool> {
    if !c.host.exports_containers()
        && name == "__getitem__"
        && (matches!(
            obj,
            Value::List(_) | Value::Tuple(_) | Value::Dict(_) | Value::Str(_) | Value::Bytes(_)
        ) || super::list::of(obj).is_some()
            || super::dict::of(obj).is_some()
            || matches!(obj, Value::Expr(e) if matches!(e.node(), bela_core::Node::Compound(bela_core::Compound::Tuple, _))))
    {
        return Ok(true);
    }
    // Native primitive containers have builtin iteration slots even though
    // their legacy attribute transport cannot materialize bound wrappers.
    // Keep runtime lookup authoritative (including descriptor exceptions).
    if !c.host.exports_containers()
        && name == "__iter__"
        && (matches!(
            obj,
            Value::List(_) | Value::Tuple(_) | Value::Dict(_) | Value::Set(_) | Value::Str(_)
        ) || matches!(obj, Value::Expr(e) if matches!(e.node(),
            bela_core::Node::Compound(bela_core::Compound::Tuple | bela_core::Compound::FiniteSet, _))))
    {
        return Ok(true);
    }
    if let Some(state) = instance::of(obj) {
        if instance::view(&state)?.is_none() {
            let (_, spec, d) = instance::parts(&state)?;
            if super::class::find_property(spec, name).is_some()
                || instance::slot_index(spec, name).is_some()
            {
                return get(c, obj, name).map(|_| true);
            }
            return Ok(
                (instance::has_dict(spec) && dict::contains(c, &d, &Value::str(name))?)
                    || super::class::find_method(spec, name).is_some(),
            );
        }
    }
    Ok(c.host.optional_attribute(obj, name)?.is_some()
        || (name == "__call__" && matches!(obj, Value::Function(_))))
}
