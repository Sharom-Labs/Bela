//! `sympy.ntheory.generate.Sieve`'s methods over a owned Sieve payload
//! (SymPy's object: the tables change as SymPy's methods change them).
//! The generator methods run their bodies lazily at each `next()`, as
//! SymPy's, so the tables a caller observes between items are SymPy's.

use std::sync::{Arc, Mutex};

use num_bigint::BigInt;
use num_traits::ToPrimitive;
use bela_core::Error;
use bela_ntheory::generate::{MobiusRange, Sieve, TotientRange};

use super::generate::lazy;
use super::{as_int, ceiling_int, int_of, value_error};
use crate::bind::Args;
use crate::context::Ctx;
use crate::error::{NativeError, Result};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::sieve::{SieveValue, sieve_error};
use crate::value::Value;

pub fn type_error(m: String) -> NativeError {
    NativeError::Core(Error::Type(m))
}

/// The receiver's sieve (SymPy reads `self._list` first).
pub fn receiver(ctx: &Ctx<'_>, v: &Value) -> Result<Arc<SieveValue>> {
    crate::sieve::share(v).ok_or_else(|| NativeError::Core(Error::Attribute(format!(
        "'{}' object has no attribute '_list'", ctx.host.type_name(v)
    ))))
}

/// A Python `int` the tables can index (`i128`; beyond it SymPy's arrays
/// overflow long before).
pub fn small(n: &BigInt) -> Result<i128> {
    n.to_i128().ok_or_else(|| {
        NativeError::Core(Error::Overflow(
            "Python int too large to convert to C unsigned long".into(),
        ))
    })
}

/// SymPy's growth of the tables with a `sieve_interval` that is not an
/// `int`: its block list `[True] * block_size` refuses the object.
pub fn check_interval(ctx: &Ctx<'_>, s: &SieveValue, s_lock: &Sieve, n: i128) -> Result<()> {
    if s_lock.interval == 0 && s_lock.largest().is_some_and(|l| n > i128::from(l)) {
        let v = s.interval();
        return Err(type_error(format!(
            "can't multiply sequence by non-int of type '{}'",
            ctx.host.type_name(&v)
        )));
    }
    Ok(())
}

/// `self.extend(n)` with `n` an `int`.
pub fn extend(ctx: &Ctx<'_>, s: &SieveValue, n: i128) -> Result<()> {
    let mut t = s.lock();
    check_interval(ctx, s, &t, n)?;
    t.extend(n).map_err(sieve_error)
}

pub static SIEVE_NEW: Op = Op::method(
    "Sieve.__new__",
    "sympy.ntheory.generate.Sieve.__new__",
    "Sieve",
    &[
        pos("cls", Ty::Any),
        opt("sieve_interval", Ty::Any, Lit::Int(1_000_000)),
    ],
    Ty::Any,
    sieve_new,
);

/// `Sieve(sieve_interval)` (SymPy's `__init__`: the tables, then the
/// `sieve_interval <= 0` check).
pub fn sieve_new(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let interval = a.value(1);
    if ctx.host.compare("<=", &interval, &Value::int(0))? {
        return Err(value_error("sieve_interval should be a positive integer"));
    }
    let s = SieveValue::new(1);
    s.set_interval(interval);
    Ok(crate::sieve::value(Arc::new(s)))
}

pub static SIEVE_REPR: Op = Op::method(
    "Sieve.__repr__",
    "sympy.ntheory.generate.Sieve.__repr__",
    "Sieve",
    &[pos("self", Ty::Any)],
    Ty::Str,
    |ctx, a| Ok(Value::str(&receiver(ctx, &a.value(0))?.repr()?)),
);

pub static SIEVE_RESET: Op = Op::method(
    "Sieve._reset",
    "sympy.ntheory.generate.Sieve._reset",
    "Sieve",
    &[
        pos("self", Ty::Any),
        opt("prime", Ty::Any, Lit::None),
        opt("totient", Ty::Any, Lit::None),
        opt("mobius", Ty::Any, Lit::None),
    ],
    Ty::Any,
    sieve_reset,
);

pub fn sieve_reset(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let s = receiver(ctx, &a.value(0))?;
    let flags = [a.value(1), a.value(2), a.value(3)];
    let all = flags.iter().all(Value::is_none);
    let mut on = [true; 3];
    if !all {
        for (o, f) in on.iter_mut().zip(&flags) {
            *o = ctx.host.truthy(f)?;
        }
    }
    s.lock().reset(Some(on[0]), Some(on[1]), Some(on[2]));
    Ok(Value::None)
}

pub static SIEVE_EXTEND: Op = Op::method(
    "Sieve.extend",
    "sympy.ntheory.generate.Sieve.extend",
    "Sieve",
    &[pos("self", Ty::Any), pos("n", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let s = receiver(ctx, &a.value(0))?;
        let n = small(&int_of(ctx, &a.value(1))?)?;
        extend(ctx, &s, n)?;
        Ok(Value::None)
    },
);

pub static SIEVE_PRIMERANGE_BLOCK: Op = Op::method(
    "Sieve._primerange",
    "sympy.ntheory.generate.Sieve._primerange",
    "Sieve",
    &[pos("self", Ty::Any), pos("a", Ty::Any), pos("b", Ty::Any)],
    Ty::Any,
    |_, a| {
        let (recv, x, y) = (a.value(0), a.value(1), a.value(2));
        let mut items: Option<std::vec::IntoIter<u64>> = None;
        Ok(lazy(move |ctx| {
            if items.is_none() {
                let s = receiver(ctx, &recv)?;
                let (x, y) = (small(&int_of(ctx, &x)?)?, small(&int_of(ctx, &y)?)?);
                let t = s.lock();
                if t.interval == 0 && x < y - 1 {
                    check_interval(ctx, &s, &t, i128::MAX)?;
                }
                items = Some(t.block_primerange(x, y).map_err(sieve_error)?.into_iter());
            }
            Ok(items.as_mut().and_then(Iterator::next).map(Value::int_u64))
        }))
    },
);

pub static SIEVE_EXTEND_TO_NO: Op = Op::method(
    "Sieve.extend_to_no",
    "sympy.ntheory.generate.Sieve.extend_to_no",
    "Sieve",
    &[pos("self", Ty::Any), pos("i", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let s = receiver(ctx, &a.value(0))?;
        let i = small(&as_int(ctx, &a.value(1))?)?;
        extend_to_no(ctx, &s, i)?;
        Ok(Value::None)
    },
);

pub fn extend_to_no(ctx: &Ctx<'_>, s: &SieveValue, i: i128) -> Result<()> {
    let mut t = s.lock();
    if (t.list.len() as i128) < i {
        check_interval(ctx, s, &t, i128::MAX)?;
    }
    t.extend_to_no(i).map_err(sieve_error)
}

pub static SIEVE_PRIMERANGE: Op = Op::method(
    "Sieve.primerange",
    "sympy.ntheory.generate.Sieve.primerange",
    "Sieve",
    &[
        pos("self", Ty::Any),
        pos("a", Ty::Any),
        opt("b", Ty::Any, Lit::None),
    ],
    Ty::Any,
    |_, a| {
        let (recv, x, y) = (a.value(0), a.value(1), a.value(2));
        let mut items: Option<std::vec::IntoIter<u64>> = None;
        Ok(lazy(move |ctx| {
            if items.is_none() {
                let s = receiver(ctx, &recv)?;
                let (lo, hi) = if y.is_none() {
                    (2, small(&ceiling_int(ctx, &x)?)?)
                } else {
                    let lo = small(&ceiling_int(ctx, &x)?)?.max(2);
                    (lo, small(&ceiling_int(ctx, &y)?)?)
                };
                let ps = if lo >= hi {
                    vec![]
                } else {
                    extend(ctx, &s, hi)?;
                    s.lock().primerange(lo, hi).map_err(sieve_error)?
                };
                items = Some(ps.into_iter());
            }
            Ok(items.as_mut().and_then(Iterator::next).map(Value::int_u64))
        }))
    },
);

/// The bounds of `totientrange`/`mobiusrange`: `max(1, ceil(a))`,
/// `ceil(b)`.
pub fn table_bounds(ctx: &Ctx<'_>, a: &Value, b: &Value) -> Result<(i128, i128)> {
    let lo = small(&ceiling_int(ctx, a)?)?.max(1);
    Ok((lo, small(&ceiling_int(ctx, b)?)?))
}

pub static SIEVE_TOTIENTRANGE: Op = Op::method(
    "Sieve.totientrange",
    "sympy.ntheory.generate.Sieve.totientrange",
    "Sieve",
    &[pos("self", Ty::Any), pos("a", Ty::Any), pos("b", Ty::Any)],
    Ty::Any,
    |_, a| {
        let (recv, x, y) = (a.value(0), a.value(1), a.value(2));
        let state: Mutex<Option<(Arc<SieveValue>, TotientRange)>> = Mutex::new(None);
        Ok(lazy(move |ctx| {
            let mut st = state.lock().unwrap_or_else(|e| e.into_inner());
            if st.is_none() {
                let s = receiver(ctx, &recv)?;
                let (lo, hi) = table_bounds(ctx, &x, &y)?;
                *st = Some((s, TotientRange::new(lo, hi)));
            }
            let (s, r) = st.as_mut().expect("set above");
            let next = r.next(&mut s.lock()).map_err(sieve_error)?;
            Ok(next.map(Value::int_u64))
        }))
    },
);

pub static SIEVE_MOBIUSRANGE: Op = Op::method(
    "Sieve.mobiusrange",
    "sympy.ntheory.generate.Sieve.mobiusrange",
    "Sieve",
    &[pos("self", Ty::Any), pos("a", Ty::Any), pos("b", Ty::Any)],
    Ty::Any,
    |_, a| {
        let (recv, x, y) = (a.value(0), a.value(1), a.value(2));
        let state: Mutex<Option<(Arc<SieveValue>, MobiusRange)>> = Mutex::new(None);
        Ok(lazy(move |ctx| {
            let mut st = state.lock().unwrap_or_else(|e| e.into_inner());
            if st.is_none() {
                let s = receiver(ctx, &recv)?;
                let (lo, hi) = table_bounds(ctx, &x, &y)?;
                *st = Some((s, MobiusRange::new(lo, hi)));
            }
            let (s, r) = st.as_mut().expect("set above");
            let next = r.next(&mut s.lock()).map_err(sieve_error)?;
            Ok(next.map(|m| Value::int(i64::from(m))))
        }))
    },
);

pub static SIEVE_SEARCH: Op = Op::method(
    "Sieve.search",
    "sympy.ntheory.generate.Sieve.search",
    "Sieve",
    &[pos("self", Ty::Any), pos("n", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let s = receiver(ctx, &a.value(0))?;
        let n = a.value(1);
        let test = small(&ceiling_int(ctx, &n)?)?;
        let n = small(&as_int(ctx, &n)?)?;
        if n < 2 {
            return Err(value_error(format!("n should be >= 2 but got: {n}")));
        }
        let (i, j) = search(ctx, &s, n, test)?;
        Ok(Value::Tuple(vec![
            Value::int(i as i64),
            Value::int(j as i64),
        ]))
    },
);

pub fn search(ctx: &Ctx<'_>, s: &SieveValue, n: i128, test: i128) -> Result<(usize, usize)> {
    let mut t = s.lock();
    check_interval(ctx, s, &t, n)?;
    t.search(n, test).map_err(sieve_error)
}

pub static SIEVE_CONTAINS: Op = Op::method(
    "Sieve.__contains__",
    "sympy.ntheory.generate.Sieve.__contains__",
    "Sieve",
    &[pos("self", Ty::Any), pos("n", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let s = receiver(ctx, &a.value(0))?;
        // `as_int(n)` and `n >= 2`, a `ValueError` or `AssertionError`
        // meaning "not in the sieve".
        let n = match as_int(ctx, &a.value(1)) {
            Ok(n) => n,
            Err(NativeError::Core(Error::InvalidArgument(_))) => return Ok(Value::Bool(false)),
            Err(e) => return Err(e),
        };
        if n < BigInt::from(2) {
            return Ok(Value::Bool(false));
        }
        if num_integer::Integer::is_even(&n) {
            return Ok(Value::Bool(n == BigInt::from(2)));
        }
        let n = small(&n)?;
        let mut t = s.lock();
        if n % 2 != 0 {
            check_interval(ctx, &s, &t, n)?;
        }
        Ok(Value::Bool(t.contains(n).map_err(sieve_error)?))
    },
);

pub static SIEVE_ITER: Op = Op::method(
    "Sieve.__iter__",
    "sympy.ntheory.generate.Sieve.__iter__",
    "Sieve",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |_, a| {
        let recv = a.value(0);
        let mut n: i128 = 0;
        Ok(lazy(move |ctx| {
            let s = receiver(ctx, &recv)?;
            n += 1;
            Ok(Some(Value::int_u64(nth(ctx, &s, n)?)))
        }))
    },
);

pub fn nth(ctx: &Ctx<'_>, s: &SieveValue, n: i128) -> Result<u64> {
    let mut t = s.lock();
    if (t.list.len() as i128) < n {
        check_interval(ctx, s, &t, i128::MAX)?;
    }
    t.nth(n).map_err(sieve_error)
}

pub static SIEVE_GETITEM: Op = Op::method(
    "Sieve.__getitem__",
    "sympy.ntheory.generate.Sieve.__getitem__",
    "Sieve",
    &[pos("self", Ty::Any), pos("n", Ty::Any)],
    Ty::Any,
    sieve_getitem,
);

pub fn index_error(m: &str) -> NativeError {
    NativeError::Core(Error::Index(m.into()))
}

pub fn sieve_getitem(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let s = receiver(ctx, &a.value(0))?;
    let n = a.value(1);
    if let Value::Slice(sl) = &n {
        return slice(ctx, &s, &sl.start, &sl.stop, &sl.step);
    }
    if matches!(n, Value::Foreign(_)) && ctx.host.type_name(&n) == "slice" {
        let part = |name| ctx.host.get_method(&n, name);
        return slice(ctx, &s, &part("start")?, &part("stop")?, &part("step")?);
    }
    if ctx.host.compare("<", &n, &Value::int(1))? {
        return Err(index_error("Sieve indices start at 1."));
    }
    let n = small(&as_int(ctx, &n)?)?;
    Ok(Value::int_u64(nth(ctx, &s, n)?))
}

/// A slice index (`None`, or an `int`).
pub fn slice_index(ctx: &Ctx<'_>, v: &Value) -> Result<Option<BigInt>> {
    if ctx.host.eq_none(v)? {
        return Ok(None);
    }
    if ctx.host.type_name(v) != "int" && !ctx.host.has_attr(v, "__index__") {
        return Err(type_error(
            "slice indices must be integers or None or have an __index__ method".into(),
        ));
    }
    Ok(Some(ctx.host.int(v)?.to_big()))
}

/// `sieve[start:stop:step]`: `extend_to_no(stop)`, then
/// `_list[start - 1:stop - 1:step]` (an `array('L')`).
pub fn slice(
    ctx: &Ctx<'_>,
    s: &SieveValue,
    start: &Value,
    stop: &Value,
    step: &Value,
) -> Result<Value> {
    let stop_i = small(&as_int(ctx, stop)?)?;
    extend_to_no(ctx, s, stop_i)?;
    let start = slice_index(ctx, start)?.map_or(Ok(0), |b| small(&b))?;
    if start < 1 {
        return Err(index_error("Sieve indices start at 1."));
    }
    let step = match slice_index(ctx, step)? {
        None => 1,
        Some(b) => small(&b)?,
    };
    if step == 0 {
        return Err(value_error("slice step cannot be zero"));
    }
    let list = s.lock().list.clone();
    let items = py_slice(&list, start - 1, stop_i - 1, step);
    ctx.host.uint_array(items)
}

/// Python's `xs[start:stop:step]` (both bounds given).
pub fn py_slice(xs: &[u64], start: i128, stop: i128, step: i128) -> Vec<u64> {
    let len = xs.len() as i128;
    let adjust = |i: i128, lo: i128, hi: i128| {
        if i < 0 { (i + len).max(lo) } else { i.min(hi) }
    };
    let mut out = vec![];
    if step > 0 {
        let (mut i, stop) = (adjust(start, 0, len), adjust(stop, 0, len));
        while i < stop {
            out.push(xs[i as usize]);
            i += step;
        }
    } else {
        let (mut i, stop) = (adjust(start, -1, len - 1), adjust(stop, -1, len - 1));
        while i > stop {
            out.push(xs[i as usize]);
            i += step;
        }
    }
    out
}
