//! Utilities partition views over the existing engine state machines.
use crate::object::{attr, generator, iter, list, slot};
use crate::op::{Lit, Ty, opt, pos};
use crate::{Args, Ctx, Op, Result, Value};
use bela_core::Error;
use bela_combinatorics::iterables::partitions::{BinaryPartitions, SetPartitions, ordered_partitions};
use super::multiset_traverser10::{fresh, slice};
use super::slim_ut1_sequences::{integer, unsigned, items, invoke};

crate::register_ops! { ORDERED, BINARY, SET_PARTITIONS, PARTITION, KBINS, }
pub static ORDERED: Op = Op::function("ordered_partitions", "sympy.utilities.iterables.ordered_partitions", &[pos("n", Ty::Any), opt("m", Ty::Any, Lit::None), opt("sort", Ty::Any, Lit::Bool(true))], Ty::Any, ordered).borrow_objects();
pub static BINARY: Op = Op::function("binary_partitions", "sympy.utilities.iterables.binary_partitions", &[pos("n", Ty::Any)], Ty::Any, binary).borrow_objects();
pub static SET_PARTITIONS: Op = Op::function("_set_partitions", "sympy.utilities.iterables._set_partitions", &[pos("n", Ty::Any)], Ty::Any, set_partitions).borrow_objects();
pub static PARTITION: Op = Op::function("_partition", "sympy.utilities.iterables._partition", &[pos("seq", Ty::Any), pos("vector", Ty::Any), opt("m", Ty::Any, Lit::None)], Ty::Any, partition).borrow_objects();
pub static KBINS: Op = Op::function("kbins", "sympy.utilities.iterables.kbins", &[pos("l", Ty::Any), pos("k", Ty::Any), opt("ordered", Ty::Any, Lit::None)], Ty::Any, kbins).borrow_objects();

pub fn replace(c: &Ctx<'_>, target: &Value, values: Vec<Value>) -> Result<()> {
    let key = Value::Slice(std::sync::Arc::new(crate::slice::Slice {
        start: Value::None, stop: Value::None, step: Value::None, original: None,
    }));
    if let Some(state) = list::of(target) {
        if let Some(host) = list::host(&state)? {
            host.call("__setitem__", vec![key, Value::List(values)])?;
        } else {
            let (old, generation) = list::take_for_sort(&state)?;
            list::restore_after_sort(&state, values, generation)?;
            // Finalizers see the replacement, never a temporarily empty list.
            drop(old);
        }
    } else {
        c.host.call_function("operator", "setitem", vec![target.clone(), key, Value::List(values)], vec![])?;
    }
    Ok(())
}
fn ints(values: &[i64]) -> Vec<Value> { values.iter().map(|&v| Value::int(v)).collect() }
fn ordered(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let sort = c.host.strict_bool(&a.value(2), "sort")?;
    let mut machine: Option<Box<dyn Iterator<Item=(Vec<i64>, Option<i64>)> + Send>> = None;
    let mut tag = None;
    let mut reset_size = 0usize;
    Ok(generator::generator(vec![a.value(0), a.value(1), Value::None], move |c, locals| {
        if machine.is_none() {
            // Comparisons precede integer conversion, and validation is lazy.
            let degenerate = c.host.compare("<", &locals[0], &Value::int(1))?
                || (!locals[1].is_none() && c.host.compare("<", &locals[1], &Value::int(1))?);
            machine = Some(if degenerate { Box::new(std::iter::once((vec![], None))) } else {
                let m = if locals[1].is_none() { None } else { Some(integer(c, &locals[1])?) };
                ordered_partitions(integer(c, &locals[0])?, m, sort)
            });
        }
        if let Some(b) = tag { replace(c, &locals[2], vec![Value::int(b); reset_size])?; }
        let Some((values, next_tag)) = machine.as_mut().unwrap().next() else { return Ok(None); };
        let result = match next_tag {
            Some(t) if tag == Some(t) => { replace(c, &locals[2], ints(&values))?; locals[2].clone() }
            Some(t) => { locals[2] = fresh(ints(&values)); tag = Some(t); reset_size = values.len(); locals[2].clone() }
            None => fresh(ints(&values)),
        };
        Ok(Some(result))
    }))
}
fn binary(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let n = integer(c, &a.value(0))?;
    let mut machine = None;
    Ok(generator::generator(vec![Value::None], move |c, locals| {
        if machine.is_none() {
            machine = Some(BinaryPartitions::new(n).map_err(|e| Error::InvalidArgument(e.message))?);
            locals[0] = fresh(vec![]);
        }
        let it = machine.as_mut().unwrap();
        let Some((values, reused)) = it.next() else { return Ok(None); };
        replace(c, &locals[0], ints(it.current()))?;
        Ok(Some(if reused { locals[0].clone() } else { fresh(ints(&values)) }))
    }))
}
fn set_partitions(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let n = unsigned(c, &a.value(0))?;
    let mut machine = SetPartitions::new(n);
    Ok(generator::generator(vec![fresh(vec![Value::int(0); n])], move |c, locals| {
        let Some((count, vector)) = machine.next() else { return Ok(None); };
        replace(c, &locals[0], vector.into_iter().map(|v| Value::int(v as i64)).collect())?;
        Ok(Some(Value::Tuple(vec![Value::int(count as i64), locals[0].clone()])))
    }))
}
fn partition(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let seq = a.value(0);
    let mut vector = a.value(1);
    let m = a.value(2);
    let count = if m.is_none() {
        let mut maximum: Option<Value> = None;
        for value in items(c, &vector)? {
            if maximum.as_ref().map_or(Ok(true), |m| c.host.compare(">", &value, m))? { maximum = Some(value); }
        }
        let maximum = maximum.ok_or_else(|| Error::InvalidArgument("max() iterable argument is empty".into()))?;
        unsigned(c, &maximum)?.checked_add(1).ok_or_else(|| Error::Overflow("Python int too large to convert to C unsigned long".into()))?
    } else {
        let int = c.host.module_value("builtins", "int", Value::Class("builtins.int".into()))?;
        if matches!(vector, Value::Int(_) | Value::Bool(_)) || c.host.instance_of(&vector, &int)? { let count = unsigned(c, &vector)?; vector = m; count }
        else { unsigned(c, &m)? }
    };
    let bins: Vec<Value> = (0..count).map(|_| fresh(vec![])).collect();
    let it = iter::of(c, &vector)?;
    let mut i = 0;
    while let Some(value) = c.host.next_object(&it)? {
        let index = bela_combinatorics::iterables::slim_ut1::bin_index(integer(c, &value)?, count)
            .map_err(|e| Error::Index(e.message))?;
        let item = slot::get_item(c, &seq, &Value::int(i))?;
        attr::call(c, &bins[index], "append", vec![item])?;
        i += 1;
    }
    Ok(fresh(bins))
}
fn bin_permutations(c: &Ctx<'_>, value: Value) -> Result<Value> {
    let value = crate::object::copy::adopt_snapshot(c, value)?;
    let n = slot::len(c, &value)?;
    let mut machine = bela_combinatorics::iterables::arrangements::Arrangements::new(vec![1; n], n);
    Ok(generator::generator(vec![value], move |c, locals| {
        let Some(indices) = machine.next() else { return Ok(None); };
        let mut result = vec![];
        for i in indices { result.push(slot::get_item(c, &locals[0], &Value::int(i as i64))?); }
        Ok(Some(fresh(result)))
    }))
}

fn kbins(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let k = integer(c, &a.value(1))?;
    let mut initialized = false;
    let mut mode = -1;
    let mut cuts: Vec<std::ops::Range<usize>> = vec![];
    // seq, ordered flag, outer iterator, inner iterator; no captured Values.
    Ok(generator::generator(vec![a.value(0), a.value(2), Value::None, Value::None], move |c, locals| {
        use crate::ops::iterables::{combos, parts};
        if !initialized {
            initialized = true;
            if locals[1].is_none() || c.host.same_object(&locals[1], &Value::None) {
                locals[2] = invoke(c, &parts::SEQUENCE_PARTITIONS, vec![locals[0].clone(), Value::int(k)])?;
            } else {
                for candidate in [11, 0, 10, 1] {
                    if c.host.eq(&locals[1], &Value::int(candidate))? { mode = candidate; break; }
                }
                locals[2] = match mode {
                    11 => invoke(c, &combos::MULTISET_PERMUTATIONS, vec![locals[0].clone()])?,
                    0 | 10 => invoke(c, &parts::MULTISET_PARTITIONS, vec![locals[0].clone(), Value::int(k)])?,
                    1 => invoke(c, &parts::PARTITIONS, vec![Value::int(slot::len(c, &locals[0])? as i64), Value::int(k), Value::None, Value::Bool(true)])?,
                    _ => return Err(Error::InvalidArgument(format!("ordered must be one of 00, 01, 10 or 11, not {}", c.host.to_str(&locals[1])?)).into()),
                };
            }
        }
        loop {
            if mode == -1 || mode == 0 { return c.host.next_object(&locals[2]); }
            if !locals[3].is_none() {
                if let Some(value) = c.host.next_object(&locals[3])? {
                    return Ok(Some(match mode {
                        10 => fresh(items(c, &value)?),
                        1 => {
                            let mut bins = vec![];
                            for r in &cuts { bins.push(slice(c, &value, Value::int(r.start as i64), Value::int(r.end as i64))?); }
                            fresh(bins)
                        },
                        _ => value,
                    }));
                }
                locals[3] = Value::None;
            }
            let Some(value) = c.host.next_object(&locals[2])? else { return Ok(None); };
            locals[3] = match mode {
                11 => invoke(c, &parts::SEQUENCE_PARTITIONS, vec![value, Value::int(k)])?,
                10 => bin_permutations(c, value)?,
                1 => {
                    let pair = items(c, &value)?;
                    if integer(c, &pair[0])? != k { continue; }
                    let mut sizes = vec![];
                    let pairs = attr::call(c, &pair[1], "items", vec![])?;
                    for p in items(c, &pairs)? {
                        let p = items(c, &p)?;
                        sizes.push((integer(c, &p[0])?, integer(c, &p[1])?));
                    }
                    sizes.sort_unstable();
                    cuts = bela_combinatorics::iterables::slim_ut1::bin_ranges(&sizes);
                    invoke(c, &combos::MULTISET_PERMUTATIONS, vec![locals[0].clone()])?
                },
                _ => unreachable!(),
            };
        }
    }))
}
