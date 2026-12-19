//! `sympy.combinatorics.subsets.Subset`: the orderings of the subsets of a
//! superset. A subset is the host's object holding two sequences; the
//! kernels work on the positions of its elements in the superset.

use num_bigint::BigInt;
use bela_combinatorics::{graycode as gc, subsets as ss};

use super::classes::{base_class, class_named};
use super::support::*;
use crate::context::Ctx;
use crate::error::Result;
use crate::op::{Op, Ty, pos};
use crate::value::Value;

macro_rules! method {
    ($id:ident, $name:literal, [$($p:expr),* $(,)?], $k:expr) => {
        pub static $id: Op = Op::method(
            concat!("Subset.", $name),
            concat!("sympy.combinatorics.subsets.Subset.", $name),
            "Subset",
            &[pos("self", Ty::Any), $($p),*],
            Ty::Any,
            $k,
        );
    };
}

macro_rules! classmethod {
    ($id:ident, $name:literal, [$($p:expr),* $(,)?], $k:expr) => {
        pub static $id: Op = Op::method(
            concat!("Subset.", $name),
            concat!("sympy.combinatorics.subsets.Subset.", $name),
            "Subset",
            &[pos("self", Ty::Any), $($p),*],
            Ty::Any,
            $k,
        )
        .classmethod();
    };
}

/// `Subset.subset_indices`: the superset position of each subset element
/// (`[]` when some element is missing or the subset is empty).
fn indices(ctx: &Ctx<'_>, subset: &[Value], superset: &[Value]) -> Result<Vec<usize>> {
    let mut distinct: Vec<&Value> = Vec::new();
    let mut slot = Vec::with_capacity(subset.len());
    for b in subset {
        let mut at = None;
        for (j, d) in distinct.iter().enumerate() {
            if ctx.host.eq(b, d)? {
                at = Some(j);
                break;
            }
        }
        slot.push(at.unwrap_or_else(|| {
            distinct.push(b);
            distinct.len() - 1
        }));
    }
    let mut found: Vec<Option<usize>> = vec![None; distinct.len()];
    let mut left = distinct.len();
    for (i, a) in superset.iter().enumerate() {
        if left == 0 {
            break;
        }
        for (j, d) in distinct.iter().enumerate() {
            if found[j].is_none() && ctx.host.eq(a, d)? {
                found[j] = Some(i);
                left -= 1;
                break;
            }
        }
    }
    if left != 0 || distinct.is_empty() {
        return Ok(Vec::new());
    }
    Ok(slot.into_iter().map(|j| found[j].unwrap()).collect())
}

/// The two sequences of a `Subset` receiver.
fn parts(ctx: &Ctx<'_>, this: &Value) -> Result<(Vec<Value>, Vec<Value>)> {
    Ok((
        items(ctx, &ctx.host.get_attr(this, "subset")?)?,
        items(ctx, &ctx.host.get_attr(this, "superset")?)?,
    ))
}

/// `Subset(elements at idx, superset)` of the class `cls`.
fn subset(ctx: &Ctx<'_>, cls: &Value, superset: &[Value], idx: &[usize]) -> Result<Value> {
    let chosen = idx.iter().map(|&i| superset[i].clone()).collect();
    super::objects::call_class(
        ctx,
        cls,
        vec![Value::List(chosen), Value::List(superset.to_vec())],
    )
}

fn from_bits(ctx: &Ctx<'_>, cls: &Value, superset: &[Value], bits: &str) -> Result<Value> {
    if bits.chars().count() != superset.len() {
        return Err(value_error("The sizes of the lists are not equal"));
    }
    subset(ctx, cls, superset, &ss::from_bitlist(bits))
}

fn gray_rank(bits: &str) -> Result<BigInt> {
    if bits.is_empty() {
        return Err(value_error(
            "Gray code dimension must be a positive integer, not 0",
        ));
    }
    gc::rank(bits).map_err(cerr)
}

fn iterate_binary(ctx: &Ctx<'_>, this: &Value, k: &BigInt) -> Result<Value> {
    let (sub, sup) = parts(ctx, this)?;
    let idx = indices(ctx, &sub, &sup)?;
    if sup.is_empty() {
        return Err(value_error("invalid literal for int() with base 2: ''"));
    }
    let next = ss::iterate_binary(&idx, sup.len(), k);
    subset(ctx, &class_named(ctx, this, "Subset")?, &sup, &next)
}

fn iterate_graycode(ctx: &Ctx<'_>, this: &Value, k: &BigInt) -> Result<Value> {
    let (sub, sup) = parts(ctx, this)?;
    let n = sup.len();
    let bits = ss::bitlist(&indices(ctx, &sub, &sup)?, n);
    let card = BigInt::from(1) << n;
    let r = gray_rank(&bits)? + k;
    let r = ((r % &card) + &card) % &card;
    from_bits(
        ctx,
        &class_named(ctx, this, "Subset")?,
        &sup,
        &gc::unrank(n, &r),
    )
}

fn lexicographic(
    ctx: &Ctx<'_>,
    this: &Value,
    step: fn(&[usize], usize) -> Vec<usize>,
) -> Result<Value> {
    let (sub, sup) = parts(ctx, this)?;
    let idx = indices(ctx, &sub, &sup)?;
    subset(
        ctx,
        &class_named(ctx, this, "Subset")?,
        &sup,
        &step(&idx, sup.len()),
    )
}

method!(
    ITERATE_BINARY,
    "iterate_binary",
    [pos("k", Ty::Any)],
    |ctx, a| iterate_binary(ctx, &a.value(0), &py_int(ctx, &a.value(1))?)
);
method!(NEXT_BINARY, "next_binary", [], |ctx, a| iterate_binary(
    ctx,
    &a.value(0),
    &BigInt::from(1)
));
method!(PREV_BINARY, "prev_binary", [], |ctx, a| iterate_binary(
    ctx,
    &a.value(0),
    &BigInt::from(-1)
));
method!(NEXT_LEXICOGRAPHIC, "next_lexicographic", [], |ctx, a| {
    lexicographic(ctx, &a.value(0), ss::next_lexicographic)
});
method!(PREV_LEXICOGRAPHIC, "prev_lexicographic", [], |ctx, a| {
    lexicographic(ctx, &a.value(0), ss::prev_lexicographic)
});
method!(
    ITERATE_GRAYCODE,
    "iterate_graycode",
    [pos("k", Ty::Any)],
    |ctx, a| iterate_graycode(ctx, &a.value(0), &py_int(ctx, &a.value(1))?)
);
method!(NEXT_GRAY, "next_gray", [], |ctx, a| iterate_graycode(
    ctx,
    &a.value(0),
    &BigInt::from(1)
));
method!(PREV_GRAY, "prev_gray", [], |ctx, a| iterate_graycode(
    ctx,
    &a.value(0),
    &BigInt::from(-1)
));

classmethod!(
    SUBSET_FROM_BITLIST,
    "subset_from_bitlist",
    [pos("super_set", Ty::Any), pos("bitlist", Ty::Any)],
    |ctx, a| {
        // SymPy keeps the positions whose entry equals `'1'`.
        let sup = items(ctx, &a.value(1))?;
        let ones = super::functions::ones(ctx, &a.value(2))?;
        if ones.len() != sup.len() {
            return Err(value_error("The sizes of the lists are not equal"));
        }
        let idx: Vec<usize> = (0..sup.len()).filter(|&i| ones[i]).collect();
        subset(ctx, &base_class(ctx, &a.value(0), "Subset"), &sup, &idx)
    }
);

/// A subset argument: a `Subset`'s elements, or the sequence itself.
fn subset_arg(ctx: &Ctx<'_>, v: &Value) -> Result<Vec<Value>> {
    if ctx.host.type_name(v) == "Subset" {
        return items(ctx, &ctx.host.get_attr(v, "subset")?);
    }
    items(ctx, v)
}

classmethod!(
    BITLIST_FROM_SUBSET,
    "bitlist_from_subset",
    [pos("subset", Ty::Any), pos("superset", Ty::Any)],
    |ctx, a| {
        let sub = subset_arg(ctx, &a.value(1))?;
        let sup = items(ctx, &a.value(2))?;
        Ok(Value::str(&ss::bitlist(
            &indices(ctx, &sub, &sup)?,
            sup.len(),
        )))
    }
);

classmethod!(
    UNRANK_BINARY,
    "unrank_binary",
    [pos("rank", Ty::Any), pos("superset", Ty::Any)],
    |ctx, a| {
        let r = py_int(ctx, &a.value(1))?;
        let sup = items(ctx, &a.value(2))?;
        let n = sup.len();
        let s = if r.sign() == num_bigint::Sign::Minus {
            format!("b{}", (-r).to_str_radix(2))
        } else {
            gc::to_bin(&r, 0)
        };
        from_bits(
            ctx,
            &base_class(ctx, &a.value(0), "Subset"),
            &sup,
            &format!("{s:0>n$}"),
        )
    }
);

classmethod!(
    UNRANK_GRAY,
    "unrank_gray",
    [pos("rank", Ty::Any), pos("superset", Ty::Any)],
    |ctx, a| {
        let r = py_int(ctx, &a.value(1))?;
        let sup = items(ctx, &a.value(2))?;
        from_bits(
            ctx,
            &base_class(ctx, &a.value(0), "Subset"),
            &sup,
            &gc::unrank(sup.len(), &r),
        )
    }
);

classmethod!(
    SUBSET_INDICES,
    "subset_indices",
    [pos("subset", Ty::Any), pos("superset", Ty::Any)],
    |ctx, a| {
        let sub = items(ctx, &a.value(1))?;
        let sup = items(ctx, &a.value(2))?;
        Ok(ints(&indices(ctx, &sub, &sup)?))
    }
);
