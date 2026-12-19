//! Public counting protocols over the existing exact integer kernels.
use crate::object::{attr, copy, iter};
use crate::op::{Lit, Ty, opt, pos};
use crate::{Args, Ctx, Op, Result, Value};
use num_bigint::BigInt;
use num_traits::{One, ToPrimitive, Zero};
use bela_core::{Error, Func, comb_count as cc};

pub static NC: Op = Op::function(
    "nC",
    "sympy.functions.combinatorial.numbers.nC",
    &[
        pos("n", Ty::Any),
        opt("k", Ty::Any, Lit::None),
        opt("replacement", Ty::Any, Lit::Bool(false)),
    ],
    Ty::Any,
    nc,
)
.borrow_objects();
pub static NP: Op = Op::function(
    "nP",
    "sympy.functions.combinatorial.numbers.nP",
    &[
        pos("n", Ty::Any),
        opt("k", Ty::Any, Lit::None),
        opt("replacement", Ty::Any, Lit::Bool(false)),
    ],
    Ty::Any,
    np,
)
.borrow_objects();
pub static NT: Op = Op::function(
    "nT",
    "sympy.functions.combinatorial.numbers.nT",
    &[pos("n", Ty::Any), opt("k", Ty::Any, Lit::None)],
    Ty::Any,
    nt,
)
.borrow_objects();

fn none(c: &Ctx<'_>, v: &Value) -> bool {
    v.is_none() || c.host.same_object(v, &Value::None)
}
fn builtin_int(c: &Ctx<'_>, v: &Value, allow_bool: bool) -> Result<bool> {
    if !allow_bool
        && c.host
            .instance_of(v, &Value::Class("builtins.bool".into()))?
    {
        return Ok(false);
    }
    c.host.instance_of(v, &Value::Class("builtins.int".into()))
}
fn big(c: &Ctx<'_>, v: &Value) -> Result<BigInt> {
    Ok(c.host.index_integer(v)?.to_big())
}
fn symbolic(c: &Ctx<'_>, n: BigInt) -> Value {
    Value::Expr(c.core.integer(n))
}
fn plain(n: BigInt) -> Value {
    Value::Int(bela_core::Integer::from_big(n))
}
fn machine(c: &Ctx<'_>, v: &Value) -> Result<i64> {
    c.index(v, "k")
}
fn uint(n: &BigInt) -> Result<u64> {
    n.to_u64().ok_or_else(|| {
        Error::Overflow("Python int too large to convert to C unsigned long long".into()).into()
    })
}
struct Histogram {
    counts: Vec<BigInt>,
    total: BigInt,
}
impl Histogram {
    fn new(counts: Vec<BigInt>) -> Self {
        let total = counts.iter().sum();
        Self { counts, total }
    }
    fn machine(&self) -> Result<Vec<u64>> {
        self.counts.iter().map(uint).collect()
    }
}
fn is_histogram(c: &Ctx<'_>, v: &Value) -> bool {
    c.host.type_name(v) == "_MultisetHistogram"
}

/// Group by Python hash/equality, not by printed text or expression ordering.
fn groups(c: &Ctx<'_>, n: &Value) -> Result<Vec<BigInt>> {
    let mut groups: Vec<(Value, i64, BigInt)> = vec![];
    for value in iter::items(c, n)? {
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
            groups.push((value, hash, BigInt::one()));
        }
    }
    Ok(groups.into_iter().map(|(_, _, n)| n).collect())
}
fn histogram(c: &Ctx<'_>, n: &Value, recognize_histogram: bool) -> Result<Histogram> {
    if recognize_histogram && is_histogram(c, n) {
        let mut values = iter::items(c, n)?;
        values.truncate(values.len().saturating_sub(2));
        return Ok(Histogram::new(
            values.iter().map(|v| big(c, v)).collect::<Result<_>>()?,
        ));
    }
    if c.host
        .instance_of(n, &Value::Class("builtins.dict".into()))?
    {
        let values = attr::call(c, n, "values", vec![])?;
        let mut counts = vec![];
        for v in iter::items(c, &values)? {
            if !builtin_int(c, &v, true)? {
                return Err(Error::InvalidArgument(String::new()).into());
            }
            let count = big(c, &v)?;
            if count < BigInt::zero() {
                return Err(Error::InvalidArgument(String::new()).into());
            }
            if !count.is_zero() {
                counts.push(count);
            }
        }
        return Ok(Histogram::new(counts));
    }
    Ok(Histogram::new(groups(c, n)?))
}
fn binomial(c: &Ctx<'_>, n: &BigInt, k: &Value, replacement: bool) -> Result<Value> {
    let k = c.sympify_expr(k)?;
    let n = c.core.integer(n.clone());
    let top = if replacement {
        c.core.sub(&c.core.add([n, k.clone()])?, &c.core.one())?
    } else {
        n
    };
    Ok(Value::Expr(c.core.func(Func::Binomial, &[top, k])?))
}
fn nc_integer(c: &Ctx<'_>, n: &BigInt, k: &Value, replacement: bool) -> Result<Value> {
    if none(c, &k) {
        if replacement {
            let mut result = c.core.zero();
            for i in 0..=n.to_i64().unwrap_or(-1) {
                let v = binomial(c, n, &Value::int(i), true)?;
                result = c.core.add([result, c.sympify_expr(&v)?])?;
            }
            return Ok(Value::Expr(result));
        }
        if n < &BigInt::zero() {
            return Ok(Value::Float(
                2f64.powf(n.to_f64().unwrap_or(f64::NEG_INFINITY)),
            ));
        }
        let exponent = n
            .to_usize()
            .ok_or_else(|| Error::Overflow("too many digits in integer".into()))?;
        return Ok(plain(BigInt::one() << exponent));
    }
    if c.truthy(&c.host.rich_compare("<", k, &Value::int(0))?)? {
        return Err(Error::InvalidArgument("k cannot be negative".into()).into());
    }
    binomial(c, n, k, replacement)
}
fn nc_hist(c: &Ctx<'_>, h: &Histogram, k: &Value, replacement: bool) -> Result<Value> {
    if none(c, &k) {
        if !replacement {
            return Ok(plain(h.counts.iter().map(|v| v + 1).product()));
        }
        let mut result = c.core.zero();
        for i in 0..=h.total.to_i64().unwrap_or(-1) {
            let v = nc_hist(c, h, &Value::int(i), true)?;
            result = c.core.add([result, c.sympify_expr(&v)?])?;
        }
        return Ok(Value::Expr(result));
    }
    if replacement {
        return nc_integer(c, &BigInt::from(h.counts.len()), k, true);
    }
    if c.host.eq(k, &Value::int(1))? || c.host.eq(k, &plain(&h.total - 1))? {
        return Ok(Value::int(h.counts.len() as i64));
    }
    if c.host.eq(k, &Value::int(0))? || c.host.eq(k, &plain(h.total.clone()))? {
        return Ok(Value::int(1));
    }
    let coefficients = cc::aop_product(&h.machine()?);
    let hash = c.host.hash_value(k)?;
    for (i, count) in coefficients.into_iter().enumerate() {
        let key = Value::Int(bela_core::Integer::from_big(BigInt::from(i)));
        if hash == c.host.hash_value(&key)? && c.host.eq(&key, k)? {
            return Ok(plain(count));
        }
    }
    Ok(Value::int(0))
}
fn nc(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let n = copy::adopt_snapshot(c, a.value(0))?;
    let k = a.value(1);
    let replacement = a.truthy(c, 2)?;
    if builtin_int(c, &n, false)? {
        return nc_integer(c, &big(c, &n)?, &k, replacement);
    }
    nc_hist(c, &histogram(c, &n, true)?, &k, replacement)
}
fn np(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let n = copy::adopt_snapshot(c, a.value(0))?;
    let k = a.value(1);
    if let Some(message) = cc::permutation_length_error((!none(c, &k)).then_some(&k), |v, z| {
        c.truthy(&c.host.rich_compare("<", v, &Value::int(z))?)
    })? {
        return Err(Error::InvalidArgument(message.into()).into());
    }
    let integer = if c
        .host
        .instance_of(&n, &Value::Class("builtins.bool".into()))?
    {
        None
    } else {
        match big(c, &n) {
            Ok(n) => Some(n),
            Err(e) if c.host.is_type_error(&e) || c.host.is_value_error(&e) => None,
            Err(e) => return Err(e),
        }
    };
    // Resolve the multiset before extracting k, as the source does.
    let h = if integer.is_none() {
        Some(histogram(c, &n, false)?)
    } else {
        None
    };
    let k = if none(c, &k) {
        None
    } else {
        Some(machine(c, &k)?)
    };
    let replacement = a.truthy(c, 2)?;
    let value = match integer {
        Some(n) => cc::permutations_of_distinct(&n, k, replacement),
        None => cc::permutations_of_multiset(&h.unwrap().machine()?, k, replacement),
    };
    value.map(|n| symbolic(c, n)).ok_or_else(|| {
        Error::Type("Argument of Integer should be of numeric type, got zoo.".into()).into()
    })
}
fn nt_integer(c: &Ctx<'_>, n: &BigInt, k: &Value) -> Result<Value> {
    if !none(c, &k) && !builtin_int(c, k, false)? {
        // Recursive nT(len(sequence), k) re-enters the public int check.
        return histogram(c, &plain(n.clone()), false).map(|_| Value::None);
    }
    if none(c, &k) {
        return Ok(symbolic(
            c,
            if n < &BigInt::zero() {
                BigInt::zero()
            } else {
                cc::partition(uint(n)?)
            },
        ));
    }
    let n = n
        .to_i64()
        .ok_or_else(|| Error::Overflow("Python int too large to convert to C long".into()))?;
    Ok(symbolic(c, cc::partitions_into(n, machine(c, k)?)))
}
fn nt(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let n = copy::adopt_snapshot(c, a.value(0))?;
    let k = a.value(1);
    if builtin_int(c, &n, false)? && (none(c, &k) || builtin_int(c, &k, false)?) {
        return nt_integer(c, &big(c, &n)?, &k);
    }
    let h = if is_histogram(c, &n) {
        histogram(c, &n, true)?
    } else {
        // Retain the source's two-pass iterable/len protocol, including
        // consumed iterators and dictionary keys (not dictionary counts).
        let first = groups(c, &n);
        match first {
            Ok(counts) => match c.host.len_object(&n) {
                Ok(length) if counts.len() <= 1 => return nt_integer(c, &BigInt::from(length), &k),
                Ok(length) if counts.len() == length => Histogram::new(vec![BigInt::one(); length]),
                Ok(_) => histogram(c, &n, false)?,
                Err(e) if c.host.is_type_error(&e) => histogram(c, &n, false)?,
                Err(e) => return Err(e),
            },
            Err(e) if c.host.is_type_error(&e) => histogram(c, &n, false)?,
            Err(e) => return Err(e),
        }
    };
    if none(c, &k) && h.total == BigInt::one() {
        return Ok(Value::int(1));
    }
    if !none(c, &k) && (c.host.eq(&k, &Value::int(1))? || c.host.eq(&k, &plain(h.total.clone()))?) {
        return Ok(Value::int(1));
    }
    if (!none(c, &k) && c.host.eq(&k, &Value::int(2))?)
        || (none(c, &k) && h.total == BigInt::from(2))
    {
        // The source uses coefficients/complement pairs here, not general
        // multiset-partition enumeration (which can be exponentially larger).
        let coefficients = cc::aop_product(&h.machine()?);
        let total = coefficients.len() - 1;
        let middle = total / 2;
        let mut answer: BigInt = coefficients.iter().take(middle + 1).skip(1).sum();
        if total % 2 == 0 {
            answer -= &coefficients[middle] / 2;
        }
        if none(c, &k) {
            answer += 1;
        }
        return Ok(plain(answer));
    }
    // The existing multiset kernel also handles the k=2 complement pairing,
    // the all-distinct Bell/Stirling cases, and the empty multiset.
    let length = if none(c, &k) {
        None
    } else {
        let kb = big(c, &k)?;
        if kb < BigInt::zero() {
            if h.total == BigInt::from(h.counts.len()) {
                // Preserve the existing public Stirling kernel's domain.
                return Ok(symbolic(c, BigInt::zero()));
            }
            return Err(Error::Overflow("can't convert negative int to unsigned".into()).into());
        }
        Some(uint(&kb)?)
    };
    let answer = cc::multiset_partitions(&h.machine()?, length);
    if h.total == BigInt::from(h.counts.len()) {
        Ok(symbolic(c, answer))
    } else {
        Ok(plain(answer))
    }
}
crate::register_ops! { NC, NP, NT, }
