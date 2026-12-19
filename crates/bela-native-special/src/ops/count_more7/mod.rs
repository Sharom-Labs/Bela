//! Multiset derangements; restore the previously speed-discarded engine dispatcher.
use crate::{
    Args, Ctx, Op, Result, Value,
    context::Items,
    op::{Lit, Ty, kwonly, opt},
};
use num_traits::ToPrimitive;
use bela_core::{Error, comb_count as cc};

fn is_integer(c: &Ctx<'_>, value: &Value) -> Result<bool> {
    Ok(matches!(value, Value::Int(_) | Value::Bool(_))
        || c.host.instance_of(value, &Value::Class("int".into()))?)
}
fn integer(c: &Ctx<'_>, value: &Value) -> Result<u64> {
    if !is_integer(c, value)? {
        return Err(Error::Type("expecting integer values".into()).into());
    }
    let n = c.host.int(value)?.to_big();
    if n.sign() == num_bigint::Sign::Minus {
        return Err(Error::InvalidArgument("value must not be negative".into()).into());
    }
    n.to_u64().ok_or_else(|| {
        Error::Overflow("Python int too large to convert to C unsigned long long".into()).into()
    })
}
fn sequence(c: &Ctx<'_>, value: &Value) -> Result<Vec<Value>> {
    let iterator = c.host.iterator(value)?;
    let mut items = Vec::new();
    while let Some(value) = c.host.next_object(&iterator)? {
        items.push(value);
    }
    Ok(items)
}
fn multiset(c: &Ctx<'_>, values: Vec<Value>) -> Result<Vec<u64>> {
    let mut groups: Vec<(Value, i64, u64)> = Vec::new();
    for value in values {
        let hash = c.host.hash_value(&value)?;
        let mut found = false;
        for (key, old_hash, count) in &mut groups {
            if hash == *old_hash && (c.host.same_object(key, &value) || c.host.eq(key, &value)?) {
                *count += 1;
                found = true;
                break;
            }
        }
        if !found {
            groups.push((value, hash, 1));
        }
    }
    Ok(groups.into_iter().map(|(_, _, count)| count).collect())
}
fn nd(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (i, n, m) = (a.value(0), a.value(2), a.value(3));
    if [&i, &n, &m].iter().filter(|v| !v.is_none()).count() != 1 {
        return Err(Error::InvalidArgument("enter only 1 of i, n, or m".into()).into());
    }
    let answer = |n: num_bigint::BigInt| Ok(Value::Expr(c.core.integer(n)));
    if !n.is_none() {
        if matches!(n, Value::Bool(true))
            || (c.host.instance_of(&n, &Value::Class("bool".into()))? && c.truthy(&n)?)
        {
            return Ok(Value::Expr(c.core.func_unevaluated(
                bela_core::Func::Subfactorial,
                &[c.core.boolean(true)],
            )?));
        }
        let n = integer(c, &n)?;
        return answer(if n == 0 {
            0.into()
        } else {
            cc::subfactorial(n)
        });
    }
    let mut multiplicities = Vec::new();
    if !i.is_none() {
        if is_integer(c, &i)? {
            return Err(Error::Type("items must be a list or dictionary".into()).into());
        }
        if !c.truthy(&i)? {
            return answer(0.into());
        }
        if let Value::Str(text) = &i {
            let mut counts = std::collections::HashMap::<char, u64>::new();
            for ch in text.chars() {
                *counts.entry(ch).or_default() += 1;
            }
            multiplicities.extend(counts.into_values());
        } else if c
            .host
            .same_object(&c.host.class_of(&i)?, &Value::Class("dict".into()))
        {
            let Some(Items::Mapping(pairs)) = c.items(&i)? else {
                unreachable!()
            };
            for (_, value) in pairs {
                let n = integer(c, &value)?;
                if n != 0 {
                    multiplicities.push(n);
                }
            }
        } else {
            multiplicities = multiset(c, sequence(c, &i)?)?;
        }
    } else if matches!(m, Value::Dict(_)) || c.host.instance_of(&m, &Value::Class("dict".into()))? {
        let Some(Items::Mapping(pairs)) = c.items(&m)? else {
            unreachable!()
        };
        for (key, value) in pairs {
            let (key, count) = (integer(c, &key)?, integer(c, &value)?);
            if key != 0 && count != 0 {
                multiplicities.extend(std::iter::repeat_n(
                    key,
                    usize::try_from(count).map_err(|_| {
                        Error::Overflow("Python int too large to convert to C ssize_t".into())
                    })?,
                ));
            }
        }
    } else {
        if !matches!(
            m,
            Value::Str(_)
                | Value::List(_)
                | Value::Tuple(_)
                | Value::Set(_)
                | Value::FrozenSet(_)
                | Value::Iter(_)
        ) && !c.host.has_attr(&m, "__iter__")
        {
            return Err(Error::Type("expecting iterable".into()).into());
        }
        for value in sequence(c, &m)? {
            let n = integer(c, &value)?;
            if n != 0 {
                multiplicities.push(n);
            }
        }
    }
    if multiplicities.is_empty() {
        return answer(0.into());
    }
    let mut counts: Vec<(u64, u64)> = Vec::new();
    for n in multiplicities {
        if let Some((_, count)) = counts.iter_mut().find(|(key, _)| *key == n) {
            *count += 1;
        } else {
            counts.push((n, 1));
        }
    }
    let total: u128 = counts
        .iter()
        .map(|(k, v)| u128::from(*k) * u128::from(*v))
        .sum();
    let big = counts.iter().map(|(k, _)| *k).max().unwrap();
    let keys: u64 = counts.iter().map(|(_, v)| *v).sum();
    if big == 1 {
        return answer(cc::subfactorial(keys));
    }
    if u128::from(big) * 2 > total {
        return answer(0.into());
    }
    if u128::from(big) * 2 == total {
        if keys == 2 && counts.len() == 1 {
            return answer(1.into());
        }
        if keys - 1 == big {
            return Ok(Value::Expr(c.core.func(
                bela_core::Func::Factorial,
                &[c.core.integer(num_bigint::BigInt::from(big))],
            )?));
        }
    }
    if !(total < 9 && a.value(1).is_none()) {
        let _ = c.truthy(&a.value(1))?;
    }
    answer(cc::derangements(&counts))
}
pub static ND: Op = Op::function(
    "nD",
    "sympy.functions.combinatorial.numbers.nD",
    &[
        opt("i", Ty::Any, Lit::None),
        opt("brute", Ty::Any, Lit::None),
        kwonly("n", Ty::Any, Lit::None),
        kwonly("m", Ty::Any, Lit::None),
    ],
    Ty::Basic,
    nd,
)
.borrow_objects();
