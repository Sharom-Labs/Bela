//! Derangement protocols; permutations and multiset search stay in the engine.
use crate::object::{attr, callable, generator, slot, sort};
use crate::op::{Lit, Ty, opt, pos};
use crate::{Args, Ctx, Op, Result, Value};
use bela_core::Error;
use bela_combinatorics::iterables::arrangements::Arrangements;
use bela_combinatorics::iterables::derangements::MultisetDerangements;
use crate::ops::iterables::{classes, Index};
use super::multiset_traverser10::{fresh, slice};
use super::slim_ut1_sequences::{integer, items, invoke};
use super::slim_ut1_partitions::replace;

crate::register_ops! { MULTISET, RANDOM, }
pub static MULTISET: Op = Op::function("multiset_derangements", "sympy.utilities.iterables.multiset_derangements", &[pos("s", Ty::Any)], Ty::Any, multiset).borrow_objects();
pub static RANDOM: Op = Op::function("random_derangement", "sympy.utilities.iterables.random_derangement", &[pos("t", Ty::Any), opt("choice", Ty::Any, Lit::None), opt("strict", Ty::Any, Lit::Bool(true))], Ty::Any, random).borrow_objects();

// A generic callable, not a new Host service. The lexical mode is visible to GC.
static SORT_KEY: Op = Op::function("_slim_ut1_derangement_key", "sympy_bela._runtime._slim_ut1_derangement_key", &[pos("mode", Ty::Any), pos("entry", Ty::Any)], Ty::Any, |c, a| {
    let entry = a.value(1);
    let count = slot::get_item(c, &entry, &Value::int(0))?;
    Ok(if integer(c, &a.value(0))? == 0 { count } else { Value::Tuple(vec![count, slot::get_item(c, &entry, &Value::int(1))?]) })
}).borrow_objects();
fn sort_key(c: &Ctx<'_>, mode: i64) -> Result<Value> {
    if c.host.exports_containers() {
        let fields = if mode == 0 { vec![Value::int(0)] } else { vec![Value::int(0), Value::int(1)] };
        return c.host.call_function("operator", "itemgetter", fields, vec![]);
    }
    Ok(callable::function(callable::Function { op: &SORT_KEY, captures: Value::int(mode), capture_names: &["mode"], defaults: vec![], name: "<lambda>", qualname: "<lambda>", module: "sympy.utilities.iterables" }))
}
fn same_literal(left: &Value, right: &Value) -> bool {
    match (left, right) {
        (Value::Int(x), Value::Int(y)) => x == y,
        (Value::Str(x), Value::Str(y)) => std::sync::Arc::ptr_eq(x, y),
        (Value::Float(x), Value::Float(y)) => x == y,
        _ => false,
    }
}
fn ordered(c: &Ctx<'_>, values: Vec<Value>) -> Result<Vec<Value>> {
    static ORDERED: crate::operation_ref::OperationRef =
        crate::operation_ref::OperationRef::new("ordered");
    let sorted = invoke(c, &ORDERED, vec![Value::List(values)])?;
    items(c, &sorted)
}

fn multiset(_: &Ctx<'_>, a: &Args) -> Result<Value> {
    let mut initialized = false;
    let mut distinct: Option<Arrangements> = None;
    let mut small: Vec<Vec<usize>> = vec![];
    let mut multi: Option<MultisetDerangements> = None;
    let mut mapped = false;
    let mut shared = false;
    // input, mapping keys, shared output, recursive integer-label generator.
    Ok(generator::generator(vec![a.value(0), Value::None, Value::None, Value::None], move |c, locals| {
        if !initialized {
            initialized = true;
            let values = items(c, &locals[0])?;
            match classes(c, &values) {
                Ok(_) => {
                    // Keep the second hash/equality pass of the previous binding.
                    let (cls, keys) = classes(c, &values)?;
                    let n = values.len();
                    let mut counts = vec![0usize; keys.len()];
                    for &class in &cls { counts[class] += 1; }
                    let mx = counts.iter().copied().max().ok_or_else(|| Error::InvalidArgument("max() iterable argument is empty".into()))?;
                    if mx * 2 > n { return Ok(None); }
                    if keys.len() == n {
                        small = match n { 2 => vec![vec![1, 0]], 3 => vec![vec![1, 2, 0], vec![2, 0, 1]], _ => vec![] };
                        small.reverse();
                        distinct = (n > 3).then(|| Arrangements::new(vec![1; n], n));
                        locals[1] = fresh(values);
                    } else {
                        let major = counts.iter().position(|&v| v == mx).unwrap();
                        let others: Vec<usize> = (0..keys.len()).filter(|&i| i != major).collect();
                        // Sort class numbers alongside their exact key objects.
                        let ranked = ordered(c, others.iter().map(|&i| keys[i].clone()).collect())?;
                        let mut rank = vec![0; keys.len()];
                        for (r, key) in ranked.iter().enumerate() {
                            let mut found = None;
                            for &i in &others {
                                if c.host.same_object(&keys[i], key) || same_literal(&keys[i], key) || c.host.eq(&keys[i], key)? {
                                    found = Some(i);
                                    break;
                                }
                            }
                            let i = found.ok_or_else(|| Error::Runtime("ordered key missing from multiset".into()))?;
                            rank[i] = r;
                        }
                        rank[major] = others.len();
                        let triples = fresh(keys.iter().enumerate().map(|(i, key)| Value::Tuple(vec![Value::int((counts[i]) as i64), key.clone(), Value::int(i as i64)])).collect());
                        let sorted = sort::sorted(c, &triples, Some(sort_key(c, 1)?), None)?;
                        let mut take = vec![];
                        for row in items(c, &sorted)? {
                            let row = items(c, &row)?;
                            take.push((integer(c, &row[2])? as usize, integer(c, &row[0])? as usize));
                        }
                        multi = Some(MultisetDerangements::new(cls, &counts, major, &rank, take));
                        locals[1] = fresh(keys);
                        locals[2] = fresh(vec![Value::None; n]);
                        shared = true;
                    }
                }
                Err(e) if c.host.is_type_error(&e) => {
                    let unique = invoke(c, &super::slim_ut1_sequences::UNIQ, vec![locals[0].clone()])?;
                    let keys = ordered(c, items(c, &unique)?)?;
                    let mut labels = vec![];
                    for value in &values {
                        let mut found = None;
                        for (i, key) in keys.iter().enumerate() {
                            // The old binding's position search deliberately treats
                            // comparison errors as false; preserve that boundary.
                            if c.host.eq(key, value).unwrap_or(false) { found = Some(i); break; }
                        }
                        let i = found.ok_or_else(|| Error::Runtime("one of the keys".into()))?;
                        labels.push(Value::int(i as i64));
                    }
                    locals[3] = invoke(c, &MULTISET, vec![fresh(labels)])?;
                    locals[1] = fresh(keys);
                    mapped = true;
                }
                Err(e) => return Err(e),
            }
        }
        if mapped {
            let Some(value) = c.host.next_object(&locals[3])? else { return Ok(None); };
            let mut result = vec![];
            for label in items(c, &value)? { result.push(slot::get_item(c, &locals[1], &label)?); }
            return Ok(Some(fresh(result)));
        }
        let permutation = if let Some(machine) = &mut multi { machine.next() }
            else if let Some(machine) = &mut distinct { machine.find(|p| p.iter().enumerate().all(|(i, &j)| i != j)) }
            else { small.pop() };
        let Some(permutation) = permutation else {
            if shared { for i in 0..slot::len(c, &locals[2])? { slot::set_item(c, &locals[2], Value::int(i as i64), Value::None)?; } }
            return Ok(None);
        };
        let mut result = vec![];
        for index in permutation { result.push(slot::get_item(c, &locals[1], &Value::int(index as i64))?); }
        Ok(Some(if shared {
            for (i, value) in result.into_iter().enumerate() { slot::set_item(c, &locals[2], Value::int(i as i64), value)?; }
            locals[2].clone()
        } else { fresh(result) }))
    }))
}

fn shuffle(c: &Ctx<'_>, choice: &Value, values: &Value) -> Result<()> {
    for i in (1..slot::len(c, values)?).rev() {
        let options = slice(c, values, Value::int(0), Value::int((i + 1) as i64))?;
        let x = if matches!(choice, Value::Builtin("_slim_ut1_secure_choice")) {
            let j = bela_combinatorics::iterables::slim_ut1::secure_index(i + 1).map_err(|e| Error::Runtime(e.message))?;
            slot::get_item(c, &options, &Value::int(j as i64))?
        } else { c.host.call_kw_preserving(choice, vec![options], vec![])? };
        let j = attr::call(c, values, "index", vec![x])?;
        let a = slot::get_item(c, values, &Value::int(i as i64))?;
        let b = slot::get_item(c, values, &j)?;
        slot::set_item(c, values, Value::int(i as i64), b)?;
        slot::set_item(c, values, j, a)?;
    }
    Ok(())
}
fn random(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let strict = c.host.strict_bool(&a.value(2), "strict")?;
    let choice = if a.value(1).is_none() {
        if c.host.exports_containers() { c.host.module_value("secrets", "choice", Value::None)? }
        else { Value::Builtin("_slim_ut1_secure_choice") }
    } else { a.value(1) };
    random_value(c, &a.value(0), &choice, strict)
}
fn random_value(c: &Ctx<'_>, input: &Value, choice: &Value, strict: bool) -> Result<Value> {
    let values = items(c, input)?;
    // Intentionally walk input a second time (a one-shot input is exhausted).
    let mut index = Index::default();
    let mut multiplicities = Vec::<usize>::new();
    let iterator = crate::object::iter::of(c, input)?;
    while let Some(value) = c.host.next_object(&iterator)? {
        let class = index.add(c, &value)?;
        if class == multiplicities.len() { multiplicities.push(1); }
        else { multiplicities[class] += 1; }
    }
    let mut ms: Vec<_> = index.keys.into_iter().zip(multiplicities).collect();
    ms.sort_by_key(|(_, count)| *count);
    let (major, maximum) = ms.last().cloned().ok_or_else(|| Error::Index("list index out of range".into()))?;
    let n = values.len();
    let excess = 2 * maximum as i64 - n as i64;
    if excess > 0 {
        if strict { return Err(Error::InvalidArgument("no derangement possible".into()).into()); }
        let mut options = vec![];
        for (i, value) in values.iter().enumerate() { if c.host.eq(value, &major)? { options.push(Value::int(i as i64)); } }
        let options = fresh(options);
        shuffle(c, choice, &options)?;
        let mut stay = vec![];
        for i in 0..excess { stay.push(integer(c, &slot::get_item(c, &options, &Value::int(i))?)? as usize); }
        stay.sort_unstable();
        let result = fresh(values);
        for &i in stay.iter().rev() { slot::del_item(c, &result, &Value::int(i as i64))?; }
        let result = random_value(c, &result, choice, true)?;
        for &i in &stay { attr::call(c, &result, "insert", vec![Value::int(i as i64), major.clone()])?; }
        let is_string = if c.host.exports_containers() {
            let class = c.host.class_of(input)?;
            let str_class = c.host.module_value("builtins", "str", Value::Builtin("str"))?;
            c.host.same_object(&class, &str_class)
        } else { matches!(input, Value::Str(_)) };
        return if is_string { attr::call(c, &Value::str(""), "join", vec![result]) } else { Ok(result) };
    }
    if n == ms.len() {
        let result = fresh(values.clone());
        loop {
            shuffle(c, choice, &result)?;
            let mut good = true;
            for (i, old) in values.iter().enumerate() {
                let new = slot::get_item(c, &result, &Value::int(i as i64))?;
                if !c.truthy(&c.host.rich_compare("!=", &new, old)?)? { good = false; break; }
            }
            if good { return Ok(result); }
        }
    }
    let result = fresh(vec![Value::None; n]);
    loop {
        let mut complete = true;
        for (element, count) in ms.iter().rev() {
            let mut options = vec![];
            for (i, old) in values.iter().enumerate() {
                if slot::get_item(c, &result, &Value::int(i as i64))?.is_none() && c.truthy(&c.host.rich_compare("!=", old, element)?)? { options.push(Value::int(i as i64)); }
            }
            if options.len() < *count { replace(c, &result, vec![Value::None; n])?; complete = false; break; }
            let options = fresh(options);
            shuffle(c, choice, &options)?;
            for i in 0..*count {
                let index = slot::get_item(c, &options, &Value::int(i as i64))?;
                slot::set_item(c, &result, index, element.clone())?;
            }
        }
        if complete { return Ok(result); }
    }
}
