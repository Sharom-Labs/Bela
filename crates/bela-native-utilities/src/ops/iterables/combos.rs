//! The combinatorial generators of `sympy.utilities.iterables`: multiset
//! permutations and combinations, signed permutations, and the integer
//! sequences (`generate_bell`, `generate_involutions`, `necklaces`,
//! `generate_oriented_forest`).

use bela_combinatorics::iterables::arrangements::{Arrangements, CountVectors};
use bela_combinatorics::iterables::sequences::{Bell, Necklaces, OrientedForest};

use super::{
    Index, Stream, as_i64, boxed, counts, generator, int_arg, int_list, int_tuple, nothing, once,
    ordered, pick, rebuild, runs_of, stream, unhashable,
};
use crate::bind::Args;
use crate::context::readers::{exact_int, index_error, int_val, list, usize_of, value_error};
use crate::context::{Ctx, Items};
use crate::error::Result;
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::value::Value;

/// The items of a dict argument (`isinstance(m, dict)`).
fn mapping(ctx: &Ctx<'_>, m: &Value) -> Result<Option<Vec<(Value, Value)>>> {
    if !matches!(m, Value::Dict(_) | Value::Foreign(_)) {
        return Ok(None);
    }
    Ok(match ctx.items(m)? {
        Some(Items::Mapping(kv)) => Some(kv),
        _ => None,
    })
}

/// `[[k, m[k]] for k in ordered(m)]` of a dict of counts.
fn dict_groups(ctx: &Ctx<'_>, kv: Vec<(Value, Value)>) -> Result<Vec<(Value, i64)>> {
    let mut index = Index::default();
    let mut n = Vec::with_capacity(kv.len());
    for (k, v) in &kv {
        index.add(ctx, k)?;
        n.push(int_arg(ctx, v)?);
    }
    let keys = ordered(ctx, kv.into_iter().map(|p| p.0).collect())?;
    let mut out = Vec::with_capacity(keys.len());
    for k in keys {
        let i = index.find(ctx, &k)?.expect("a key of the dict");
        out.push((k, n[i]));
    }
    Ok(out)
}

/// `group(list(ordered(m)), multiple=False)`.
fn sorted_groups(ctx: &Ctx<'_>, items: Vec<Value>) -> Result<Vec<(Value, i64)>> {
    Ok(runs_of(ctx, &ordered(ctx, items)?)?
        .into_iter()
        .map(|(k, n)| (k, n as i64))
        .collect())
}

/// SymPy's `counts cannot be negative` check of a dict of counts.
fn check_counts(ctx: &Ctx<'_>, kv: &[(Value, Value)]) -> Result<()> {
    for (_, v) in kv {
        if as_i64(ctx, v)? < 0 {
            return Err(value_error("counts cannot be negative"));
        }
    }
    Ok(())
}

/// The groups `g` given explicitly: `[k, v]` pairs.
fn explicit_groups(ctx: &Ctx<'_>, g: &Value) -> Result<Vec<(Value, i64)>> {
    list(ctx, g)?
        .iter()
        .map(|p| {
            let p = list(ctx, p)?;
            if p.len() < 2 {
                return Err(index_error("list index out of range"));
            }
            Ok((p[0].clone(), int_arg(ctx, &p[1])?))
        })
        .collect()
}

/// The permutations of `size` items of the groups, as lists, in
/// lexicographic order of the groups.
fn permutations(groups: Vec<(Value, i64)>, size: Option<i64>) -> Stream {
    let live: Vec<(Value, usize)> = groups
        .into_iter()
        .filter(|(_, v)| *v > 0)
        .map(|(k, v)| (k, v as usize))
        .collect();
    let total: usize = live.iter().map(|(_, v)| v).sum();
    if live.is_empty() || size.is_some_and(|s| s > total as i64 || s < 1) {
        return if (live.is_empty() && size.is_none()) || size == Some(0) {
            once(Value::List(vec![]))
        } else {
            nothing()
        };
    }
    let size = size.map_or(total, |s| s as usize);
    let (keys, cnts): (Vec<Value>, Vec<usize>) = live.into_iter().unzip();
    stream(Arrangements::new(cnts, size).map(move |p| Value::List(pick(&keys, p))))
}

pub static MULTISET_PERMUTATIONS: Op = Op::function(
    "multiset_permutations",
    "sympy.utilities.iterables.multiset_permutations",
    &[
        pos("m", Ty::Any),
        opt("size", Ty::Any, Lit::None),
        opt("g", Ty::Any, Lit::None),
    ],
    Ty::Any,
    |_, a| {
        let (m, size, g) = (a.value(0), a.value(1), a.value(2));
        Ok(generator(move |ctx| {
            let groups = if !g.is_none() {
                explicit_groups(ctx, &g)?
            } else if let Some(kv) = mapping(ctx, &m)? {
                check_counts(ctx, &kv)?;
                dict_groups(ctx, kv)?
            } else {
                sorted_groups(ctx, list(ctx, &m)?)?
            };
            let size = if size.is_none() {
                None
            } else {
                Some(int_arg(ctx, &size)?)
            };
            Ok(permutations(groups, size))
        }))
    },
);

pub static MULTISET_COMBINATIONS: Op = Op::function(
    "multiset_combinations",
    "sympy.utilities.iterables.multiset_combinations",
    &[
        pos("m", Ty::Any),
        pos("n", Ty::Any),
        opt("g", Ty::Any, Lit::None),
    ],
    Ty::Any,
    |_, a| {
        let (m, n, g) = (a.value(0), a.value(1), a.value(2));
        Ok(generator(move |ctx| {
            let n = int_arg(ctx, &n)?;
            let (groups, total) = if !g.is_none() {
                let groups = explicit_groups(ctx, &g)?;
                let total: i64 = groups.iter().map(|(_, v)| v).sum();
                (groups, total)
            } else if let Some(kv) = mapping(ctx, &m)? {
                check_counts(ctx, &kv)?;
                let mut total = 0;
                for (_, v) in &kv {
                    total += int_arg(ctx, v)?;
                }
                if n > total {
                    return Ok(nothing());
                }
                (dict_groups(ctx, kv)?, total)
            } else {
                let items = list(ctx, &m)?;
                let total = items.len() as i64;
                if n > total {
                    return Ok(nothing());
                }
                // `multiset(m)` by hash, or by sorted runs when an item
                // cannot be hashed.
                let groups = match counts(ctx, &items) {
                    Ok(c) => {
                        let kv = c
                            .into_iter()
                            .map(|(k, v)| (k, Value::int(v as i64)))
                            .collect();
                        dict_groups(ctx, kv)?
                    }
                    Err(e) if unhashable(ctx, &e) => sorted_groups(ctx, items)?,
                    Err(e) => return Err(e),
                };
                (groups, total)
            };
            if n > total || n == 0 {
                return Ok(once(Value::List(vec![])));
            }
            if n < 0 {
                // Each group with `v >= n` yields `[k]*n`, an empty list;
                // the inner `range(min(n, v), 0, -1)` is then empty.
                let k = groups.iter().filter(|(_, v)| *v >= n).count();
                return Ok(stream(vec![Value::List(vec![]); k].into_iter()));
            }
            let (keys, cnts): (Vec<Value>, Vec<usize>) = groups
                .into_iter()
                .map(|(k, v)| (k, v.max(0) as usize))
                .unzip();
            Ok(stream(CountVectors::new(cnts, n.max(0) as usize).map(
                move |c| {
                    let mut out = vec![];
                    for (k, &n) in keys.iter().zip(&c) {
                        out.extend(std::iter::repeat_n(k.clone(), n));
                    }
                    Value::List(out)
                },
            )))
        }))
    },
);

/// `i * sign` for a sign of 1 or -1.
fn times(ctx: &Ctx<'_>, i: &Value, sign: i64) -> Result<Value> {
    match i {
        Value::Int(_) | Value::Bool(_) => Ok(int_val(exact_int(i).expect("an int") * sign)),
        Value::Float(f) => Ok(Value::Float(f * sign as f64)),
        _ => ctx.host.mul(ctx.core, i, &Value::int(sign)),
    }
}

/// The lists of `permute_signs(t)` before `type(t)(...)`.
type Variants = Box<dyn FnMut(&Ctx<'_>) -> Result<Option<Vec<Value>>> + Send>;

fn variants(f: impl FnMut(&Ctx<'_>) -> Result<Option<Vec<Value>>> + Send + 'static) -> Variants {
    Box::new(f)
}

fn sign_variants(ctx: &Ctx<'_>, t: &Value) -> Result<Variants> {
    let items = list(ctx, t)?;
    // `len(t) - t.count(0)`.
    let mut z = 0usize;
    for x in &items {
        if !ctx.host.eq(x, &Value::int(0))? {
            z += 1;
        }
    }
    let total: u128 = 1u128 << z.min(127);
    let mut c: u128 = 0;
    Ok(variants(move |ctx| {
        if c >= total {
            return Ok(None);
        }
        // `product(*[(1, -1)] * z)`: the last sign varies fastest;
        // `signs.pop()` gives the first nonzero item the last sign.
        let mut signs: Vec<i64> = (0..z)
            .map(|j| if (c >> (z - 1 - j)) & 1 == 0 { 1 } else { -1 })
            .collect();
        c += 1;
        let mut out = Vec::with_capacity(items.len());
        for i in &items {
            if ctx.truthy(i)? {
                let s = signs
                    .pop()
                    .ok_or_else(|| index_error("pop from empty list"))?;
                out.push(times(ctx, i, s)?);
            } else {
                out.push(i.clone());
            }
        }
        Ok(Some(out))
    }))
}

pub static PERMUTE_SIGNS: Op = Op::function(
    "permute_signs",
    "sympy.utilities.iterables.permute_signs",
    &[pos("t", Ty::Any)],
    Ty::Any,
    |_, a| {
        let t = a.value(0);
        Ok(generator(move |ctx| {
            let mut next = sign_variants(ctx, &t)?;
            Ok(boxed(move |ctx| match next(ctx)? {
                Some(out) => Ok(Some(rebuild(ctx, &t, out)?)),
                None => Ok(None),
            }))
        }))
    },
);

pub static SIGNED_PERMUTATIONS: Op = Op::function(
    "signed_permutations",
    "sympy.utilities.iterables.signed_permutations",
    &[pos("t", Ty::Any)],
    Ty::Any,
    |_, a| {
        let t = a.value(0);
        Ok(generator(move |ctx| {
            let mut perms = permutations(sorted_groups(ctx, list(ctx, &t)?)?, None);
            let mut signs: Option<Variants> = None;
            Ok(boxed(move |ctx| {
                loop {
                    if let Some(next) = &mut signs {
                        if let Some(out) = next(ctx)? {
                            return Ok(Some(rebuild(ctx, &t, out)?));
                        }
                    }
                    let Some(p) = perms(ctx)? else {
                        return Ok(None);
                    };
                    signs = Some(sign_variants(ctx, &p)?);
                }
            }))
        }))
    },
);

pub static GENERATE_BELL: Op = Op::function(
    "generate_bell",
    "sympy.utilities.iterables.generate_bell",
    &[pos("n", Ty::Any)],
    Ty::Any,
    |_, a| {
        let n = a.value(0);
        Ok(generator(move |ctx| {
            let n = as_i64(ctx, &n)?;
            if n < 1 {
                return Err(value_error("n must be a positive integer"));
            }
            Ok(stream(Bell::new(n as usize).map(|p| int_tuple(&p))))
        }))
    },
);

pub static GENERATE_INVOLUTIONS: Op = Op::function(
    "generate_involutions",
    "sympy.utilities.iterables.generate_involutions",
    &[pos("n", Ty::Any)],
    Ty::Any,
    |_, a| {
        let n = a.value(0);
        Ok(generator(move |ctx| {
            let n = int_arg(ctx, &n)?.max(0) as usize;
            Ok(stream(
                Arrangements::new(vec![1; n], n)
                    .filter(|p| p.iter().enumerate().all(|(i, &pi)| p[pi] == i))
                    .map(|p| Value::Tuple(p.into_iter().map(|i| Value::int(i as i64)).collect())),
            ))
        }))
    },
);

/// SymPy's `necklaces(n, k, free)`.
fn necklaces(a: &Args, free: Option<bool>) -> Value {
    let (n, k) = (a.value(0), a.value(1));
    let free_arg = if free.is_none() {
        a.value(2)
    } else {
        Value::None
    };
    generator(move |ctx| {
        let free = match free {
            Some(f) => f,
            None => ctx.truthy(&free_arg)?,
        };
        let (n, k) = (usize_of(ctx, &n)?, int_arg(ctx, &k)?);
        Ok(stream(Necklaces::new(n, k, free).map(|x| int_tuple(&x))))
    })
}

pub static NECKLACES: Op = Op::function(
    "necklaces",
    "sympy.utilities.iterables.necklaces",
    &[
        pos("n", Ty::Any),
        pos("k", Ty::Any),
        opt("free", Ty::Any, Lit::Bool(false)),
    ],
    Ty::Any,
    |_, a| Ok(necklaces(a, None)),
);

pub static BRACELETS: Op = Op::function(
    "bracelets",
    "sympy.utilities.iterables.bracelets",
    &[pos("n", Ty::Any), pos("k", Ty::Any)],
    Ty::Any,
    |_, a| Ok(necklaces(a, Some(true))),
);

pub static GENERATE_ORIENTED_FOREST: Op = Op::function(
    "generate_oriented_forest",
    "sympy.utilities.iterables.generate_oriented_forest",
    &[pos("n", Ty::Any)],
    Ty::Any,
    |_, a| {
        let n = a.value(0);
        Ok(generator(move |ctx| {
            let n = usize_of(ctx, &n)?;
            Ok(stream(OrientedForest::new(n).map(|x| int_list(&x))))
        }))
    },
);
