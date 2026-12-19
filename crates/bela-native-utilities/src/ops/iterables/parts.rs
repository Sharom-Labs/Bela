//! The partition generators of `sympy.utilities.iterables`: integer
//! partitions, binary partitions, multiset partitions and the cuts of a
//! sequence.

use bela_combinatorics::iterables::enumerative::{
    Enum, Enumeration, Taocp, Traverser, state_parts,
};
use bela_combinatorics::iterables::partitions::{Compositions, IntPartitions, SetPartitions};

use super::seq::has_variety;
use super::{Seq, Stream, as_i64, boxed, generator, int_arg, nothing, once, ordered};
use super::{runs_of, stream};
use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::op::{Lit, Op, Ty, opt, pos, posonly};
use crate::value::Value;

pub static PARTITIONS: Op = Op::function(
    "partitions",
    "sympy.utilities.iterables.partitions",
    &[
        pos("n", Ty::Any),
        opt("m", Ty::Any, Lit::None),
        opt("k", Ty::Any, Lit::None),
        opt("size", Ty::Any, Lit::Bool(false)),
    ],
    Ty::Any,
    |_, a| {
        let (n, m, k, size) = (a.value(0), a.value(1), a.value(2), a.value(3));
        Ok(generator(move |ctx| {
            let below = |v: &Value, bound: i64| -> Result<bool> {
                Ok(!v.is_none() && ctx.host.compare("<", v, &Value::int(bound))?)
            };
            let degenerate =
                ctx.host.compare("<=", &n, &Value::int(0))? || below(&m, 1)? || below(&k, 1)?;
            let it = if degenerate {
                IntPartitions::new(0, None, None)
            } else {
                let bound = |v: &Value| -> Result<Option<i64>> {
                    Ok(if v.is_none() {
                        None
                    } else {
                        Some(as_i64(ctx, v)?)
                    })
                };
                IntPartitions::new(as_i64(ctx, &n)?, bound(&m)?, bound(&k)?)
            };
            let size = ctx.truthy(&size)?;
            Ok(stream(it.map(move |ms| {
                let total: i64 = ms.iter().map(|e| e.1).sum();
                let d = Value::Dict(
                    ms.into_iter()
                        .map(|(p, mult)| (Value::int(p), Value::int(mult)))
                        .collect(),
                );
                if size {
                    Value::Tuple(vec![Value::int(total), d])
                } else {
                    d
                }
            })))
        }))
    },
);

/// The lists of the items in each block of a set partition `(nc, q)`.
fn bins(nc: usize, q: &[usize], items: &[Value]) -> Value {
    let mut rv: Vec<Vec<Value>> = vec![vec![]; nc];
    for (i, &b) in q.iter().enumerate() {
        rv[b].push(items[i].clone());
    }
    Value::List(rv.into_iter().map(Value::List).collect())
}

/// The set partitions of the items into `m` blocks (any number when `m`
/// is None).
fn set_partitions(items: Vec<Value>, m: Option<i64>) -> Stream {
    stream(
        SetPartitions::new(items.len())
            .filter(move |(nc, _)| m.is_none_or(|m| *nc as i64 == m))
            .map(move |(nc, q)| bins(nc, &q, &items)),
    )
}

/// `multiset[:1] * k` of a multiset of equal items (`listed`: of the
/// one-character `str` SymPy puts in a list).
fn repeated(ctx: &Ctx<'_>, seq: &Seq, k: usize, listed: bool) -> Result<Value> {
    let items: Vec<Value> = seq.items.iter().take(k).cloned().collect();
    if listed {
        Ok(Value::List(items))
    } else {
        seq.of(ctx, items)
    }
}

/// The body of SymPy's `multiset_partitions(multiset, m)`.
fn multiset_parts(ctx: &Ctx<'_>, multiset: &Value, m: Option<i64>) -> Result<Stream> {
    let too_many = |n: usize| m.is_some_and(|m| m != 0 && m > n as i64);
    if let Value::Int(_) = multiset {
        let n = int_arg(ctx, multiset)?.max(0) as usize;
        if too_many(n) {
            return Ok(nothing());
        }
        let items: Vec<Value> = (0..n).map(|i| Value::int(i as i64)).collect();
        if m == Some(1) {
            return Ok(once(Value::List(vec![Value::List(items)])));
        }
        if n == 0 {
            // SymPy's `_set_partitions(n)` indexes an empty list for n <= 0.
            return Err(crate::NativeError::Core(bela_core::Error::Index(
                "list index out of range".into(),
            )));
        }
        return Ok(set_partitions(items, m));
    }
    let seq = Seq::read(ctx, multiset)?;
    // `[multiset]` for a `str` of one character: its items are unchanged,
    // but its parts are lists.
    let single = seq.is_text() && seq.items.len() == 1;
    if !has_variety(ctx, &seq.items)? {
        let n = seq.items.len();
        if too_many(n) {
            return Ok(nothing());
        }
        if m == Some(1) {
            return Ok(once(Value::List(vec![repeated(ctx, &seq, n, single)?])));
        }
        let mut it = IntPartitions::new(n as i64, m, None);
        return Ok(boxed(move |ctx| {
            for mut p in it.by_ref() {
                let size: i64 = p.iter().map(|e| e.1).sum();
                if m.is_some_and(|m| size != m) {
                    continue;
                }
                p.sort_unstable();
                let mut rv = vec![];
                for (k, mult) in p {
                    let x = repeated(ctx, &seq, k as usize, single)?;
                    rv.extend(std::iter::repeat_n(x, mult as usize));
                }
                return Ok(Some(Value::List(rv)));
            }
            Ok(None)
        }));
    }
    let sorted = ordered(ctx, seq.items)?;
    let n = sorted.len();
    if too_many(n) {
        return Ok(nothing());
    }
    if m == Some(1) {
        return Ok(once(Value::List(vec![Value::List(sorted)])));
    }
    let groups = runs_of(ctx, &sorted)?;
    if groups.len() == n {
        return Ok(set_partitions(sorted, m));
    }
    let multiplicities: Vec<i64> = groups.iter().map(|g| g.1 as i64).collect();
    let elements: Vec<Value> = groups.into_iter().map(|g| g.0).collect();
    let parts_of = move |parts: Vec<Vec<(usize, i64)>>| -> Value {
        Value::List(
            parts
                .into_iter()
                .map(|part| {
                    let mut l = vec![];
                    for (c, v) in part {
                        l.extend(std::iter::repeat_n(elements[c].clone(), v.max(0) as usize));
                    }
                    Value::List(l)
                })
                .collect(),
        )
    };
    if let Some(m) = m.filter(|&m| m != 0) {
        let mut e = Enumeration::new(
            Traverser::new(),
            Enum::Range { lb: m - 1, ub: m },
            &multiplicities,
        );
        return Ok(boxed(move |_| Ok(e.advance().then(|| parts_of(e.parts())))));
    }
    let mut t = Taocp::new(&multiplicities);
    Ok(boxed(move |_| {
        Ok(t.advance()
            .then(|| parts_of(state_parts(&t.f, t.lpart, &t.pstack))))
    }))
}

pub static MULTISET_PARTITIONS: Op = Op::function(
    "multiset_partitions",
    "sympy.utilities.iterables.multiset_partitions",
    &[pos("multiset", Ty::Any), opt("m", Ty::Any, Lit::None)],
    Ty::Any,
    |_, a| {
        let (multiset, m) = (a.value(0), a.value(1));
        Ok(generator(move |ctx| {
            let m = if m.is_none() {
                None
            } else {
                Some(int_arg(ctx, &m)?)
            };
            multiset_parts(ctx, &multiset, m)
        }))
    },
);

/// SymPy's `sequence_partitions(l, n)` (`empty`:
/// `sequence_partitions_empty`): `l` cut into `n` contiguous parts.
fn sequence_parts(a: &Args, empty: bool) -> Value {
    let (l, n) = (a.value(0), a.value(1));
    generator(move |ctx| {
        let n = int_arg(ctx, &n)?;
        let seq = Seq::read(ctx, &l)?;
        let len = seq.items.len();
        if n == 1 && (empty || len > 0) {
            return Ok(once(Value::List(vec![l])));
        }
        let mut it = if n < 1 {
            Compositions::positive(0, 0)
        } else if empty {
            Compositions::nonnegative(len, n as usize)
        } else {
            Compositions::positive(len, n as usize)
        };
        Ok(boxed(move |ctx| {
            let Some(parts) = it.next() else {
                return Ok(None);
            };
            let mut out = Vec::with_capacity(parts.len());
            let mut i = 0;
            for p in parts {
                out.push(seq.slice(ctx, i, i + p)?);
                i += p;
            }
            Ok(Some(Value::List(out)))
        }))
    })
}

pub static SEQUENCE_PARTITIONS: Op = Op::function(
    "sequence_partitions",
    "sympy.utilities.iterables.sequence_partitions",
    &[posonly("l", Ty::Any), posonly("n", Ty::Any)],
    Ty::Any,
    |_, a| Ok(sequence_parts(a, false)),
);

pub static SEQUENCE_PARTITIONS_EMPTY: Op = Op::function(
    "sequence_partitions_empty",
    "sympy.utilities.iterables.sequence_partitions_empty",
    &[posonly("l", Ty::Any), posonly("n", Ty::Any)],
    Ty::Any,
    |_, a| Ok(sequence_parts(a, true)),
);
