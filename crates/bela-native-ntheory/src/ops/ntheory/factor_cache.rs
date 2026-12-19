//! `sympy.ntheory.factor_.FactorCache`, the first class on the generic
//! object model (`docs/design/general-capabilities.md`, milestone C).
//!
//! Each kernel follows SymPy's source call site by call site (contract
//! A6.1): `self.m(...)` is an ordinary attribute call, `self[n] = p`,
//! `n in x` and `len(x)` are implicit special methods, mutable attributes
//! are re-read where the source reads them, and arguments are compared and
//! returned as the caller's own objects (A7.5). On a Python object every
//! step is the runtime's own operation; on a native instance (a C caller's)
//! every step is engine code.
use num_bigint::BigInt;

use crate::object::class::{ClassSpec, Property};
use crate::object::{attr, dict, slot};
use crate::op::{Lit, Ty, opt, pos};
use crate::{Args, Ctx, Op, Result, Value};
use bela_core::Error;

crate::register_ops! {
    INIT, LEN, CONTAINS, GETITEM, SETITEM, DELITEM, ITER, CACHE_CLEAR, GET, ADD, GET_EXTERNAL,
}

pub static CLASS: ClassSpec = ClassSpec {
    key: "sympy.ntheory.factor_.FactorCache",
    name: "FactorCache",
    module: "sympy.ntheory.factor_",
    properties: &[Property {
        name: "maxsize",
        get: maxsize_get,
        set: Some(maxsize_set),
    }],
    methods: &[
        &INIT,
        &LEN,
        &CONTAINS,
        &GETITEM,
        &SETITEM,
        &DELITEM,
        &ITER,
        &CACHE_CLEAR,
        &GET,
        &ADD,
        &GET_EXTERNAL,
    ],
};

fn int(n: usize) -> Value {
    Value::Int(BigInt::from(n).into())
}

/// `v is None` (identity, not `==`).
fn is_none(c: &Ctx<'_>, v: &Value) -> bool {
    v.is_none() || c.host.same_object(v, &Value::None)
}

fn cache(c: &Ctx<'_>, this: &Value) -> Result<Value> {
    attr::get(c, this, "_cache")
}

/// `self._cache.popitem(False)`, on whatever `_cache` is now.
fn pop_oldest(c: &Ctx<'_>, this: &Value) -> Result<()> {
    attr::call(c, &cache(c, this)?, "popitem", vec![Value::Bool(false)]).map(drop)
}

fn maxsize_get(c: &Ctx<'_>, this: &Value) -> Result<Value> {
    attr::get(c, this, "_maxsize")
}

fn maxsize_set(c: &Ctx<'_>, this: &Value, value: Value) -> Result<()> {
    if !is_none(c, &value) && c.host.compare("<=", &value, &Value::int(0))? {
        return Err(Error::InvalidArgument(
            "maxsize must be None or a non-negative integer.".into(),
        )
        .into());
    }
    attr::set(c, this, "_maxsize", value.clone())?;
    if !is_none(c, &value) {
        while c
            .host
            .compare(">", &int(slot::len(c, &cache(c, this)?)?), &value)?
        {
            pop_oldest(c, this)?;
        }
    }
    Ok(())
}

/// `KeyError(f"{n} does not exist.")`.
fn does_not_exist(c: &Ctx<'_>, n: &Value) -> Result<crate::NativeError> {
    let message = format!("{} does not exist.", c.host.format_object(n)?);
    Ok(crate::NativeError::Key {
        key: Value::str(&message),
        message,
    })
}

fn new_cache() -> Value {
    Value::Shared(dict::new(dict::Flavor::OrderedDict).object())
}

fn init(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    attr::set(c, &this, "_cache", new_cache())?;
    attr::set(c, &this, "maxsize", a.value(1))?;
    Ok(Value::None)
}

/// `isprime(factor)`: SymPy converts with `as_int`; anything else is not.
/// `isprime(v)`: SymPy's `as_int(v)` first, which turns a `bool` or a
/// `TypeError` from `operator.index` into `ValueError(f"{v} is not an
/// integer")` and lets every other exception through.
fn is_prime(c: &Ctx<'_>, v: &Value) -> Result<bool> {
    let not_integer = || -> Result<crate::NativeError> {
        Ok(Error::InvalidArgument(format!("{} is not an integer", c.host.to_str(v)?)).into())
    };
    // `isinstance(n, bool)`: the actual bool type (it has no subclasses),
    // never a type's display name.
    let is_bool = match v {
        Value::Bool(_) => true,
        Value::Foreign(_) => {
            let bool_type = c.host.module_value("builtins", "bool", Value::None)?;
            c.host.instance_of(v, &bool_type)?
        }
        _ => false,
    };
    if is_bool {
        return Err(not_integer()?);
    }
    let n = match c.host.index_integer(v) {
        Ok(n) => n,
        Err(e) if c.host.is_type_error(&e) => return Err(not_integer()?),
        Err(e) => return Err(e),
    };
    Ok(bela_ntheory::isprime(&n.to_big()))
}

fn set_item(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (this, n, factor) = (a.value(0), a.value(1), a.value(2));
    // `1 < factor <= n and n % factor == 0 and isprime(factor)`, short-circuited.
    let valid = c.host.compare("<", &Value::int(1), &factor)?
        && c.host.compare("<=", &factor, &n)?
        && c.host
            .eq(&c.host.rem_verbatim(c.core, &n, &factor)?, &Value::int(0))?
        && is_prime(c, &factor)?;
    if !valid {
        return Err(Error::InvalidArgument(format!(
            "{} is not a prime factor of {}",
            c.host.format_object(&factor)?,
            c.host.format_object(&n)?
        ))
        .into());
    }
    let current = attr::call(c, &cache(c, &this)?, "get", vec![n.clone(), Value::int(0)])?;
    // `max(current, factor)` keeps the first of equal values.
    let larger = if c.host.compare(">", &factor, &current)? {
        factor
    } else {
        current
    };
    slot::set_item(c, &cache(c, &this)?, n, larger)?;
    // `self.maxsize is not None and len(self._cache) > self.maxsize`:
    // `maxsize` is read again after the length, as the source does.
    if !is_none(c, &attr::get(c, &this, "maxsize")?) {
        let length = int(slot::len(c, &cache(c, &this)?)?);
        if c.host
            .compare(">", &length, &attr::get(c, &this, "maxsize")?)?
        {
            pop_oldest(c, &this)?;
        }
    }
    Ok(Value::None)
}

fn get_item(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (this, n) = (a.value(0), a.value(1));
    let factor = attr::call(c, &this, "get", vec![n.clone()])?;
    if is_none(c, &factor) {
        return Err(does_not_exist(c, &n)?);
    }
    Ok(factor)
}

fn del_item(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (this, n) = (a.value(0), a.value(1));
    if !slot::contains(c, &cache(c, &this)?, &n)? {
        return Err(does_not_exist(c, &n)?);
    }
    slot::del_item(c, &cache(c, &this)?, &n)?;
    Ok(Value::None)
}

/// `n` is in the sieve's table: `n <= sieve._list[-1]` and
/// `sieve._list[bisect_left(sieve._list, n)] == n`, with the caller's `n`.
fn in_sieve(c: &Ctx<'_>, n: &Value) -> Result<bool> {
    let table = crate::sieve::global().lock().list.clone();
    let Some(&last) = table.last() else {
        return Ok(false);
    };
    let entry = |i: usize| Value::Int(BigInt::from(table[i]).into());
    if !c
        .host
        .compare("<=", n, &Value::Int(BigInt::from(last).into()))?
    {
        return Ok(false);
    }
    let (mut lo, mut hi) = (0, table.len());
    while lo < hi {
        let mid = (lo + hi) / 2;
        if c.host.compare("<", &entry(mid), n)? {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    // Inconsistent comparisons can run off the table, as SymPy's
    // `sieve._list[i]` does: an IndexError, not a panic.
    if lo >= table.len() {
        return Err(Error::Index("array index out of range".into()).into());
    }
    c.host.eq(&entry(lo), n)
}

fn get(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (this, n, default) = (a.value(0), a.value(1), a.value(2));
    if in_sieve(c, &n)? {
        return Ok(n);
    }
    if slot::contains(c, &cache(c, &this)?, &n)? {
        attr::call(c, &cache(c, &this)?, "move_to_end", vec![n.clone()])?;
        return slot::get_item(c, &cache(c, &this)?, &n);
    }
    let factors = attr::call(c, &this, "get_external", vec![n.clone()])?;
    if c.truthy(&factors)? {
        attr::call(c, &this, "add", vec![n.clone(), factors])?;
        return slot::get_item(c, &cache(c, &this)?, &n);
    }
    Ok(default)
}

fn items_of(c: &Ctx<'_>, v: &Value) -> Result<Vec<Value>> {
    if let Value::List(items) | Value::Tuple(items) = v {
        return Ok(items.clone());
    }
    if let Some(state) = crate::object::list::of(v) {
        return crate::object::list::items(&state);
    }
    c.host.iter_items(v, false)?.ok_or_else(|| {
        Error::Type(format!("'{}' object is not iterable", c.host.type_name(v))).into()
    })
}

/// `sorted(iterable, reverse=True)` by the runtime, its items kept as the
/// caller's own objects (no unboxing of exact integers).
fn runtime_sorted(c: &Ctx<'_>, iterable: Value) -> Result<Vec<Value>> {
    let function = c.host.module_value("builtins", "sorted", Value::None)?;
    let sorted = if matches!(function, Value::Foreign(_)) {
        c.host.call_method_preserving(
            &function,
            "__call__",
            vec![iterable],
            vec![("reverse".into(), Value::Bool(true))],
        )?
    } else {
        c.host.call_function(
            "builtins",
            "sorted",
            vec![iterable],
            vec![("reverse".into(), Value::Bool(true))],
        )?
    };
    if !matches!(sorted, Value::Foreign(_)) {
        return items_of(c, &sorted);
    }
    let iterator = c.host.iterator(&sorted)?;
    let mut items = Vec::new();
    while let Some(item) = c.host.next_object(&iterator)? {
        items.push(item);
    }
    Ok(items)
}

fn add(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let mut n = a.value(1);
    // `sorted(factors, reverse=True)`, decided from the argument as given
    // (never by iterating it first): a runtime iterable goes whole to the
    // runtime's `sorted`, once, with the caller's objects; a native sequence
    // of native integers sorts natively (no comparison can run code).
    let original = a.value(2);
    let runtime = matches!(original, Value::Foreign(_))
        || crate::object::list::of(&original)
            .map(|l| crate::object::list::host(&l).map(|h| h.is_some()))
            .transpose()?
            .unwrap_or(false);
    let factors = if runtime {
        runtime_sorted(c, original)?
    } else {
        let factors = items_of(c, &original)?;
        if factors
            .iter()
            .all(|v| matches!(v, Value::Int(_) | Value::Bool(_)))
        {
            let mut keyed = factors
                .into_iter()
                .map(|v| Ok((c.host.index_integer(&v)?.to_big(), v)))
                .collect::<Result<Vec<_>>>()?;
            // Stable, so equal values keep their order, as `reverse=True` does.
            keyed.sort_by(|(x, _), (y, _)| y.cmp(x));
            keyed.into_iter().map(|(_, v)| v).collect()
        } else {
            runtime_sorted(c, Value::List(factors))?
        }
    };
    for p in factors {
        slot::set_item(c, &this, n.clone(), p.clone())?;
        // `n, _ = remove(n, p)`, SymPy's Python ground-type `remove`: its
        // `f < 2`, `x == 0` and `f == 2` tests run on the caller's objects.
        if c.host.compare("<", &p, &Value::int(2))? {
            return Err(Error::InvalidArgument("factor must be > 1".into()).into());
        }
        if c.host.eq(&n, &Value::int(0))? {
            n = Value::int(0);
            continue;
        }
        let _ = c.host.eq(&p, &Value::int(2))?;
        let (nn, pp) = (
            c.host.index_integer(&n)?.to_big(),
            c.host.index_integer(&p)?.to_big(),
        );
        n = Value::Int(bela_ntheory::util::remove(&nn, &pp).0.into());
    }
    Ok(Value::None)
}

macro_rules! method {
    ($id:ident, $name:literal, $params:expr, $kernel:expr) => {
        pub static $id: Op = Op::method(
            concat!("FactorCache.", $name),
            concat!("sympy.ntheory.factor_.FactorCache.", $name),
            "FactorCache",
            $params,
            Ty::Any,
            $kernel,
        )
        .borrow_objects();
    };
}

method!(
    INIT,
    "__init__",
    &[pos("self", Ty::Any), opt("maxsize", Ty::Any, Lit::None)],
    init
);
method!(LEN, "__len__", &[pos("self", Ty::Any)], |c, a| {
    Ok(int(slot::len(c, &cache(c, &a.value(0))?)?))
});
method!(
    CONTAINS,
    "__contains__",
    &[pos("self", Ty::Any), pos("n", Ty::Any)],
    |c, a| Ok(Value::Bool(slot::contains(
        c,
        &cache(c, &a.value(0))?,
        &a.value(1)
    )?))
);
method!(
    GETITEM,
    "__getitem__",
    &[pos("self", Ty::Any), pos("n", Ty::Any)],
    get_item
);
method!(
    SETITEM,
    "__setitem__",
    &[
        pos("self", Ty::Any),
        pos("n", Ty::Any),
        pos("factor", Ty::Any)
    ],
    set_item
);
method!(
    DELITEM,
    "__delitem__",
    &[pos("self", Ty::Any), pos("n", Ty::Any)],
    del_item
);
method!(ITER, "__iter__", &[pos("self", Ty::Any)], |c, a| {
    // `self._cache.__iter__()`.
    attr::call(c, &cache(c, &a.value(0))?, "__iter__", vec![])
});
method!(
    CACHE_CLEAR,
    "cache_clear",
    &[pos("self", Ty::Any)],
    |c, a| {
        attr::set(c, &a.value(0), "_cache", new_cache())?;
        Ok(Value::None)
    }
);
method!(
    GET,
    "get",
    &[
        pos("self", Ty::Any),
        pos("n", Ty::Any),
        opt("default", Ty::Any, Lit::None)
    ],
    get
);
method!(
    ADD,
    "add",
    &[
        pos("self", Ty::Any),
        pos("n", Ty::Any),
        pos("factors", Ty::Any)
    ],
    add
);
method!(
    GET_EXTERNAL,
    "get_external",
    &[pos("self", Ty::Any), pos("n", Ty::Any)],
    |_, _| Ok(Value::None)
);
