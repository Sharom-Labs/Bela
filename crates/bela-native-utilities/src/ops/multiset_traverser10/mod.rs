//! Multiset traversal on shared lists, slot-backed components and live fields.
use crate::object::class::ClassSpec;
use crate::object::{attr, base, dict, iter, list, slot};
use crate::op::{Ty, pos};
use crate::{Args, Arith, Ctx, Op, Result, Value};
use num_traits::ToPrimitive;
use std::sync::Arc;
use bela_core::Error;

pub mod generators;

pub const MODULE: &str = "sympy.utilities.enumerative";
crate::register_classes! { CLASS, }
crate::register_ops! { INIT, TRACE, INITIALIZE, DECREMENT, SMALL, LARGE, RANGE, SPREAD, TOP, ENUM_ALL, ENUM_SMALL, ENUM_LARGE, ENUM_RANGE, COUNT_SLOW, COUNT, }
pub static CLASS: ClassSpec = ClassSpec {
    key: "sympy.utilities.enumerative.MultisetPartitionTraverser",
    name: "MultisetPartitionTraverser",
    module: MODULE,
    properties: &[],
    methods: &[
        &INIT,
        &TRACE,
        &INITIALIZE,
        &DECREMENT,
        &SMALL,
        &LARGE,
        &RANGE,
        &SPREAD,
        &TOP,
        &ENUM_ALL,
        &ENUM_SMALL,
        &ENUM_LARGE,
        &ENUM_RANGE,
        &COUNT_SLOW,
        &COUNT,
    ],
};
macro_rules! method {
    ($name:ident, $short:literal, [$($arg:literal),*], $body:expr) => {
        pub static $name: Op = Op::method(concat!("MultisetPartitionTraverser.", $short), concat!("sympy.utilities.enumerative.MultisetPartitionTraverser.", $short), "MultisetPartitionTraverser", &[$(pos($arg, Ty::Any)),*], Ty::Any, $body).borrow_objects();
    };
}
method!(INIT, "__init__", ["self"], init);
method!(TRACE, "db_trace", ["self", "msg"], trace);
method!(
    INITIALIZE,
    "_initialize_enumeration",
    ["self", "multiplicities"],
    initialize
);
method!(DECREMENT, "decrement_part", ["self", "part"], decrement);
method!(SMALL, "decrement_part_small", ["self", "part", "ub"], small);
method!(
    LARGE,
    "decrement_part_large",
    ["self", "part", "amt", "lb"],
    large
);
method!(
    RANGE,
    "decrement_part_range",
    ["self", "part", "lb", "ub"],
    range
);
method!(SPREAD, "spread_part_multiplicity", ["self"], spread);
method!(TOP, "top_part", ["self"], top);
method!(
    ENUM_ALL,
    "enum_all",
    ["self", "multiplicities"],
    generators::all
);
method!(
    ENUM_SMALL,
    "enum_small",
    ["self", "multiplicities", "ub"],
    generators::small
);
method!(
    ENUM_LARGE,
    "enum_large",
    ["self", "multiplicities", "lb"],
    generators::large
);
method!(
    ENUM_RANGE,
    "enum_range",
    ["self", "multiplicities", "lb", "ub"],
    generators::range
);
method!(
    COUNT_SLOW,
    "count_partitions_slow",
    ["self", "multiplicities"],
    count_slow
);
method!(COUNT, "count_partitions", ["self", "multiplicities"], count);

pub fn num(n: i64) -> Value {
    Value::int(n)
}
pub fn get(c: &Ctx<'_>, o: &Value, name: &str) -> Result<Value> {
    attr::get(c, o, name)
}
pub fn put(c: &Ctx<'_>, o: &Value, name: &str, v: Value) -> Result<()> {
    attr::set(c, o, name, v)
}
pub fn item(c: &Ctx<'_>, o: &Value, k: &Value) -> Result<Value> {
    slot::get_item(c, o, k)
}
pub fn at(c: &Ctx<'_>, o: &Value, i: i64) -> Result<Value> {
    item(c, o, &num(i))
}
pub fn add(c: &Ctx<'_>, a: &Value, b: &Value) -> Result<Value> {
    crate::raw_ops::binary(c, Arith::Add, a, b)
}
pub fn sub(c: &Ctx<'_>, a: &Value, b: &Value) -> Result<Value> {
    crate::raw_ops::binary(c, Arith::Sub, a, b)
}
pub fn mul(c: &Ctx<'_>, a: &Value, b: &Value) -> Result<Value> {
    crate::raw_ops::binary(c, Arith::Mul, a, b)
}
pub fn cmp(c: &Ctx<'_>, op: &str, a: &Value, b: &Value) -> Result<bool> {
    c.truthy(&c.host.rich_compare(op, a, b)?)
}
pub fn fresh(v: Vec<Value>) -> Value {
    Value::Shared(list::new(v).object())
}
pub fn call(c: &Ctx<'_>, o: &Value, name: &str, args: Vec<Value>) -> Result<Value> {
    call_lazy(c, o, name, || Ok(args))
}
pub fn call_lazy(
    c: &Ctx<'_>,
    o: &Value,
    name: &str,
    args: impl FnOnce() -> Result<Vec<Value>>,
) -> Result<Value> {
    if !c.host.exports_containers() && list::of(o).is_some() {
        // Exact native builtin storage: dispatch its existing method kernel.
        return attr::call(c, o, name, args()?);
    }
    let function = attr::get(c, o, name)?;
    c.host.call_kw_preserving(&function, args()?, vec![])
}
pub fn inplace(c: &Ctx<'_>, op: Arith, old: &Value, rhs: &Value) -> Result<Value> {
    if c.host.exports_containers() {
        let name = match op {
            Arith::Add => "iadd",
            Arith::Sub => "isub",
            _ => unreachable!("only add/sub augmented assignments"),
        };
        return c
            .host
            .call_function("operator", name, vec![old.clone(), rhs.clone()], vec![]);
    }
    match c.host.inplace_operator(op.symbol(), old, rhs)? {
        Some(v) => Ok(v),
        None => crate::raw_ops::binary(c, op, old, rhs),
    }
}
pub fn aug(c: &Ctx<'_>, o: &Value, name: &str, op: Arith, rhs: &Value) -> Result<()> {
    let old = get(c, o, name)?;
    let next = inplace(c, op, &old, rhs)?;
    put(c, o, name, next)
}
pub fn trace_msg(c: &Ctx<'_>, o: &Value, msg: &str) -> Result<()> {
    call(c, o, "db_trace", vec![Value::str(msg)])?;
    Ok(())
}
pub fn sum(c: &Ctx<'_>, input: &Value) -> Result<Value> {
    if c.host.exports_containers() {
        let f = base::global_value(c, MODULE, "sum", Value::Builtin("sum"))?;
        return c.host.call_kw_preserving(&f, vec![input.clone()], vec![]);
    }
    let it = iter::of(c, input)?;
    let mut total = num(0);
    while let Some(x) = c.host.next_object(&it)? {
        total = add(c, &total, &x)?;
    }
    Ok(total)
}
pub fn repeat_zero(c: &Ctx<'_>, count: Value) -> Result<Value> {
    let n = c.host.index_integer(&count)?;
    if n.to_big() <= 0.into() {
        return Ok(fresh(vec![]));
    }
    let n = n
        .to_big()
        .to_usize()
        .ok_or_else(|| Error::Overflow("cannot fit 'int' into an index-sized integer".into()))?;
    let mut v = vec![];
    v.try_reserve(n)
        .map_err(|_| Error::Runtime("cannot allocate partition stack".into()))?;
    v.resize(n, num(0));
    Ok(fresh(v))
}
pub fn slice(c: &Ctx<'_>, value: &Value, start: Value, stop: Value) -> Result<Value> {
    let key = Value::Slice(Arc::new(crate::slice::Slice {
        start,
        stop,
        step: Value::None,
        original: None,
    }));
    // Native builtin storage uses the shared indexed slice implementation;
    // views and subclass slots retain their own indexing protocol.
    if !c.host.exports_containers()
        && let Some(state) = list::of(value)
    {
        let Value::List(values) =
            crate::indexed::item(c, &Value::List(list::items(&state)?), &key)?
        else {
            unreachable!("list slice returns list")
        };
        return Ok(fresh(values));
    }
    item(c, value, &key)
}
pub fn init(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let o = a.value(0);
    put(c, &o, "debug", Value::Bool(false))?;
    for name in ["k1", "k2", "p1"] {
        put(c, &o, name, num(0))?;
    }
    for name in ["pstack", "f"] {
        put(c, &o, name, Value::None)?;
    }
    put(c, &o, "lpart", num(0))?;
    put(c, &o, "discarded", num(0))?;
    put(c, &o, "dp_stack", fresh(vec![]))?;
    if c.host.optional_attribute(&o, "dp_map")?.is_none() {
        put(
            c,
            &o,
            "dp_map",
            Value::Shared(dict::new(dict::Flavor::Dict).object()),
        )?;
    }
    Ok(Value::None)
}
pub fn trace(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    if c.truthy(&get(c, &a.value(0), "debug")?)? {
        return Err(Error::Runtime(String::new()).into());
    }
    Ok(Value::None)
}
pub fn initialize(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let o = a.value(0);
    let multiplicities = a.value(1);
    let n = slot::len(c, &multiplicities)?;
    let cardinality = sum(c, &multiplicities)?;
    let count = add(c, &mul(c, &num(n as i64), &cardinality)?, &num(1))?;
    let count = c.host.index_integer(&count)?.to_big();
    let count = if count < 0.into() {
        0
    } else {
        count
            .to_usize()
            .ok_or_else(|| Error::Overflow("Python int too large to convert to C ssize_t".into()))?
    };
    let mut stack = vec![];
    for _ in 0..count {
        stack.push(super::multiset_component10::construct(c)?);
    }
    put(c, &o, "pstack", fresh(stack))?;
    put(c, &o, "f", repeat_zero(c, add(c, &cardinality, &num(1))?)?)?;
    for j in 0..n {
        let ps = at(c, &get(c, &o, "pstack")?, j as i64)?;
        put(c, &ps, "c", num(j as i64))?;
        put(c, &ps, "u", at(c, &multiplicities, j as i64)?)?;
        put(c, &ps, "v", at(c, &multiplicities, j as i64)?)?;
    }
    slot::set_item(c, &get(c, &o, "f")?, num(0), num(0))?;
    slot::set_item(c, &get(c, &o, "f")?, num(1), num(n as i64))?;
    put(c, &o, "lpart", num(0))?;
    Ok(Value::None)
}
pub fn can_decrement(c: &Ctx<'_>, part: &Value, j: usize) -> Result<bool> {
    Ok(if j == 0 {
        cmp(c, ">", &get(c, &at(c, part, 0)?, "v")?, &num(1))?
    } else {
        cmp(c, ">", &get(c, &at(c, part, j as i64)?, "v")?, &num(0))?
    })
}
pub fn reset_tail(c: &Ctx<'_>, part: &Value, j: usize, plen: usize) -> Result<()> {
    let component = at(c, part, j as i64)?;
    aug(c, &component, "v", Arith::Sub, &num(1))?;
    for k in (j + 1)..plen {
        // RHS is evaluated before the assignment's target subscription.
        let u = get(c, &at(c, part, k as i64)?, "u")?;
        put(c, &at(c, part, k as i64)?, "v", u)?;
    }
    Ok(())
}
pub fn decrement(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let part = a.value(1);
    let n = slot::len(c, &part)?;
    for j in (0..n).rev() {
        if can_decrement(c, &part, j)? {
            reset_tail(c, &part, j, n)?;
            return Ok(Value::Bool(true));
        }
    }
    Ok(Value::Bool(false))
}
pub fn small(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let o = a.value(0);
    let part = a.value(1);
    let ub = a.value(2);
    if cmp(c, ">=", &get(c, &o, "lpart")?, &sub(c, &ub, &num(1))?)? {
        aug(c, &o, "p1", Arith::Add, &num(1))?;
        return Ok(Value::Bool(false));
    }
    let n = slot::len(c, &part)?;
    for j in (0..n).rev() {
        if j == 0 {
            let v = sub(c, &get(c, &at(c, &part, 0)?, "v")?, &num(1))?;
            let room = sub(c, &ub, &get(c, &o, "lpart")?)?;
            if cmp(
                c,
                "<",
                &mul(c, &v, &room)?,
                &get(c, &at(c, &part, 0)?, "u")?,
            )? {
                aug(c, &o, "k1", Arith::Add, &num(1))?;
                return Ok(Value::Bool(false));
            }
        }
        if can_decrement(c, &part, j)? {
            reset_tail(c, &part, j, n)?;
            if n > 1 && cmp(c, "==", &get(c, &at(c, &part, 1)?, "v")?, &num(0))? {
                let unallocated = sub(
                    c,
                    &get(c, &at(c, &part, 0)?, "u")?,
                    &get(c, &at(c, &part, 0)?, "v")?,
                )?;
                let room = sub(c, &sub(c, &ub, &get(c, &o, "lpart")?)?, &num(1))?;
                if cmp(
                    c,
                    "==",
                    &unallocated,
                    &mul(c, &room, &get(c, &at(c, &part, 0)?, "v")?)?,
                )? {
                    aug(c, &o, "k2", Arith::Add, &num(1))?;
                    trace_msg(c, &o, "Decrement fails test 3")?;
                    return Ok(Value::Bool(false));
                }
            }
            return Ok(Value::Bool(true));
        }
    }
    Ok(Value::Bool(false))
}
pub fn sum_fields(c: &Ctx<'_>, part: &Value, name: &'static str) -> Result<Value> {
    let function = if c.host.exports_containers() {
        Some(base::global_value(c, MODULE, "sum", Value::Builtin("sum"))?)
    } else {
        None
    };
    let it = iter::of(c, part)?;
    let values = crate::object::generator::generator(vec![it], move |c, locals| {
        c.host
            .next_object(&locals[0])?
            .map(|pc| get(c, &pc, name))
            .transpose()
    });
    match function {
        Some(f) => c.host.call_kw_preserving(&f, vec![values], vec![]),
        None => sum(c, &values),
    }
}
pub fn large(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let o = a.value(0);
    let part = a.value(1);
    let amt = a.value(2);
    let lb = a.value(3);
    if cmp(c, "==", &amt, &num(1))?
        && !c.truthy(&call(c, &o, "decrement_part", vec![part.clone()])?)?
    {
        return Ok(Value::Bool(false));
    }
    let minimum = sub(c, &lb, &get(c, &o, "lpart")?)?;
    if cmp(c, "<=", &minimum, &num(0))? {
        return Ok(Value::Bool(true));
    }
    let total = sum_fields(c, &part, "u")?;
    let allocated = sum_fields(c, &part, "v")?;
    if cmp(c, "<=", &total, &minimum)? {
        return Ok(Value::Bool(false));
    }
    let mut deficit = sub(c, &minimum, &sub(c, &total, &allocated)?)?;
    if cmp(c, "<=", &deficit, &num(0))? {
        return Ok(Value::Bool(true));
    }
    for i in (0..slot::len(c, &part)?).rev() {
        if i == 0 {
            if cmp(c, ">", &get(c, &at(c, &part, 0)?, "v")?, &deficit)? {
                aug(c, &at(c, &part, 0)?, "v", Arith::Sub, &deficit)?;
                return Ok(Value::Bool(true));
            }
            return Ok(Value::Bool(false));
        }
        if cmp(c, ">=", &get(c, &at(c, &part, i as i64)?, "v")?, &deficit)? {
            aug(c, &at(c, &part, i as i64)?, "v", Arith::Sub, &deficit)?;
            return Ok(Value::Bool(true));
        }
        let rhs = get(c, &at(c, &part, i as i64)?, "v")?;
        deficit = inplace(c, Arith::Sub, &deficit, &rhs)?;
        put(c, &at(c, &part, i as i64)?, "v", num(0))?;
    }
    Ok(Value::None)
}
pub fn range(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let o = a.value(0);
    let part = a.value(1);
    let first = call(
        c,
        &o,
        "decrement_part_small",
        vec![part.clone(), a.value(3)],
    )?;
    if !c.truthy(&first)? {
        return Ok(first);
    }
    call(
        c,
        &o,
        "decrement_part_large",
        vec![part, num(0), a.value(2)],
    )
}
pub fn stack_at(c: &Ctx<'_>, o: &Value, i: &Value) -> Result<Value> {
    item(c, &get(c, o, "pstack")?, i)
}
pub fn spread(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let o = a.value(0);
    // Retain the apparently unused initial subscription: it can run user code.
    let _j = item(c, &get(c, &o, "f")?, &get(c, &o, "lpart")?)?;
    let mut k = item(
        c,
        &get(c, &o, "f")?,
        &add(c, &get(c, &o, "lpart")?, &num(1))?,
    )?;
    let base = k.clone();
    let mut changed = false;
    let start = item(c, &get(c, &o, "f")?, &get(c, &o, "lpart")?)?;
    let stop = item(
        c,
        &get(c, &o, "f")?,
        &add(c, &get(c, &o, "lpart")?, &num(1))?,
    )?;
    let start = c
        .host
        .index_integer(&start)?
        .to_i64()
        .ok_or_else(|| Error::Overflow("range index too large".into()))?;
    let stop = c
        .host
        .index_integer(&stop)?
        .to_i64()
        .ok_or_else(|| Error::Overflow("range index too large".into()))?;
    for j in start..stop {
        let unallocated = sub(
            c,
            &get(c, &stack_at(c, &o, &num(j))?, "u")?,
            &get(c, &stack_at(c, &o, &num(j))?, "v")?,
        )?;
        put(c, &stack_at(c, &o, &k)?, "u", unallocated)?;
        if cmp(c, "==", &get(c, &stack_at(c, &o, &k)?, "u")?, &num(0))? {
            changed = true;
        } else {
            let component = get(c, &stack_at(c, &o, &num(j))?, "c")?;
            put(c, &stack_at(c, &o, &k)?, "c", component)?;
            if changed {
                let v = get(c, &stack_at(c, &o, &k)?, "u")?;
                put(c, &stack_at(c, &o, &k)?, "v", v)?;
            } else if cmp(
                c,
                "<",
                &get(c, &stack_at(c, &o, &k)?, "u")?,
                &get(c, &stack_at(c, &o, &num(j))?, "v")?,
            )? {
                let v = get(c, &stack_at(c, &o, &k)?, "u")?;
                put(c, &stack_at(c, &o, &k)?, "v", v)?;
                changed = true;
            } else {
                let v = get(c, &stack_at(c, &o, &num(j))?, "v")?;
                put(c, &stack_at(c, &o, &k)?, "v", v)?;
            }
            k = add(c, &k, &num(1))?;
        }
    }
    if cmp(c, ">", &k, &base)? {
        let next = add(c, &get(c, &o, "lpart")?, &num(1))?;
        put(c, &o, "lpart", next)?;
        slot::set_item(
            c,
            &get(c, &o, "f")?,
            add(c, &get(c, &o, "lpart")?, &num(1))?,
            k,
        )?;
        return Ok(Value::Bool(true));
    }
    Ok(Value::Bool(false))
}
pub fn top(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    top_of(c, &a.value(0))
}
pub fn top_of(c: &Ctx<'_>, o: &Value) -> Result<Value> {
    let stack = get(c, o, "pstack")?;
    let start = item(c, &get(c, o, "f")?, &get(c, o, "lpart")?)?;
    let stop = item(c, &get(c, o, "f")?, &add(c, &get(c, o, "lpart")?, &num(1))?)?;
    slice(c, &stack, start, stop)
}
pub fn count_slow(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let o = a.value(0);
    put(c, &o, "pcount", num(0))?;
    call(c, &o, "_initialize_enumeration", vec![a.value(1)])?;
    loop {
        while c.truthy(&call(c, &o, "spread_part_multiplicity", vec![])?)? {}
        aug(c, &o, "pcount", Arith::Add, &num(1))?;
        while !c.truthy(&call_lazy(c, &o, "decrement_part", || {
            Ok(vec![call(c, &o, "top_part", vec![])?])
        })?)? {
            if cmp(c, "==", &get(c, &o, "lpart")?, &num(0))? {
                return get(c, &o, "pcount");
            }
            aug(c, &o, "lpart", Arith::Sub, &num(1))?;
        }
    }
}
pub fn part_key(c: &Ctx<'_>, o: &Value) -> Result<Value> {
    let function = c.host.module_operation(MODULE, "part_key")?;
    let part = call(c, o, "top_part", vec![])?;
    match function {
        Value::Builtin(_) => super::multiset_family10::key(c, &part),
        f => c.host.call_kw_preserving(&f, vec![part], vec![]),
    }
}
pub fn memo_start(c: &Ctx<'_>, o: &Value, key: Value, count: Option<Value>) -> Result<()> {
    let stack = get(c, o, "dp_stack")?;
    call_lazy(c, &stack, "append", || {
        let count = match count {
            Some(v) => v,
            None => get(c, o, "pcount")?,
        };
        Ok(vec![fresh(vec![Value::Tuple(vec![key, count])])])
    })?;
    Ok(())
}
pub fn count(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let o = a.value(0);
    put(c, &o, "pcount", num(0))?;
    put(c, &o, "dp_stack", fresh(vec![]))?;
    call(c, &o, "_initialize_enumeration", vec![a.value(1)])?;
    let key = part_key(c, &o)?;
    memo_start(c, &o, key, Some(num(0)))?;
    loop {
        while c.truthy(&call(c, &o, "spread_part_multiplicity", vec![])?)? {
            let key = part_key(c, &o)?;
            if slot::contains(c, &get(c, &o, "dp_map")?, &key)? {
                let old = get(c, &o, "pcount")?;
                let rhs = sub(c, &item(c, &get(c, &o, "dp_map")?, &key)?, &num(1))?;
                let next = inplace(c, Arith::Add, &old, &rhs)?;
                put(c, &o, "pcount", next)?;
                aug(c, &o, "lpart", Arith::Sub, &num(1))?;
                break;
            }
            memo_start(c, &o, key, None)?;
        }
        aug(c, &o, "pcount", Arith::Add, &num(1))?;
        while !c.truthy(&call_lazy(c, &o, "decrement_part", || {
            Ok(vec![call(c, &o, "top_part", vec![])?])
        })?)? {
            let frame = call(c, &get(c, &o, "dp_stack")?, "pop", vec![])?;
            let it = iter::of(c, &frame)?;
            while let Some(pair) = c.host.next_object(&it)? {
                let values = super::multiset_family10::unpack(c, &pair, 2)?;
                let result = sub(c, &get(c, &o, "pcount")?, &values[1])?;
                slot::set_item(c, &get(c, &o, "dp_map")?, values[0].clone(), result)?;
            }
            if cmp(c, "==", &get(c, &o, "lpart")?, &num(0))? {
                return get(c, &o, "pcount");
            }
            aug(c, &o, "lpart", Arith::Sub, &num(1))?;
        }
        let key = part_key(c, &o)?;
        let stack = get(c, &o, "dp_stack")?;
        let frame = at(c, &stack, -1)?;
        call_lazy(c, &frame, "append", || {
            Ok(vec![Value::Tuple(vec![key, get(c, &o, "pcount")?])])
        })?;
    }
}
