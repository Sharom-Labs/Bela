//! Shared-table operations of `sympy.core.containers` and related.
//!
//! Scaffolded by `just new-op`; registered by `register_ops!` below.

#![allow(clippy::unnecessary_wraps)]

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::object::class::{ClassAttrs, ClassSpec};
use crate::object::{attr, base, construct, dict, generator, iter, slot};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::value::Value;

crate::register_classes! { CLASS, }
crate::register_class_attrs! { ATTRS, }
pub static ATTRS: ClassAttrs = ClassAttrs {
    class: &CLASS,
    attrs: &[("__hash__", || Value::None)],
};
pub static CLASS: ClassSpec = ClassSpec {
    key: "sympy.core.containers.OrderedSet",
    name: "OrderedSet",
    module: "sympy.core.containers",
    properties: &[],
    methods: &[
        &ORDEREDSET_DUNDER_INIT,
        &ORDEREDSET_DUNDER_LEN,
        &ORDEREDSET_DUNDER_CONTAINS,
        &ORDEREDSET_ADD,
        &ORDEREDSET_DISCARD,
        &ORDEREDSET_POP,
        &ORDEREDSET_DUNDER_ITER,
        &ORDEREDSET_DUNDER_REPR,
        &ORDEREDSET_INTERSECTION,
        &ORDEREDSET_DIFFERENCE,
        &ORDEREDSET_UPDATE,
        &super::ordered_set25::ORDEREDSET_REMOVE,
    ],
};

/// `__init__(self, iterable=None)`
pub static ORDEREDSET_DUNDER_INIT: Op = Op::method(
    "OrderedSet.__init__",
    "sympy.core.containers.OrderedSet.__init__",
    "OrderedSet",
    &[pos("self", Ty::Any), opt("iterable", Ty::Any, Lit::None)],
    Ty::Any,
    orderedset_dunder_init,
)
.borrow_objects();

pub fn orderedset_dunder_init(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let iterable = a.value(1);
    let nonempty = c.truthy(&iterable)?;
    // Resolve the constructor before the generator expression's outer iterator.
    let constructor = if c.host.exports_containers() {
        Some(base::global_value(
            c,
            CLASS.module,
            "OrderedDict",
            Value::None,
        )?)
    } else {
        None
    };
    let args = if nonempty {
        let it = iter::of(c, &iterable)?;
        let pairs = generator::generator(vec![it], |c, locals| {
            Ok(c.host
                .next_object(&locals[0])?
                .map(|item| Value::Tuple(vec![item, Value::None])))
        });
        vec![pairs]
    } else {
        vec![]
    };
    let map = if let Some(constructor) = constructor {
        c.host.call_kw_preserving(&constructor, args, vec![])?
    } else {
        let empty = Value::Shared(dict::new(dict::Flavor::OrderedDict).object());
        construct::construct_like(c, &empty, args, vec![])?
    };
    attr::set(c, &a.value(0), "map", map)?;
    Ok(Value::None)
}

/// `__len__(self)`
pub static ORDEREDSET_DUNDER_LEN: Op = Op::method(
    "OrderedSet.__len__",
    "sympy.core.containers.OrderedSet.__len__",
    "OrderedSet",
    &[pos("self", Ty::Any)],
    Ty::Any,
    orderedset_dunder_len,
)
.borrow_objects();

pub fn orderedset_dunder_len(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let function = base::global_value(c, CLASS.module, "len", Value::Builtin("len"))?;
    let map = attr::get(c, &a.value(0), "map")?;
    if matches!(function, Value::Builtin(_)) {
        Ok(Value::int(slot::len(c, &map)? as i64))
    } else {
        c.host.call_kw_preserving(&function, vec![map], vec![])
    }
}

/// `__contains__(self, key)`
pub static ORDEREDSET_DUNDER_CONTAINS: Op = Op::method(
    "OrderedSet.__contains__",
    "sympy.core.containers.OrderedSet.__contains__",
    "OrderedSet",
    &[pos("self", Ty::Any), pos("key", Ty::Any)],
    Ty::Any,
    orderedset_dunder_contains,
)
.borrow_objects();

pub fn orderedset_dunder_contains(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let map = attr::get(c, &a.value(0), "map")?;
    let key = a.value(1);
    let contains = slot::contains(c, &map, &key).map_err(|error| {
        if dict::of(&map).is_some() && crate::object::instance::of(&map).is_none() {
            c.host.dictionary_key_error(&key, error)
        } else {
            error
        }
    })?;
    Ok(Value::Bool(contains))
}

/// `add(self, key)`
pub static ORDEREDSET_ADD: Op = Op::method(
    "OrderedSet.add",
    "sympy.core.containers.OrderedSet.add",
    "OrderedSet",
    &[pos("self", Ty::Any), pos("key", Ty::Any)],
    Ty::Any,
    orderedset_add,
)
.borrow_objects();

pub fn orderedset_add(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let map = attr::get(c, &a.value(0), "map")?;
    slot::set_item(c, &map, a.value(1), Value::None)?;
    Ok(Value::None)
}

/// `discard(self, key)`
pub static ORDEREDSET_DISCARD: Op = Op::method(
    "OrderedSet.discard",
    "sympy.core.containers.OrderedSet.discard",
    "OrderedSet",
    &[pos("self", Ty::Any), pos("key", Ty::Any)],
    Ty::Any,
    orderedset_discard,
)
.borrow_objects();

pub fn orderedset_discard(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let map = attr::get(c, &a.value(0), "map")?;
    attr::call(c, &map, "pop", vec![a.value(1)])?;
    Ok(Value::None)
}

/// `pop(self, last=True)`
pub static ORDEREDSET_POP: Op = Op::method(
    "OrderedSet.pop",
    "sympy.core.containers.OrderedSet.pop",
    "OrderedSet",
    &[pos("self", Ty::Any), opt("last", Ty::Any, Lit::Bool(true))],
    Ty::Any,
    orderedset_pop,
)
.borrow_objects();

pub fn orderedset_pop(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let map = attr::get(c, &a.value(0), "map")?;
    if !c.host.exports_containers()
        && crate::object::instance::of(&map).is_none()
        && let Some(state) = dict::of(&map)
    {
        if dict::flavor(&state)? != dict::Flavor::OrderedDict {
            return Err(bela_core::Error::Type(
                "dict.popitem() takes no keyword arguments".into(),
            )
            .into());
        }
        return Ok(dict::popitem(c, &state, c.truthy(&a.value(1))?)?.0);
    }
    let popitem = attr::get(c, &map, "popitem")?;
    let pair = c
        .host
        .call_kw_preserving(&popitem, vec![], vec![("last".into(), a.value(1))])?;
    slot::get_item(c, &pair, &Value::int(0))
}

/// `__iter__(self)`
pub static ORDEREDSET_DUNDER_ITER: Op = Op::method(
    "OrderedSet.__iter__",
    "sympy.core.containers.OrderedSet.__iter__",
    "OrderedSet",
    &[pos("self", Ty::Any)],
    Ty::Any,
    orderedset_dunder_iter,
)
.borrow_objects();

pub fn orderedset_dunder_iter(_c: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(generator::generator(
        vec![a.value(0), Value::None],
        |c, locals| {
            if matches!(locals[1], Value::None) {
                let map = attr::get(c, &locals[0], "map")?;
                let keys = attr::call(c, &map, "keys", vec![])?;
                locals[1] = iter::of(c, &keys)?;
            }
            c.host.next_object(&locals[1])
        },
    ))
}

/// `__repr__(self)`
pub static ORDEREDSET_DUNDER_REPR: Op = Op::method(
    "OrderedSet.__repr__",
    "sympy.core.containers.OrderedSet.__repr__",
    "OrderedSet",
    &[pos("self", Ty::Any)],
    Ty::Any,
    orderedset_dunder_repr,
)
.borrow_objects();

pub fn orderedset_dunder_repr(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let map = attr::get(c, &this, "map")?;
    let nonempty = c.truthy(&map)?;
    let class = attr::get(c, &this, "__class__")?;
    let name = attr::get(c, &class, "__name__")?;
    let name = c.host.to_str(&name)?;
    if !nonempty {
        return Ok(Value::str(&format!("{name}()")));
    }
    let function = base::global_value(c, CLASS.module, "list", Value::Builtin("list"))?;
    let map = attr::get(c, &this, "map")?;
    let keys = attr::call(c, &map, "keys", vec![])?;
    let values = if matches!(function, Value::Builtin(_)) {
        Value::List(iter::items(c, &keys)?)
    } else {
        c.host.call_kw_preserving(&function, vec![keys], vec![])?
    };
    Ok(Value::str(&format!("{name}({})", c.host.repr(&values)?)))
}

/// `intersection(self, other)`
pub static ORDEREDSET_INTERSECTION: Op = Op::method(
    "OrderedSet.intersection",
    "sympy.core.containers.OrderedSet.intersection",
    "OrderedSet",
    &[pos("self", Ty::Any), pos("other", Ty::Any)],
    Ty::Any,
    orderedset_intersection,
)
.borrow_objects();

pub fn orderedset_intersection(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    filter(c, a, true)
}

/// `difference(self, other)`
pub static ORDEREDSET_DIFFERENCE: Op = Op::method(
    "OrderedSet.difference",
    "sympy.core.containers.OrderedSet.difference",
    "OrderedSet",
    &[pos("self", Ty::Any), pos("other", Ty::Any)],
    Ty::Any,
    orderedset_difference,
)
.borrow_objects();

pub fn orderedset_difference(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    filter(c, a, false)
}

/// `update(self, iterable)`
pub static ORDEREDSET_UPDATE: Op = Op::method(
    "OrderedSet.update",
    "sympy.core.containers.OrderedSet.update",
    "OrderedSet",
    &[pos("self", Ty::Any), pos("iterable", Ty::Any)],
    Ty::Any,
    orderedset_update,
)
.borrow_objects();

pub fn orderedset_update(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let it = iter::of(c, &a.value(1))?;
    while let Some(value) = c.host.next_object(&it)? {
        attr::call(c, &this, "add", vec![value])?;
    }
    Ok(Value::None)
}

pub fn filter(c: &Ctx<'_>, a: &Args, include: bool) -> Result<Value> {
    let this = a.value(0);
    let class = attr::get(c, &this, "__class__")?;
    let it = iter::of(c, &this)?;
    let mut values = vec![];
    while let Some(value) = c.host.next_object(&it)? {
        if slot::contains(c, &a.value(1), &value)? == include {
            values.push(value);
        }
    }
    let values = if c.host.exports_containers() {
        Value::List(values)
    } else {
        Value::Shared(crate::object::list::new(values).object())
    };
    base::construct(c, &class, vec![values], vec![])
}

crate::register_ops! {
    ORDEREDSET_DUNDER_INIT,
    ORDEREDSET_DUNDER_LEN,
    ORDEREDSET_DUNDER_CONTAINS,
    ORDEREDSET_ADD,
    ORDEREDSET_DISCARD,
    ORDEREDSET_POP,
    ORDEREDSET_DUNDER_ITER,
    ORDEREDSET_DUNDER_REPR,
    ORDEREDSET_INTERSECTION,
    ORDEREDSET_DIFFERENCE,
    ORDEREDSET_UPDATE,
}
