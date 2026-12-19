//! Private probe schema v1 of the generic object model
//! (`docs/design/general-capabilities.md`, A9): what C callers use to make,
//! inspect and mutate engine objects. Binding glue only; none is a SymPy
//! operation, and the names are a private, versioned schema.
use crate::object::{attr, class, copy, dict, instance, list, set, slot};
use crate::op::{Lit, Ty, opt, pos, varargs, varkw};
use crate::{Args, Ctx, Op, Result, Value};
use bela_core::Error;

crate::register_ops! {
    OBJ_SCHEMA, OBJ_NEW, OBJ_CONSTRUCT, OBJ_ATTR_GET, OBJ_ATTR_SET, OBJ_ATTR_DEL,
    OBJ_CALL, OBJ_SLOT, OBJ_ITER, OBJ_COPY, OBJ_DEEPCOPY, OBJ_CLASS, OBJ_IS, OBJ_VARS, OBJ_PROPERTY,
    OBJ_FIXTURE_CALL, OBJ_STATE, OBJ_FROM_STATE, OBJ_HASH,
}

fn text(c: &Ctx<'_>, a: &Args, i: usize) -> Result<String> {
    c.host.to_str(&a.value(i))
}

fn spec(key: &str) -> Result<&'static class::ClassSpec> {
    class::spec(key).ok_or_else(|| Error::Type(format!("unknown native class {key}")).into())
}

fn adopted(c: &Ctx<'_>, values: &[Value]) -> Result<Vec<Value>> {
    values
        .iter()
        .cloned()
        .map(|v| copy::adopt_snapshot(c, v))
        .collect()
}

pub static OBJ_SCHEMA: Op = Op::function(
    "_obj_schema",
    "sympy_bela._runtime.obj_schema",
    &[],
    Ty::Any,
    |_, _| Ok(Value::int(1)),
);

/// `_obj_new(class_key)`: an empty object, no constructor run.
pub static OBJ_NEW: Op = Op::function(
    "_obj_new",
    "sympy_bela._runtime.obj_new",
    &[pos("cls", Ty::Str)],
    Ty::Any,
    |c, a| {
        let key = text(c, a, 0)?;
        Ok(match key.as_str() {
            "builtins.list" => Value::Shared(list::new(Vec::new()).object()),
            "builtins.dict" => Value::Shared(dict::new(dict::Flavor::Dict).object()),
            "collections.OrderedDict" => {
                Value::Shared(dict::new(dict::Flavor::OrderedDict).object())
            }
            "collections.defaultdict" => Value::Shared(dict::new_default(Value::None).object()),
            "builtins.set" => Value::Shared(set::new(c, set::Flavor::Set)?.object()),
            "builtins.frozenset" => Value::Shared(set::new(c, set::Flavor::FrozenSet)?.object()),
            _ => {
                let spec = spec(&key)?;
                Value::Shared(instance::new(spec, spec.identity()).object())
            }
        })
    },
);

/// `_obj_construct(class_key, *args, **kwargs)`: `cls(*args, **kwargs)`.
pub static OBJ_CONSTRUCT: Op = Op::function(
    "_obj_construct",
    "sympy_bela._runtime.obj_construct",
    &[
        pos("cls", Ty::Str),
        varargs("args", Ty::Any),
        varkw("kwargs"),
    ],
    Ty::Any,
    |c, a| {
        let spec = spec(&text(c, a, 0)?)?;
        let args = adopted(c, &a.varargs)?;
        let kwargs = a
            .varkw
            .iter()
            .map(|(k, v)| Ok((k.clone(), copy::adopt_snapshot(c, v.clone())?)))
            .collect::<Result<Vec<_>>>()?;
        crate::class_identity::Identity::construct(&spec.identity(), c, &args, &kwargs)
    },
)
.borrow_objects();

/// The generic hash service, including class identity hashes.
pub static OBJ_HASH: Op = Op::function(
    "_obj_hash",
    "sympy_bela._runtime.obj_hash",
    &[pos("obj", Ty::Any)],
    Ty::Any,
    |c, a| {
        (if c.host.exports_containers() {
            c.host.hash_value(&a.value(0))
        } else {
            crate::object::key::hash(&a.value(0))
        })
        .map(Value::int)
    },
)
.borrow_objects();

pub static OBJ_ATTR_GET: Op = Op::function(
    "_obj_attr_get",
    "sympy_bela._runtime.obj_attr_get",
    &[pos("obj", Ty::Any), pos("name", Ty::Str)],
    Ty::Any,
    |c, a| attr::get(c, &a.value(0), &text(c, a, 1)?),
)
.borrow_objects();

pub static OBJ_ATTR_SET: Op = Op::function(
    "_obj_attr_set",
    "sympy_bela._runtime.obj_attr_set",
    &[
        pos("obj", Ty::Any),
        pos("name", Ty::Str),
        pos("value", Ty::Any),
    ],
    Ty::Any,
    |c, a| {
        let value = copy::adopt_snapshot(c, a.value(2))?;
        attr::set(c, &a.value(0), &text(c, a, 1)?, value)?;
        Ok(Value::None)
    },
)
.borrow_objects();

pub static OBJ_ATTR_DEL: Op = Op::function(
    "_obj_attr_del",
    "sympy_bela._runtime.obj_attr_del",
    &[pos("obj", Ty::Any), pos("name", Ty::Str)],
    Ty::Any,
    |c, a| {
        attr::del(c, &a.value(0), &text(c, a, 1)?)?;
        Ok(Value::None)
    },
)
.borrow_objects();

/// `_obj_call(obj, name, *args, **kwargs)`: `getattr(obj, name)(*args, **kwargs)`.
pub static OBJ_CALL: Op = Op::function(
    "_obj_call",
    "sympy_bela._runtime.obj_call",
    &[
        pos("obj", Ty::Any),
        pos("name", Ty::Str),
        varargs("args", Ty::Any),
        varkw("kwargs"),
    ],
    Ty::Any,
    |c, a| {
        let args = adopted(c, &a.varargs)?;
        let kwargs = a
            .varkw
            .iter()
            .map(|(k, v)| Ok((k.clone(), copy::adopt_snapshot(c, v.clone())?)))
            .collect::<Result<Vec<_>>>()?;
        attr::call_kw(c, &a.value(0), &text(c, a, 1)?, args, kwargs)
    },
)
.borrow_objects();

/// PRIVATE_FUNCTIONS: `_obj_slot(obj, slot, *args)` is an implicit special method.
pub static OBJ_SLOT: Op = Op::function(
    "_obj_slot",
    "sympy_bela._runtime.obj_slot",
    &[
        pos("obj", Ty::Any),
        pos("slot", Ty::Str),
        varargs("args", Ty::Any),
    ],
    Ty::Any,
    |c, a| {
        let obj = a.value(0);
        let args = adopted(c, &a.varargs)?;
        let arg = |i: usize| {
            args.get(i).cloned().ok_or_else(|| {
                crate::NativeError::from(Error::Type("missing slot argument".into()))
            })
        };
        Ok(match text(c, a, 1)?.as_str() {
            "call" => crate::object::base::construct(c, &obj, args.clone(), vec![])?,
            "getitem" => slot::get_item(c, &obj, &arg(0)?)?,
            "setitem" => {
                slot::set_item(c, &obj, arg(0)?, arg(1)?)?;
                Value::None
            }
            "delitem" => {
                slot::del_item(c, &obj, &arg(0)?)?;
                Value::None
            }
            "contains" => Value::Bool(slot::contains(c, &obj, &arg(0)?)?),
            "len" => Value::int(slot::len(c, &obj)? as i64),
            "repr" => Value::str(&crate::object::repr::of(c, &obj)?),
            "eq" => crate::object::compare::rich_equal(c, &obj, &arg(0)?)?,
            "add" | "sub" | "mul" | "pow" => {
                let rhs = arg(0)?;
                let name = text(c, a, 1)?;
                if c.host.exports_containers() {
                    c.host
                        .binary_object(
                            match name.as_str() {
                                "add" => "+",
                                "sub" => "-",
                                "mul" => "*",
                                _ => "**",
                            },
                            &obj,
                            &rhs,
                        )?
                        .ok_or_else(|| Error::Type("missing numeric protocol".into()))?
                } else {
                    // Immutable Basic node projection, not owner-state export.
                    // Fixtures use the actual engine arithmetic, without a
                    // per-class constructor codec or expression parser.
                    let node = |value: &Value| -> Result<bela_core::Expr> {
                        match instance::basic(value) {
                            Some((_, node)) => Ok(c.core.import(&node)?),
                            None => c.sympify_expr(value),
                        }
                    };
                    let left = node(&obj)?;
                    let right = node(&rhs)?;
                    Value::Expr(match name.as_str() {
                        "add" => c.core.add([left, right])?,
                        "sub" => c.core.sub(&left, &right)?,
                        "mul" => c.core.mul([left, right])?,
                        _ => c.core.pow(&left, &right)?,
                    })
                }
            }
            other => return Err(Error::Type(format!("unknown slot {other}")).into()),
        })
    },
)
.borrow_objects();

pub static OBJ_COPY: Op = Op::function(
    "_obj_copy",
    "sympy_bela._runtime.obj_copy",
    &[pos("obj", Ty::Any)],
    Ty::Any,
    |c, a| copy::shallow(c, &a.value(0)),
)
.borrow_objects();

pub static OBJ_DEEPCOPY: Op = Op::function(
    "_obj_deepcopy",
    "sympy_bela._runtime.obj_deepcopy",
    &[pos("obj", Ty::Any)],
    Ty::Any,
    |c, a| copy::deep(c, &a.value(0)),
)
.borrow_objects();

/// `_obj_class(obj)`: an instance's retained class.
pub static OBJ_CLASS: Op = Op::function(
    "_obj_class",
    "sympy_bela._runtime.obj_class",
    &[pos("obj", Ty::Any)],
    Ty::Any,
    |c, a| {
        let obj = a.value(0);
        if let Some(state) = instance::of(&obj) {
            return Ok(Value::ClassIdentity(instance::class(&state)?));
        }
        match &obj {
            Value::Shared(o) if list::of(&obj).is_some() || dict::of(&obj).is_some() => {
                Ok(Value::Class(o.kind().into()))
            }
            // Plain C container snapshots have the same builtin class as
            // their owned counterparts; retain the existing type service.
            _ => c.host.class_of(&obj),
        }
    },
)
.borrow_objects();

pub static OBJ_IS: Op = Op::function(
    "_obj_is",
    "sympy_bela._runtime.obj_is",
    &[pos("a", Ty::Any), pos("b", Ty::Any)],
    Ty::Any,
    |c, a| {
        Ok(Value::Bool(match (a.value(0), a.value(1)) {
            (Value::Shared(x), Value::Shared(y)) => x.is(&y),
            (x, y) => c.host.same_object(&x, &y),
        }))
    },
)
.borrow_objects();

/// `_obj_vars(obj)`: `vars(obj)`, the instance dict itself.
pub static OBJ_VARS: Op = Op::function(
    "_obj_vars",
    "sympy_bela._runtime.obj_vars",
    &[pos("obj", Ty::Any)],
    Ty::Any,
    |_, a| {
        let state = instance::of(&a.value(0))
            .ok_or_else(|| Error::Type("vars() argument must have __dict__ attribute".into()))?;
        Ok(Value::Shared(instance::dict(&state)?.object()))
    },
)
.borrow_objects();

/// `_obj_property(obj, class_key, name[, value])`: a native class's
/// property getter, or its setter when `value` is given (what the Python
/// class's `property` object calls).
pub static OBJ_PROPERTY: Op = Op::function(
    "_obj_property",
    "sympy_bela._runtime.obj_property",
    &[
        pos("obj", Ty::Any),
        pos("cls", Ty::Str),
        pos("name", Ty::Str),
        varargs("value", Ty::Any),
    ],
    Ty::Any,
    |c, a| {
        let spec = spec(&text(c, a, 1)?)?;
        let name = text(c, a, 2)?;
        let property = spec
            .property(&name)
            .ok_or_else(|| Error::Attribute(format!("no property {name}")))?;
        match a.varargs.first() {
            None => (property.get)(c, &a.value(0)),
            Some(value) => {
                let set = property
                    .set
                    .ok_or_else(|| Error::Attribute(format!("property '{name}' has no setter")))?;
                set(c, &a.value(0), value.clone())?;
                Ok(Value::None)
            }
        }
    },
)
.borrow_objects();

/// `_obj_iter(obj)`: `iter(obj)` for an engine list, dict, view or
/// instance (advanced by `bela_val_next`).
pub static OBJ_ITER: Op = Op::function(
    "_obj_iter",
    "sympy_bela._runtime.obj_iter",
    &[pos("obj", Ty::Any)],
    Ty::Any,
    |c, a| crate::object::iter::of(c, &a.value(0)),
)
.borrow_objects();

/// Construct fresh test data and call an operation before any runtime export.
/// The fixture tree describes construction, never a snapshot of a receiver.
/// This lets the parity harness exercise native authority just as C does.
/// `observe=True` permits a tagged native representation for a dictionary
/// graph outside the runtime key-publication whitelist. Other results retain
/// ordinary export. The operation runs once against the genuine native owner.
pub static OBJ_FIXTURE_CALL: Op = Op::function(
    "_obj_fixture_call",
    "sympy_bela._runtime.obj_fixture_call",
    &[
        pos("operation", Ty::Str),
        pos("args", Ty::Any),
        pos("kwargs", Ty::Any),
        opt("observe", Ty::Truthy, Lit::Bool(false)),
        opt("observe_all", Ty::Truthy, Lit::Bool(false)),
    ],
    Ty::Any,
    |c, a| {
        let name = text(c, a, 0)?;
        let op =
            crate::find(&name).ok_or_else(|| Error::Type(format!("unknown operation {name}")))?;
        let args = fixture_items(&a.value(1))?
            .iter()
            .map(|v| fixture(c, v))
            .collect::<Result<Vec<_>>>()?;
        let kwargs = fixture_items(&a.value(2))?
            .iter()
            .map(|pair| {
                let (key, value) = fixture_pair(pair)?;
                Ok((c.host.to_str(key)?, fixture(c, value)?))
            })
            .collect::<Result<Vec<_>>>()?;
        let bound = crate::bind(
            op,
            args,
            kwargs.iter().map(|(k, v)| (k.as_str(), v.clone())),
        )?;
        let result = op.run(c, &bound)?;
        if c.truthy(&a.value(4))?
            || (c.truthy(&a.value(3))?
                && unpublished_mapping(c, &result, &mut std::collections::HashSet::new())?)
        {
            return Ok(Value::Tuple(vec![
                Value::str("<native-owner-observation-v1>"),
                Value::str(&crate::object::repr::of(c, &result)?),
            ]));
        }
        Ok(result)
    },
);

fn fixture_items(value: &Value) -> Result<&[Value]> {
    match value {
        Value::Tuple(values) | Value::List(values) => Ok(values),
        _ => Err(Error::Type("fixture metadata must be a sequence".into()).into()),
    }
}
fn fixture(c: &Ctx<'_>, tree: &Value) -> Result<Value> {
    let node = fixture_items(tree)?;
    let at = |i: usize| -> Result<&Value> {
        node.get(i)
            .ok_or_else(|| Error::Type("incomplete fixture node".into()).into())
    };
    match c.host.to_str(at(0)?)?.as_str() {
        "value" => Ok(at(1)?.clone()),
        "call" => {
            // ST fixtures are actual table calls in the standalone C client.
            // Build them before publication, not as borrowed Python views.
            let name = c.host.to_str(at(1)?)?;
            let op = crate::find(&name)
                .ok_or_else(|| Error::Type(format!("unknown operation {name}")))?;
            let args = fixture_items(at(2)?)?
                .iter()
                .map(|v| fixture(c, v))
                .collect::<Result<Vec<_>>>()?;
            c.host.call_operation(c, op, args)
        }
        "record" => {
            // The standalone C client owns this qualified record and fields;
            // no Python receiver or snapshot supplies native authority.
            let fields = fixture_items(at(2)?)?
                .iter()
                .map(|pair| {
                    let (key, value) = fixture_pair(pair)?;
                    Ok((key.clone(), fixture(c, value)?))
                })
                .collect::<Result<Vec<_>>>()?;
            let (names, values) = fields.into_iter().unzip();
            // Use exactly the standalone C client's checked record codec.
            c.host.call_operation(
                c,
                &super::codecs::OBJECT_NEW,
                vec![at(1)?.clone(), Value::List(names), Value::List(values)],
            )
        }
        "function" => {
            let expr = c.sympify_expr(at(1)?)?;
            Ok(Value::Function(match expr.node() {
                bela_core::Node::Func(f, _) => bela_core::raw::FunctionRef::Builtin(*f),
                bela_core::Node::Apply(head, _) => {
                    bela_core::raw::FunctionRef::Head(head.clone())
                }
                _ => return Err(Error::Type("fixture needs a function application".into()).into()),
            }))
        }
        "list" | "list_snapshot" | "tuple" => {
            let values = fixture_items(at(1)?)?
                .iter()
                .map(|v| fixture(c, v))
                .collect::<Result<Vec<_>>>()?;
            match c.host.to_str(at(0)?)?.as_str() {
                "tuple" => Ok(Value::Tuple(values)),
                // C's SEQ_ literal is a by-value snapshot, not an allocated
                // mutable list owner. Its elements may be native fixtures.
                "list_snapshot" => Ok(Value::List(values)),
                _ => Ok(Value::Shared(list::new(values).object())),
            }
        }
        "dict_snapshot" => {
            // bela_val_dict literals are by-value snapshots, not newly
            // allocated mutable owners. Preserve that distinction recursively.
            Ok(Value::Dict(
                fixture_items(at(1)?)?
                    .iter()
                    .map(|pair| {
                        let (key, value) = fixture_pair(pair)?;
                        Ok((fixture(c, key)?, fixture(c, value)?))
                    })
                    .collect::<Result<_>>()?,
            ))
        }
        "dict" => {
            let d = dict::new(dict::Flavor::Dict);
            for pair in fixture_items(at(1)?)? {
                let (key, value) = fixture_pair(pair)?;
                dict::set_item(c, &d, fixture(c, key)?, fixture(c, value)?)?;
            }
            Ok(Value::Shared(d.object()))
        }
        "object" => {
            let spec = spec(&c.host.to_str(at(1)?)?)?;
            let args = fixture_items(at(2)?)?
                .iter()
                .map(|v| fixture(c, v))
                .collect::<Result<Vec<_>>>()?;
            let obj = crate::class_identity::Identity::construct(&spec.identity(), c, &args, &[])?;
            for pair in fixture_items(at(3)?)? {
                let (key, value) = fixture_pair(pair)?;
                attr::set(c, &obj, &c.host.to_str(key)?, fixture(c, value)?)?;
            }
            // Optional item assignments also happen before publication. This
            // exercises genuine native builtin parts, not adopted Python views.
            if let Some(items) = node.get(4) {
                for pair in fixture_items(items)? {
                    let (key, value) = fixture_pair(pair)?;
                    slot::set_item(c, &obj, fixture(c, key)?, fixture(c, value)?)?;
                }
            }
            Ok(obj)
        }
        _ => Err(Error::Type("unknown fixture node".into()).into()),
    }
}

fn fixture_pair(value: &Value) -> Result<(&Value, &Value)> {
    match fixture_items(value)? {
        [key, value] => Ok((key, value)),
        _ => Err(Error::Type("fixture entry must be a pair".into()).into()),
    }
}

/// `_obj_state(obj)`: structural state transfer (contract A5), an
/// independent schema-1 graph record of `obj`'s engine graph.
pub static OBJ_STATE: Op = Op::function(
    "_obj_state",
    "sympy_bela._runtime.obj_state",
    &[pos("obj", Ty::Any)],
    Ty::Any,
    |c, a| crate::object::state::to_state(c, &a.value(0)),
)
.borrow_objects();

/// `_obj_from_state(graph)`: a new engine graph from a record (every node
/// allocated first, no constructor or reducer run).
pub static OBJ_FROM_STATE: Op = Op::function(
    "_obj_from_state",
    "sympy_bela._runtime.obj_from_state",
    &[pos("graph", Ty::Any)],
    Ty::Any,
    |c, a| crate::object::state::from_state(c, &a.value(0)),
);

/// Whether a native result needs observation rather than runtime publication.
/// This walks actual container metadata, not operation names or class profiles;
/// it never substitutes another owner for the object the kernel returned.
fn unpublished_mapping(
    c: &Ctx<'_>,
    value: &Value,
    seen: &mut std::collections::HashSet<usize>,
) -> Result<bool> {
    if let Value::Shared(object) = value {
        if !seen.insert(object.identity()) {
            return Ok(false);
        }
    }
    if let Some(mapping) = dict::of(value) {
        if dict::host(&mapping)?.is_some() {
            return Ok(false);
        }
        for (key, value) in dict::items(c, &mapping)? {
            if !crate::object::key::publishable(&key) || unpublished_mapping(c, &value, seen)? {
                return Ok(true);
            }
        }
    } else if let Value::Tuple(values) | Value::List(values) = value {
        for value in values {
            if unpublished_mapping(c, value, seen)? {
                return Ok(true);
            }
        }
    } else if let Some(sequence) = list::of(value) {
        for value in list::items(&sequence)? {
            if unpublished_mapping(c, &value, seen)? {
                return Ok(true);
            }
        }
    }
    Ok(false)
}
