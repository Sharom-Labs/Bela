//! `Range[start:stop:step]` (`Range.__getitem__` with a slice,
//! `sympy/sets/fancysets.py`).
//!
//! Copyright (c) SymPy Development Team, BSD-3-Clause (ported code).
#[allow(unused_imports)]
use crate::prelude::*;

use num_bigint::BigInt;
use num_integer::Integer as _;
use num_traits::{One as _, Signed as _, ToPrimitive as _, Zero as _};

use crate::assume::facts;
use crate::error::{Error, Result};
use crate::expr::Expr;

const OOSLICE: &str = "cannot slice from the end with an infinite value";
const ZEROSTEP: &str = "slice step cannot be zero";
const INFINITE: &str = "slicing not possible on range with infinite start";
const AMBIGUOUS: &str = "cannot unambiguously re-stride from the end with an infinite value";

fn infinite(e: &Expr) -> bool {
    facts(e).infinite() == Some(true)
}

fn bad(msg: &str) -> Error {
    Error::InvalidArgument(msg.into())
}

/// A slice of a `Range`: Python's own `slice.indices(len)` for finite
/// ranges (`Finite`), the raw (integer or absent) bounds otherwise.
pub enum RangeSlice {
    Finite(BigInt, BigInt, BigInt),
    Infinite(Option<BigInt>, Option<BigInt>, Option<BigInt>),
}

/// Python's `slice(start, stop, step).indices(len)`.
pub fn slice_indices(
    start: Option<BigInt>,
    stop: Option<BigInt>,
    step: Option<BigInt>,
    len: &BigInt,
) -> Result<(BigInt, BigInt, BigInt)> {
    let step = step.unwrap_or_else(BigInt::one);
    if step.is_zero() {
        return Err(bad(ZEROSTEP));
    }
    let neg = step.is_negative();
    let (lower, upper) = if neg {
        (BigInt::from(-1), len - 1u32)
    } else {
        (BigInt::zero(), len.clone())
    };
    let clamp = |v: Option<BigInt>, default: &BigInt| match v {
        None => default.clone(),
        Some(mut v) => {
            if v.is_negative() {
                v += len;
                if v < lower {
                    v = lower.clone();
                }
            } else if v > upper {
                v = upper.clone();
            }
            v
        }
    };
    let start = clamp(start, if neg { &upper } else { &lower });
    let stop = clamp(stop, if neg { &lower } else { &upper });
    Ok((start, stop, step))
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait RangeSliceContext {
    /// Whether `r[slice]` takes the finite path (`r.size.is_finite`); the
    /// size's length when it does. `None` for the empty range (start ==
    /// stop), which any slice leaves empty.
    fn range_slice_len(&self, r: &Expr) -> Result<Option<Option<BigInt>>>;
    /// `r[start:stop:step]`.
    fn range_getitem_slice(&self, r: &Expr, s: RangeSlice) -> Result<Expr>;
    /// The slice `r[start:stop:step]` takes, given integer bounds: the
    /// finite path's `slice.indices(len)` or the raw bounds.
    fn range_slice_of(
        &self,
        r: &Expr,
        start: Option<BigInt>,
        stop: Option<BigInt>,
        step: Option<BigInt>,
    ) -> Result<RangeSlice>;
}

impl RangeSliceContext for crate::Context {
    fn range_slice_len(&self, r: &Expr) -> Result<Option<Option<BigInt>>> {
        crate::install();
        let size = self.range_size(r)?;
        if facts(&size).finite() != Some(true) {
            return Ok(None);
        }
        let [start, stop, _] = r.args() else {
            unreachable!()
        };
        if start == stop {
            return Ok(Some(None));
        }
        match size.as_number() {
            Some(crate::number::Number::Integer(n)) => Ok(Some(Some(n.to_big()))),
            _ => Err(Error::Unsupported("Range with a non-integer size".into())),
        }
    }
    fn range_getitem_slice(&self, r: &Expr, s: RangeSlice) -> Result<Expr> {
        crate::install();
        match s {
            RangeSlice::Finite(start, stop, step) => self.range_slice_finite(r, start, stop, step),
            RangeSlice::Infinite(start, stop, step) => {
                self.range_slice_infinite(r, start, stop, step)
            }
        }
    }
    fn range_slice_of(
        &self,
        r: &Expr,
        start: Option<BigInt>,
        stop: Option<BigInt>,
        step: Option<BigInt>,
    ) -> Result<RangeSlice> {
        match self.range_slice_len(r)? {
            None => Ok(RangeSlice::Infinite(start, stop, step)),
            Some(None) => Ok(RangeSlice::Finite(
                BigInt::zero(),
                BigInt::zero(),
                BigInt::one(),
            )),
            Some(Some(len)) => {
                let (a, b, s) = slice_indices(start, stop, step, &len)?;
                Ok(RangeSlice::Finite(a, b, s))
            }
        }
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait RangeSliceContextInternal {
    /// `Range(0)`.
    fn range_empty(&self) -> Result<Expr>;
    /// `Range[i]` for a Python integer index.
    fn range_at(&self, r: &Expr, i: &BigInt) -> Result<Expr>;
    fn range_slice_finite(
        &self,
        r: &Expr,
        start: BigInt,
        stop: BigInt,
        step: BigInt,
    ) -> Result<Expr>;
    fn range_slice_infinite(
        &self,
        r: &Expr,
        start: Option<BigInt>,
        stop: Option<BigInt>,
        step: Option<BigInt>,
    ) -> Result<Expr>;
}

impl RangeSliceContextInternal for crate::Context {
    fn range_empty(&self) -> Result<Expr> {
        self.range_new(&[self.zero(), self.zero(), self.one()])
    }
    fn range_at(&self, r: &Expr, i: &BigInt) -> Result<Expr> {
        let i = i
            .to_i64()
            .ok_or_else(|| Error::Overflow("Python int too large to convert to C long".into()))?;
        self.range_getitem(r, i)
    }
    fn range_slice_finite(
        &self,
        r: &Expr,
        start: BigInt,
        stop: BigInt,
        step: BigInt,
    ) -> Result<Expr> {
        // ceiling(Rational(stop - start, step))
        let n = (&stop - &start).div_ceil(&step);
        if !n.is_positive() {
            return self.range_empty();
        }
        let end = &start + &n * &step - &step;
        let ss = self.mul([self.integer(step), r.args()[2].clone()])?;
        let first = self.range_at(r, &start)?;
        let last = self.range_at(r, &end)?;
        self.range_new(&[first, self.add([last, ss.clone()])?, ss])
    }
    fn range_slice_infinite(
        &self,
        r: &Expr,
        start: Option<BigInt>,
        stop: Option<BigInt>,
        step: Option<BigInt>,
    ) -> Result<Expr> {
        let [rstart, rstop, rstep] = r.args() else {
            unreachable!()
        };
        if step.as_ref().is_some_and(|s| s.is_zero()) {
            return Err(bad(ZEROSTEP));
        }
        let step = step.unwrap_or_else(BigInt::one);
        let ss = self.mul([self.integer(step.clone()), rstep.clone()])?;
        if infinite(rstart) && infinite(rstop) {
            return Err(bad(INFINITE));
        }
        if infinite(rstop) {
            let rev = self.range_reversed(r)?;
            let sliced = self.range_getitem_slice(
                &rev,
                self.range_slice_of(&rev, stop.map(|s| -s + 1u32), start.map(|s| -s), Some(step))?,
            )?;
            return self.range_reversed(&sliced);
        }
        let neg = step.is_negative();
        let new = |a: Expr, b: Expr| self.range_new(&[a, b, ss.clone()]);
        let at = |i: i64| self.range_at(r, &BigInt::from(i));
        match (start, stop) {
            (None, None) => {
                if neg {
                    return new(at(-1)?, rstart.clone());
                }
                if step > BigInt::one() {
                    return Err(bad(AMBIGUOUS));
                }
                Ok(r.clone())
            }
            (None, Some(stop)) => {
                if stop.is_negative() {
                    if neg {
                        let last = at(-1)?;
                        return new(last, self.range_at(r, &stop)?);
                    }
                    return new(rstart.clone(), self.range_at(r, &stop)?);
                }
                if stop.is_zero() && step.is_positive() {
                    return self.range_empty();
                }
                Err(bad(OOSLICE))
            }
            (Some(start), stop) if start.is_negative() => match stop {
                None => {
                    let first = self.range_at(r, &start)?;
                    if neg {
                        return new(first, rstart.clone());
                    }
                    new(first, rstop.clone())
                }
                Some(stop) if stop.is_negative() => {
                    let first = self.range_at(r, &start)?;
                    new(first, self.range_at(r, &stop)?)
                }
                Some(stop) if stop.is_zero() => {
                    if neg {
                        return Err(bad(OOSLICE));
                    }
                    self.range_empty()
                }
                Some(_) => Err(bad(OOSLICE)),
            },
            (Some(start), stop) if start.is_zero() => match stop {
                None => {
                    if neg {
                        return Err(bad(OOSLICE));
                    }
                    if step > BigInt::one() {
                        return Err(bad(AMBIGUOUS));
                    }
                    Ok(r.clone())
                }
                Some(stop) if stop.is_negative() => {
                    if step > BigInt::one() {
                        return Err(bad(AMBIGUOUS));
                    }
                    if step.is_one() {
                        return new(rstart.clone(), self.range_at(r, &stop)?);
                    }
                    self.range_empty()
                }
                Some(_) => Err(bad(OOSLICE)),
            },
            _ => Err(bad(OOSLICE)),
        }
    }
}
