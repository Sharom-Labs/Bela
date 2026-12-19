//! Derangements: `generate_derangements` of a set or multiset.

use bela_combinatorics::iterables::arrangements::Arrangements;
use bela_combinatorics::iterables::derangements::MultisetDerangements;

use super::seq::has_dups;
use super::{Stream, boxed, classes, generator, nothing, ordered, pick, sorted_by, unhashable};
use crate::context::Ctx;
use crate::context::readers::{int_val, list, usize_of, value_error};
use crate::error::Result;
use crate::op::{Op, Ty, pos};
use crate::value::Value;

/// SymPy's `_set_derangements(s)`: the derangements of distinct items, as
/// lists.
fn set_derangements(items: Vec<Value>) -> Stream {
    let n = items.len();
    let mut small: Vec<Vec<usize>> = match n {
        2 => vec![vec![1, 0]],
        3 => vec![vec![1, 2, 0], vec![2, 0, 1]],
        _ => vec![],
    };
    small.reverse();
    let mut perms = (n > 3).then(|| Arrangements::new(vec![1; n], n));
    boxed(move |_| {
        let p = match &mut perms {
            None => small.pop(),
            Some(it) => it
                .by_ref()
                .find(|p| p.iter().enumerate().all(|(i, &j)| i != j)),
        };
        Ok(p.map(|p| Value::List(pick(&items, p))))
    })
}

/// The derangements of a multiset of hashable items: `cls` the class of
/// each and `keys` the first item of each class.
fn hashable_derangements(ctx: &Ctx<'_>, cls: Vec<usize>, keys: Vec<Value>) -> Result<Stream> {
    let n = cls.len();
    let mut cnt = vec![0usize; keys.len()];
    for &c in &cls {
        cnt[c] += 1;
    }
    let Some(&mx) = cnt.iter().max() else {
        return Err(value_error("max() iterable argument is empty"));
    };
    if mx * 2 > n {
        return Ok(nothing());
    }
    if keys.len() == n {
        return Ok(set_derangements(keys));
    }
    let major = cnt.iter().position(|&c| c == mx).expect("a maximum");
    let others: Vec<usize> = (0..keys.len()).filter(|&c| c != major).collect();
    // The classes other than the major one as `ordered` puts them.
    let mut rank = vec![0usize; keys.len()];
    let sorted = ordered(ctx, pick(&keys, others.iter().copied()))?;
    for (r, k) in sorted.iter().enumerate() {
        for &c in &others {
            if ctx.host.eq(&keys[c], k)? {
                rank[c] = r;
                break;
            }
        }
    }
    rank[major] = others.len();
    // `sorted((count, element) ...)`.
    let by_count = sorted_by((0..keys.len()).collect(), |&x: &usize, &y: &usize| {
        if cnt[x] != cnt[y] {
            return Ok(cnt[x] < cnt[y]);
        }
        ctx.host.compare("<", &keys[x], &keys[y])
    })?;
    let take: Vec<(usize, usize)> = by_count.into_iter().map(|c| (c, cnt[c])).collect();
    let mut it = MultisetDerangements::new(cls, &cnt, major, &rank, take);
    Ok(boxed(move |_| {
        Ok(it.next().map(|p| Value::List(pick(&keys, p))))
    }))
}

/// SymPy's `multiset_derangements(s)`, each as a new list.
fn derangements(ctx: &Ctx<'_>, items: &[Value]) -> Result<Stream> {
    match classes(ctx, items) {
        Ok((cls, keys)) => hashable_derangements(ctx, cls, keys),
        Err(e) if unhashable(ctx, &e) => {
            // The items numbered by their place in `ordered(uniq(s))`.
            let mut uniq: Vec<Value> = vec![];
            for x in items {
                let mut seen = false;
                for k in &uniq {
                    if ctx.host.eq(k, x)? {
                        seen = true;
                        break;
                    }
                }
                if !seen {
                    uniq.push(x.clone());
                }
            }
            let keys = ordered(ctx, uniq)?;
            let mut h = Vec::with_capacity(items.len());
            for x in items {
                let mut at = 0;
                for (i, k) in keys.iter().enumerate() {
                    if ctx.host.eq(k, x)? {
                        at = i;
                        break;
                    }
                }
                h.push(int_val(at.into()));
            }
            let mut inner = derangements(ctx, &h)?;
            Ok(boxed(move |ctx| {
                let Some(p) = inner(ctx)? else {
                    return Ok(None);
                };
                let mut out = vec![];
                for j in list(ctx, &p)? {
                    out.push(keys[usize_of(ctx, &j)?].clone());
                }
                Ok(Some(Value::List(out)))
            }))
        }
        Err(e) => Err(e),
    }
}

pub static GENERATE_DERANGEMENTS: Op = Op::function(
    "generate_derangements",
    "sympy.utilities.iterables.generate_derangements",
    &[pos("s", Ty::Any)],
    Ty::Any,
    |_, a| {
        let s = a.value(0);
        Ok(generator(move |ctx| {
            let items = list(ctx, &s)?;
            if !has_dups(ctx, &s)? {
                return Ok(set_derangements(items));
            }
            derangements(ctx, &items)
        }))
    },
);
