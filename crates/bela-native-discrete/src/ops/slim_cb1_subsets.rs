//! CB1 subset kernels: runtime equality/hash/iteration stay in A6 protocols.
use num_bigint::BigInt;
use crate::{Ctx, Result, Value};
use crate::object::{dict, iter, poisoned, set, slot};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::ops::combinatorics::support as s;
use super::slim_cb1_support as t;
use bela_combinatorics::{graycode as gc, subsets as ss};
use bela_core::Error;

fn next(c: &Ctx<'_>, iterator: &Value) -> Result<Option<Value>> {
    match iterator {
        Value::Iter(f) => (f.lock().map_err(poisoned)?)(),
        _ => c.host.next_object(iterator),
    }
}
fn indices(c: &Ctx<'_>, subset: &Value, superset: &Value) -> Result<Vec<usize>> {
    // As in PySet::new over the collected iterator, finish iteration before
    // hashing any element. Do not eagerly consume the superset: stop as soon
    // as the final subset element has been found.
    let sb = set::from_items(c, set::Flavor::Set, iter::items(c, subset)?)?;
    let d = dict::new(dict::Flavor::Dict);
    let mut complete = false;
    let iterator = iter::of(c, superset)?;
    let mut i = 0;
    while let Some(ai) = next(c, &iterator)? {
        if set::contains(c, &sb, &ai)? {
            dict::set_item(c, &d, ai.clone(), s::int(i))?;
            set::discard(c, &sb, &ai)?;
            if set::len(c, &sb)? == 0 { complete = true; break; }
        }
        i += 1;
    }
    if !complete { return Ok(Vec::new()); }
    let iterator = iter::of(c, subset)?;
    let mut result = Vec::new();
    while let Some(b) = next(c, &iterator)? { result.push(t::usize_(c, &dict::get_item(c, &d, &b)?)?); }
    Ok(result)
}
fn elements(c: &Ctx<'_>, superset: &Value, indices: &[usize]) -> Result<Value> {
    Ok(Value::List(indices.iter().map(|i| slot::get_item(c, superset, &s::int(*i))).collect::<Result<_>>()?))
}
fn bits(c: &Ctx<'_>, value: &Value) -> Result<String> {
    if let Some(s) = c.string_value(value) { return Ok(s); }
    let iterator = iter::of(c, value)?;
    let mut result = String::new();
    while let Some(v) = next(c, &iterator)? { result.push_str(&c.host.format_object(&v)?); }
    Ok(result)
}
fn rank(bits: &str) -> Result<BigInt> {
    if bits.is_empty() { return Err(s::value_error("Gray code dimension must be a positive integer, not 0")); }
    gc::rank(bits).map_err(s::cerr)
}
fn run(c: &Ctx<'_>, op: &str, subset: &Value, superset: &Value, k: Option<BigInt>) -> Result<Value> {
    let n = slot::len(c, superset)?;
    let from_bits = |bits: &str| -> Result<Value> {
        if bits.chars().count() != n { return Err(s::value_error("The sizes of the lists are not equal")); }
        elements(c, superset, &ss::from_bitlist(bits))
    };
    Ok(match op {
        "indices" => s::ints(&indices(c, subset, superset)?),
        "bitlist" => Value::str(&ss::bitlist(&indices(c, subset, superset)?, n)),
        "from_bitlist" => from_bits(&bits(c, subset)?)?,
        "iterate_binary" => {
            let idx = indices(c, subset, superset)?;
            if n == 0 { return Err(s::value_error("invalid literal for int() with base 2: ''")); }
            elements(c, superset, &ss::iterate_binary(&idx, n, &k.unwrap()))?
        }
        "next_lexicographic" | "prev_lexicographic" => {
            let idx = indices(c, subset, superset)?;
            let r = if op == "next_lexicographic" { ss::next_lexicographic(&idx, n) } else { ss::prev_lexicographic(&idx, n) };
            elements(c, superset, &r)?
        }
        "rank_binary" => s::big(gc::parse_bin(&ss::bitlist(&indices(c, subset, superset)?, n)).map_err(s::cerr)?),
        "rank_lexicographic" => s::big(ss::rank_lexicographic(&indices(c, subset, superset)?, n)),
        "rank_gray" => s::big(rank(&ss::bitlist(&indices(c, subset, superset)?, n))?),
        "iterate_graycode" => {
            let bits = ss::bitlist(&indices(c, subset, superset)?, n);
            let card = BigInt::from(1) << n;
            let r = rank(&bits)? + k.unwrap();
            let r = ((r % &card) + &card) % &card;
            from_bits(&gc::unrank(n, &r))?
        }
        "unrank_binary" => {
            let r = k.unwrap();
            let s = if r.sign() == num_bigint::Sign::Minus { format!("b{}", (-r).to_str_radix(2)) } else { gc::to_bin(&r, 0) };
            from_bits(&format!("{s:0>n$}"))?
        }
        "unrank_gray" => from_bits(&gc::unrank(n, &k.unwrap()))?,
        _ => return Err(Error::NotImplemented(format!("Subset.{op}")).into()),
    })
}
pub static SUBSET: Op = Op::function(
    "comb_subset", "sympy_bela.ext._slim_cb1.comb_subset",
    &[pos("op", Ty::Str), pos("subset", Ty::Any), pos("superset", Ty::Any), opt("k", Ty::Any, Lit::None)], Ty::Any,
    |c, a| {
        let k = a.value(3);
        let k = if t::is_none(c, &k) { None } else { Some(t::bigint(c, &k)?) };
        run(c, &c.string(&a.value(0), "op")?, &a.value(1), &a.value(2), k)
    },
).borrow_objects();
crate::register_ops! { SUBSET, }
