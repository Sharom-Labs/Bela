//! The sequence helpers of `sympy.utilities.iterables`: flattening and
//! reshaping, runs and multiplicities, prefixes and suffixes.

use super::{
    Index, Seq, boxed, counts, generator, int_arg, iterator, rebuild, runs_of, unhashable,
};
use crate::bind::Args;
use crate::context::readers::{
    exact_int, index_error, int_like, integer, list, type_error, unpack, value_error, zero_division,
};
use crate::context::{Ctx, Items};
use crate::error::Result;
use crate::op::{Lit, Op, Ty, opt, pos, varargs};
use crate::value::Value;

/// A bound of `slice(i, j).indices(len)` (step 1).
fn slice_bound(ctx: &Ctx<'_>, v: &Value, len: i64, default: i64) -> Result<i64> {
    if v.is_none() {
        return Ok(default);
    }
    let i = integer(ctx, v)?;
    let len_big = num_bigint::BigInt::from(len);
    let i = if i < num_bigint::BigInt::from(0) {
        i + &len_big
    } else {
        i
    };
    Ok(if i < num_bigint::BigInt::from(0) {
        0
    } else if i > len_big {
        len
    } else {
        num_traits::ToPrimitive::to_i64(&i).unwrap_or(len)
    })
}

pub static IS_PALINDROMIC: Op = Op::function(
    "iterables.is_palindromic",
    "sympy.utilities.iterables.is_palindromic",
    &[
        pos("s", Ty::Any),
        opt("i", Ty::Any, Lit::Int(0)),
        opt("j", Ty::Any, Lit::None),
    ],
    Ty::Any,
    |ctx, a| {
        let s = list(ctx, &a.value(0))?;
        let len = s.len() as i64;
        let i = slice_bound(ctx, &a.value(1), len, 0)?;
        let j = slice_bound(ctx, &a.value(2), len, len)?;
        let m = (j - i).div_euclid(2);
        for k in 0..m.max(0) {
            if !ctx
                .host
                .eq(&s[(i + k) as usize], &s[(j - 1 - k) as usize])?
            {
                return Ok(Value::Bool(false));
            }
        }
        Ok(Value::Bool(true))
    },
);

/// What `flatten` returns: its argument untouched (`levels` exhausted) or
/// a new list.
enum Flat {
    Same,
    Items(Vec<Value>),
}

/// `is_sequence(el, set)`, or `isinstance(el, cls)` when `cls` is given.
fn reducible(ctx: &Ctx<'_>, el: &Value, cls: &Value) -> Result<bool> {
    if !cls.is_none() {
        return ctx.host.instance_of(el, cls);
    }
    Ok(ctx.host.is_sequence(el)?
        || matches!(el, Value::Set(_))
        || (matches!(el, Value::Foreign(_)) && ctx.host.type_name(el) == "set"))
}

fn flat(ctx: &Ctx<'_>, iterable: &Value, levels: Option<&Value>, cls: &Value) -> Result<Flat> {
    let levels = match levels {
        None => None,
        Some(l) => {
            if !ctx.truthy(l)? {
                return Ok(Flat::Same);
            }
            if !ctx.host.compare(">", l, &Value::int(0))? {
                return Err(value_error(format!(
                    "expected non-negative number of levels, got {}",
                    ctx.host.to_str(l)?
                )));
            }
            Some(match exact_int(l) {
                Some(n) => int_like(ctx, n - 1, &[l]),
                None => ctx.host.add(ctx.core, vec![l.clone(), Value::int(-1)])?,
            })
        }
    };
    let mut result = vec![];
    for el in list(ctx, iterable)? {
        if !reducible(ctx, &el, cls)? {
            result.push(el);
            continue;
        }
        // `el.args` of a host object that has them (but an array).
        let el = if ctx.host.has_attr(&el, "args") && !ctx.host.is_array_object(&el) {
            ctx.host.get_attr(&el, "args")?
        } else {
            el
        };
        match flat(ctx, &el, levels.as_ref(), cls)? {
            Flat::Same => result.extend(list(ctx, &el)?),
            Flat::Items(xs) => result.extend(xs),
        }
    }
    Ok(Flat::Items(result))
}

/// `flatten(v)`.
fn flat_all(ctx: &Ctx<'_>, v: &Value) -> Result<Vec<Value>> {
    match flat(ctx, v, None, &Value::None)? {
        Flat::Items(xs) => Ok(xs),
        Flat::Same => list(ctx, v),
    }
}

pub static FLATTEN: Op = Op::function(
    "flatten",
    "sympy.utilities.iterables.flatten",
    &[
        pos("iterable", Ty::Any),
        opt("levels", Ty::Any, Lit::None),
        opt("cls", Ty::Any, Lit::None),
    ],
    Ty::Any,
    |ctx, a| {
        let (iterable, levels) = (a.value(0), a.value(1));
        let levels = (!levels.is_none()).then_some(&levels);
        Ok(match flat(ctx, &iterable, levels, &a.value(2))? {
            Flat::Same => iterable,
            Flat::Items(xs) => Value::List(xs),
        })
    },
);

pub static UNFLATTEN: Op = Op::function(
    "unflatten",
    "sympy.utilities.iterables.unflatten",
    &[pos("iter", Ty::Any), opt("n", Ty::Any, Lit::Int(2))],
    Ty::Any,
    |ctx, a| {
        let n = int_arg(ctx, &a.value(1))?;
        let items = list(ctx, &a.value(0))?;
        if n < 1 || items.len() as i64 % n != 0 {
            return Err(value_error(format!("iter length is not a multiple of {n}")));
        }
        Ok(Value::List(
            items
                .chunks(n as usize)
                .map(|c| Value::Tuple(c.to_vec()))
                .collect(),
        ))
    },
);

/// `sum(flatten(how))`.
fn template_sum(ctx: &Ctx<'_>, how: &Value) -> Result<i64> {
    let mut m = 0i64;
    for x in flat_all(ctx, how)? {
        m += int_arg(ctx, &x)?;
    }
    Ok(m)
}

/// `seq[i:i + n]` with Python's slice semantics: a negative bound counts
/// from the end (a negative template entry makes `i` negative), and the
/// bounds are clamped.
fn window(seq: &[Value], i: i64, n: i64) -> &[Value] {
    let len = seq.len() as i64;
    let bound = |b: i64| (if b < 0 { b + len } else { b }).clamp(0, len) as usize;
    let (start, end) = (bound(i), bound(i.saturating_add(n)));
    if start >= end { &[] } else { &seq[start..end] }
}

/// SymPy's `reshape(seq, how)` before the final `type(seq)(rv)`.
fn reshape_list(ctx: &Ctx<'_>, seq: &[Value], how: &Value) -> Result<Vec<Value>> {
    let m = template_sum(ctx, how)?;
    if m == 0 {
        return Err(zero_division("integer division or modulo by zero"));
    }
    let len = seq.len() as i64;
    if m < 0 || len % m != 0 {
        return Err(value_error(
            "template must sum to positive number that divides the length of the sequence",
        ));
    }
    let template = list(ctx, how)?;
    let mut i = 0i64;
    let mut rv = Vec::with_capacity((len / m) as usize);
    for _ in 0..len / m {
        let mut part = vec![];
        for hi in &template {
            if matches!(hi, Value::Int(_) | Value::Bool(_)) {
                let h = int_arg(ctx, hi)?;
                part.extend_from_slice(window(seq, i, h));
                i = i.saturating_add(h);
            } else {
                let k = template_sum(ctx, hi)?;
                let sub = reshape_list(ctx, window(seq, i, k), hi)?;
                part.push(
                    sub.into_iter()
                        .next()
                        .ok_or_else(|| index_error("list index out of range"))?,
                );
                i = i.saturating_add(k);
            }
        }
        rv.push(rebuild(ctx, how, part)?);
    }
    Ok(rv)
}

pub static RESHAPE: Op = Op::function(
    "iterables.reshape",
    "sympy.utilities.iterables.reshape",
    &[pos("seq", Ty::Any), pos("how", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let (seq, how) = (a.value(0), a.value(1));
        let rv = reshape_list(ctx, &list(ctx, &seq)?, &how)?;
        rebuild(ctx, &seq, rv)
    },
);

pub static GROUP: Op = Op::function(
    "group",
    "sympy.utilities.iterables.group",
    &[
        pos("seq", Ty::Any),
        opt("multiple", Ty::Any, Lit::Bool(true)),
    ],
    Ty::Any,
    |ctx, a| {
        let items = list(ctx, &a.value(0))?;
        let runs = runs_of(ctx, &items)?;
        if !a.truthy(ctx, 1)? {
            return Ok(Value::List(
                runs.into_iter()
                    .map(|(k, n)| Value::Tuple(vec![k, Value::int(n as i64)]))
                    .collect(),
            ));
        }
        let mut out = Vec::with_capacity(runs.len());
        let mut i = 0;
        for (_, n) in runs {
            out.push(Value::List(items[i..i + n].to_vec()));
            i += n;
        }
        Ok(Value::List(out))
    },
);

pub static MULTISET: Op = Op::function(
    "multiset",
    "sympy.utilities.iterables.multiset",
    &[pos("seq", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let items = list(ctx, &a.value(0))?;
        Ok(Value::Dict(
            counts(ctx, &items)?
                .into_iter()
                .map(|(k, n)| (k, Value::int(n as i64)))
                .collect(),
        ))
    },
);

pub static TAKE: Op = Op::function(
    "take",
    "sympy.utilities.iterables.take",
    &[pos("iter", Ty::Any), pos("n", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        // `zip(range(n), iter)`: no item is drawn past the `n`th.
        let n = int_arg(ctx, &a.value(1))?;
        let it = iterator(ctx, &a.value(0))?;
        let mut out = vec![];
        for _ in 0..n.max(0) {
            match ctx.host.next_item(&it)? {
                Some(x) => out.push(x),
                None => break,
            }
        }
        Ok(Value::List(out))
    },
);

pub static DICT_MERGE: Op = Op::function(
    "dict_merge",
    "sympy.utilities.iterables.dict_merge",
    &[varargs("dicts", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        // `merged.update(d)` for each.
        let mut pairs = vec![];
        for d in &a.varargs {
            match ctx.items(d)? {
                Some(Items::Mapping(kv)) => pairs.extend(kv),
                Some(Items::Set(xs) | Items::Sequence(xs)) => {
                    for x in xs {
                        let kv = unpack(ctx, &x, 2)?;
                        pairs.push((kv[0].clone(), kv[1].clone()));
                    }
                }
                None => {
                    return Err(type_error(format!(
                        "'{}' object is not iterable",
                        ctx.host.type_name(d)
                    )));
                }
            }
        }
        ctx.host.dictionary(pairs)
    },
);

/// The sequences of `common_prefix(*seqs)` when it compares them: None
/// for the two early results (`[]`, or the one sequence itself).
fn common(ctx: &Ctx<'_>, a: &Args) -> Result<std::result::Result<Vec<Seq>, Value>> {
    for s in &a.varargs {
        if !ctx.truthy(s)? {
            return Ok(Err(Value::List(vec![])));
        }
    }
    if a.varargs.len() == 1 {
        return Ok(Err(a.varargs[0].clone()));
    }
    if a.varargs.is_empty() {
        return Err(value_error("min() iterable argument is empty"));
    }
    let seqs = a
        .varargs
        .iter()
        .map(|s| Seq::read(ctx, s))
        .collect::<Result<Vec<_>>>()?;
    Ok(Ok(seqs))
}

/// How many leading (or, `back`, trailing) items all the sequences share.
fn shared(ctx: &Ctx<'_>, seqs: &[Seq], back: bool) -> Result<usize> {
    let n = seqs.iter().map(|s| s.items.len()).min().unwrap_or(0);
    let at = |s: &Seq, k: usize| -> Value {
        if back {
            s.items[s.items.len() - 1 - k].clone()
        } else {
            s.items[k].clone()
        }
    };
    for k in 0..n {
        let first = at(&seqs[0], k);
        for s in seqs {
            if !ctx.host.eq(&at(s, k), &first)? {
                return Ok(k);
            }
        }
    }
    Ok(n)
}

pub static COMMON_PREFIX: Op = Op::function(
    "common_prefix",
    "sympy.utilities.iterables.common_prefix",
    &[varargs("seqs", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let seqs = match common(ctx, a)? {
            Ok(seqs) => seqs,
            Err(early) => return Ok(early),
        };
        let k = shared(ctx, &seqs, false)?;
        seqs[0].slice(ctx, 0, k)
    },
);

pub static COMMON_SUFFIX: Op = Op::function(
    "common_suffix",
    "sympy.utilities.iterables.common_suffix",
    &[varargs("seqs", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let seqs = match common(ctx, a)? {
            Ok(seqs) => seqs,
            Err(early) => return Ok(early),
        };
        let k = shared(ctx, &seqs, true)?;
        if k == 0 {
            return Ok(Value::List(vec![]));
        }
        let n = seqs[0].items.len();
        seqs[0].slice(ctx, n - k, n)
    },
);

/// `prefixes(seq)` or, `back`, `postfixes(seq)`.
fn fixes(a: &Args, back: bool) -> Value {
    let seq = a.value(0);
    generator(move |ctx| {
        let seq = Seq::read(ctx, &seq)?;
        let n = seq.items.len();
        let mut i = 0;
        Ok(boxed(move |ctx| {
            if i >= n {
                return Ok(None);
            }
            i += 1;
            Ok(Some(if back {
                seq.slice(ctx, n - i, n)?
            } else {
                seq.slice(ctx, 0, i)?
            }))
        }))
    })
}

pub static PREFIXES: Op = Op::function(
    "prefixes",
    "sympy.utilities.iterables.prefixes",
    &[pos("seq", Ty::Any)],
    Ty::Any,
    |_, a| Ok(fixes(a, false)),
);

pub static POSTFIXES: Op = Op::function(
    "postfixes",
    "sympy.utilities.iterables.postfixes",
    &[pos("seq", Ty::Any)],
    Ty::Any,
    |_, a| Ok(fixes(a, true)),
);

/// `len(list(uniq(items)))` for items that cannot all be hashed.
fn distinct(ctx: &Ctx<'_>, items: &[Value]) -> Result<usize> {
    let mut kept: Vec<&Value> = vec![];
    for x in items {
        let mut seen = false;
        for k in &kept {
            if ctx.host.eq(k, x)? {
                seen = true;
                break;
            }
        }
        if !seen {
            kept.push(x);
        }
    }
    Ok(kept.len())
}

/// SymPy's `has_dups(seq)`.
pub fn has_dups(ctx: &Ctx<'_>, seq: &Value) -> Result<bool> {
    let mapping_or_set = match seq {
        Value::Dict(_) | Value::Set(_) => true,
        Value::Foreign(_) => matches!(ctx.host.type_name(seq).as_str(), "dict" | "set"),
        Value::Expr(_) => {
            ctx.host
                .instance_of(seq, &Value::Class(std::sync::Arc::from("Dict")))?
                || ctx
                    .host
                    .instance_of(seq, &Value::Class(std::sync::Arc::from("Set")))?
        }
        _ => false,
    };
    if mapping_or_set {
        return Ok(false);
    }
    let items = list(ctx, seq)?;
    let mut unique = Index::default();
    for x in &items {
        match unique.find(ctx, x) {
            Ok(Some(_)) => return Ok(true),
            Ok(None) => {
                unique.add(ctx, x)?;
            }
            Err(e) if unhashable(ctx, &e) => return Ok(items.len() != distinct(ctx, &items)?),
            Err(e) => return Err(e),
        }
    }
    Ok(false)
}

pub static HAS_DUPS: Op = Op::function(
    "has_dups",
    "sympy.utilities.iterables.has_dups",
    &[pos("seq", Ty::Any)],
    Ty::Any,
    |ctx, a| Ok(Value::Bool(has_dups(ctx, &a.value(0))?)),
);

/// SymPy's `has_variety(seq)`.
pub fn has_variety(ctx: &Ctx<'_>, items: &[Value]) -> Result<bool> {
    for x in items.iter().skip(1) {
        if !ctx.host.eq(x, &items[0])? {
            return Ok(true);
        }
    }
    Ok(false)
}

pub static HAS_VARIETY: Op = Op::function(
    "has_variety",
    "sympy.utilities.iterables.has_variety",
    &[pos("seq", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let items = list(ctx, &a.value(0))?;
        Ok(Value::Bool(has_variety(ctx, &items)?))
    },
);
