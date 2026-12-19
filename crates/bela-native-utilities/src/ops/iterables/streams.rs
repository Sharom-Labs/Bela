//! The iterator combinators of `sympy.utilities.iterables`: `roundrobin`,
//! `iproduct`, `filter_symbols`, and the `itertools` products behind
//! `ibin`, `variations` and `subsets`.

use num_bigint::BigInt;
use num_traits::{Signed, ToPrimitive};
use bela_combinatorics::iterables::arrangements::{Arrangements, Combinations};

use super::{Index, Stream, boxed, generator, int_arg, iterator, once, pick};
use crate::context::Ctx;
use crate::context::readers::{len, list, value_error};
use crate::error::Result;
use crate::integer_input::as_int;
use crate::op::{Lit, Op, Ty, opt, pos, varargs};
use crate::value::Value;

/// An `itertools` object over index tuples: an iterator with no body to
/// start.
fn iter_of(mut it: impl Iterator<Item = Value> + Send + 'static) -> Value {
    Value::iter(move || Ok(it.next()))
}

/// The items of `iter(v)`.
fn source(ctx: &Ctx<'_>, v: &Value) -> Result<Stream> {
    let it = iterator(ctx, v)?;
    let mut done = false;
    Ok(boxed(move |ctx| {
        if done {
            return Ok(None);
        }
        let x = ctx.host.next_item(&it)?;
        done = x.is_none();
        Ok(x)
    }))
}

pub static ROUNDROBIN: Op = Op::function(
    "roundrobin",
    "sympy.utilities.iterables.roundrobin",
    &[varargs("iterables", Ty::Any)],
    Ty::Any,
    |_, a| {
        let mut sources = a.varargs.clone();
        Ok(generator(move |_| {
            // `iter(it)` of each iterable at its first turn.
            let mut its: Vec<Option<Value>> = vec![None; sources.len()];
            let mut at = 0;
            Ok(boxed(move |ctx| {
                while !its.is_empty() {
                    at %= its.len();
                    let it = match &its[at] {
                        Some(it) => it.clone(),
                        None => {
                            let it = iterator(ctx, &sources[at])?;
                            its[at] = Some(it.clone());
                            it
                        }
                    };
                    match ctx.host.next_item(&it)? {
                        Some(x) => {
                            at += 1;
                            return Ok(Some(x));
                        }
                        None => {
                            its.remove(at);
                            sources.remove(at);
                        }
                    }
                }
                Ok(None)
            }))
        }))
    },
);

/// SymPy's `_iproduct2(iterable1, iterable2)`: the pairs by
/// anti-diagonals, so that both may be infinite. `flat` gives
/// `(e1,) + e2` rather than `(e1, e2)`.
fn pairs(mut a: Stream, mut b: Stream, flat: bool) -> Stream {
    let (mut e1, mut e2): (Vec<Value>, Vec<Value>) = (vec![], vec![]);
    let (mut a_done, mut b_done) = (false, false);
    let (mut n, mut m) = (0usize, 0usize);
    let (mut started, mut in_for) = (false, false);
    boxed(move |ctx| {
        loop {
            if !started || (in_for && m >= e2.len()) {
                if started {
                    n += 1;
                }
                started = true;
                in_for = false;
                if !a_done {
                    match a(ctx)? {
                        Some(x) => e1.push(x),
                        None => a_done = true,
                    }
                }
                if !b_done {
                    match b(ctx)? {
                        Some(x) => e2.push(x),
                        None => b_done = true,
                    }
                }
            }
            if in_for {
                let (x, y) = (e1[n - m].clone(), e2[m].clone());
                m += 1;
                let mut items = vec![x];
                match y {
                    Value::Tuple(ys) if flat => items.extend(ys),
                    y => items.push(y),
                }
                return Ok(Some(Value::Tuple(items)));
            }
            if n > e1.len() + e2.len() {
                return Ok(None);
            }
            m = (n + 1).saturating_sub(e1.len());
            in_for = true;
        }
    })
}

/// SymPy's `iproduct(*iterables)`.
fn product(ctx: &Ctx<'_>, iterables: &[Value]) -> Result<Stream> {
    Ok(match iterables {
        [] => once(Value::Tuple(vec![])),
        [one] => {
            let mut s = source(ctx, one)?;
            boxed(move |ctx| Ok(s(ctx)?.map(|e| Value::Tuple(vec![e]))))
        }
        [a, b] => pairs(source(ctx, a)?, source(ctx, b)?, false),
        [first, others @ ..] => pairs(source(ctx, first)?, product(ctx, others)?, true),
    })
}

pub static IPRODUCT: Op = Op::function(
    "iproduct",
    "sympy.utilities.iterables.iproduct",
    &[varargs("iterables", Ty::Any)],
    Ty::Any,
    |_, a| {
        let iterables = a.varargs.clone();
        Ok(generator(move |ctx| product(ctx, &iterables)))
    },
);

pub static FILTER_SYMBOLS: Op = Op::function(
    "filter_symbols",
    "sympy.utilities.iterables.filter_symbols",
    &[pos("iterator", Ty::Any), pos("exclude", Ty::Any)],
    Ty::Any,
    |_, a| {
        let (items, exclude) = (a.value(0), a.value(1));
        Ok(generator(move |ctx| {
            let mut excluded = Index::default();
            for x in list(ctx, &exclude)? {
                excluded.add(ctx, &x)?;
            }
            let it = iterator(ctx, &items)?;
            Ok(boxed(move |ctx| {
                while let Some(s) = ctx.host.next_item(&it)? {
                    if excluded.find(ctx, &s)?.is_none() {
                        return Ok(Some(s));
                    }
                }
                Ok(None)
            }))
        }))
    },
);

/// `itertools.product(range(base), repeat=n)`: the last digit varies
/// fastest.
struct Odometer {
    digits: Vec<usize>,
    base: usize,
    started: bool,
    done: bool,
}

impl Odometer {
    fn new(base: usize, n: usize) -> Odometer {
        Odometer {
            digits: vec![0; n],
            base,
            started: false,
            done: base == 0 && n > 0,
        }
    }
}

impl Iterator for Odometer {
    type Item = Vec<usize>;

    fn next(&mut self) -> Option<Vec<usize>> {
        if self.done {
            return None;
        }
        if !self.started {
            self.started = true;
            return Some(self.digits.clone());
        }
        for i in (0..self.digits.len()).rev() {
            if self.digits[i] + 1 < self.base {
                self.digits[i] += 1;
                return Some(self.digits.clone());
            }
            self.digits[i] = 0;
        }
        self.done = true;
        None
    }
}

/// `itertools.combinations_with_replacement(range(n), r)`.
struct Multichoose {
    idx: Vec<usize>,
    n: usize,
    started: bool,
    done: bool,
}

impl Iterator for Multichoose {
    type Item = Vec<usize>;

    fn next(&mut self) -> Option<Vec<usize>> {
        if self.done {
            return None;
        }
        if !self.started {
            self.started = true;
            return Some(self.idx.clone());
        }
        let Some(i) = self.idx.iter().rposition(|&x| x + 1 != self.n) else {
            self.done = true;
            return None;
        };
        let v = self.idx[i] + 1;
        for x in &mut self.idx[i..] {
            *x = v;
        }
        Some(self.idx.clone())
    }
}

fn multichoose(n: usize, r: usize) -> Multichoose {
    Multichoose {
        idx: vec![0; r],
        n,
        started: false,
        done: n == 0 && r > 0,
    }
}

/// `bin(n)[2:].rjust(bits, "0")`.
fn binary(n: &BigInt, bits: usize) -> String {
    format!("{:0>bits$}", n.to_str_radix(2))
}

pub static IBIN: Op = Op::function(
    "ibin",
    "sympy.utilities.iterables.ibin",
    &[
        pos("n", Ty::Any),
        opt("bits", Ty::Any, Lit::None),
        opt("str", Ty::Any, Lit::Bool(false)),
    ],
    Ty::Any,
    |ctx, a| {
        let (n, bits) = (a.value(0), a.value(1));
        if ctx.host.compare("<", &n, &Value::int(0))? {
            return Err(value_error("negative numbers are not allowed"));
        }
        let n = as_int(ctx, &n)?;
        // `bits`: None for 'all' (any value `as_int` rejects).
        let bits = if bits.is_none() {
            Some(0)
        } else {
            match as_int(ctx, &bits) {
                Ok(b) => {
                    if b.is_negative() || BigInt::from(n.bits()) > b {
                        return Err(value_error(format!("`bits` must be >= {}", n.bits())));
                    }
                    Some(
                        b.to_usize()
                            .ok_or_else(|| value_error("integer out of range"))?,
                    )
                }
                Err(e) if crate::exception_class(&e) == Some("ValueError") => None,
                Err(e) => return Err(e),
            }
        };
        let text = a.truthy(ctx, 2)?;
        match bits {
            Some(bits) => {
                let digits = binary(&n, bits);
                Ok(if text {
                    Value::str(&digits)
                } else {
                    Value::List(
                        digits
                            .chars()
                            .map(|c| Value::int(i64::from(c == '1')))
                            .collect(),
                    )
                })
            }
            None => {
                let width = n
                    .to_usize()
                    .ok_or_else(|| value_error("integer out of range"))?;
                let it = Odometer::new(2, width);
                Ok(if !text {
                    // `product(*[(0, 1)]*n)`.
                    iter_of(it.map(|d| {
                        Value::Tuple(d.into_iter().map(|b| Value::int(b as i64)).collect())
                    }))
                } else if width == 0 {
                    iter_of(std::iter::once(Value::str("0")))
                } else {
                    iter_of(it.map(|d| {
                        let s: String = d.iter().map(|&b| if b == 1 { '1' } else { '0' }).collect();
                        Value::str(&s)
                    }))
                })
            }
        }
    },
);

/// The tuples of the items at each index tuple.
fn tuples(items: Vec<Value>, it: impl Iterator<Item = Vec<usize>> + Send + 'static) -> Value {
    iter_of(it.map(move |idx| Value::Tuple(pick(&items, idx))))
}

pub static VARIATIONS: Op = Op::function(
    "variations",
    "sympy.utilities.iterables.variations",
    &[
        pos("seq", Ty::Any),
        pos("n", Ty::Any),
        opt("repetition", Ty::Any, Lit::Bool(false)),
    ],
    Ty::Any,
    |ctx, a| {
        let items = list(ctx, &a.value(0))?;
        let n = int_arg(ctx, &a.value(1))?;
        if !a.truthy(ctx, 2)? {
            if (items.len() as i64) < n {
                return Ok(iter_of(std::iter::empty()));
            }
            if n < 0 {
                return Err(value_error("r must be non-negative"));
            }
            let it = Arrangements::new(vec![1; items.len()], n as usize);
            return Ok(tuples(items, it));
        }
        if n == 0 {
            return Ok(iter_of(std::iter::once(Value::Tuple(vec![]))));
        }
        if n < 0 {
            return Err(value_error("repeat argument cannot be negative"));
        }
        let it = Odometer::new(items.len(), n as usize);
        Ok(tuples(items, it))
    },
);

pub static SUBSETS: Op = Op::function(
    "subsets",
    "sympy.utilities.iterables.subsets",
    &[
        pos("seq", Ty::Any),
        opt("k", Ty::Any, Lit::None),
        opt("repetition", Ty::Any, Lit::Bool(false)),
    ],
    Ty::Any,
    |ctx, a| {
        let (seq, k) = (a.value(0), a.value(1));
        let repetition = a.truthy(ctx, 2)?;
        if k.is_none() {
            // `range(len(seq) + 1)`: the sequence is sized.
            let n = len(ctx, &seq)?;
            let items = list(ctx, &seq)?;
            return Ok(if repetition {
                tuples(items, (0..=n).flat_map(move |k| multichoose(n, k)))
            } else {
                tuples(items, (0..=n).flat_map(move |k| Combinations::new(n, k)))
            });
        }
        let items = list(ctx, &seq)?;
        let k = int_arg(ctx, &k)?;
        if k < 0 {
            return Err(value_error("r must be non-negative"));
        }
        let (n, k) = (items.len(), k as usize);
        Ok(if repetition {
            tuples(items, multichoose(n, k))
        } else {
            tuples(items, Combinations::new(n, k))
        })
    },
);
