//! `interval` and its arithmetic.

use super::float::{self, Result, py_max, py_min};
use super::fuzzy_and;

/// A closed float interval with a three-valued validity flag.
#[derive(Clone, Debug, PartialEq)]
pub struct Interval {
    pub start: f64,
    pub end: f64,
    pub is_valid: Option<bool>,
}

impl Interval {
    /// `interval(a, b, is_valid=v)`: the endpoints in order.
    pub fn new2(a: f64, b: f64, is_valid: Option<bool>) -> Self {
        let (start, end) = if a < b { (a, b) } else { (b, a) };
        Interval {
            start,
            end,
            is_valid,
        }
    }

    /// `interval(a)`.
    pub fn point(a: f64) -> Self {
        Interval {
            start: a,
            end: a,
            is_valid: Some(true),
        }
    }

    /// `interval(-inf, inf, is_valid=v)`.
    pub fn everything(is_valid: Option<bool>) -> Self {
        Self::new2(f64::NEG_INFINITY, f64::INFINITY, is_valid)
    }

    pub fn mid(&self) -> f64 {
        (self.start + self.end) / 2.0
    }

    pub fn width(&self) -> f64 {
        self.end - self.start
    }

    /// `repr(self)`.
    pub fn repr(&self) -> String {
        format!(
            "interval({}, {})",
            float::fmt_f(self.start),
            float::fmt_f(self.end)
        )
    }

    /// `str(self)`.
    pub fn str(&self) -> String {
        format!("[{}, {}]", float::fmt_f(self.start), float::fmt_f(self.end))
    }

    /// `x in self` for a number.
    pub fn contains_num(&self, x: f64) -> bool {
        self.start <= x && self.end >= x
    }

    /// `other in self` for an interval.
    pub fn contains(&self, o: &Interval) -> bool {
        // (False for NaN, as Python's `not start <= s`.)
        matches!(
            self.start.partial_cmp(&o.start),
            Some(std::cmp::Ordering::Less | std::cmp::Ordering::Equal)
        ) && o.end <= self.end
    }

    /// Both operands' validity.
    pub fn valid2(&self, o: &Interval) -> Option<bool> {
        fuzzy_and(&[self.is_valid, o.is_valid])
    }

    /// The truth of `self < o` (validity is [`Self::valid2`]).
    pub fn lt(&self, o: &Interval) -> Option<bool> {
        if self.end < o.start {
            Some(true)
        } else if self.start > o.end {
            Some(false)
        } else {
            None
        }
    }

    /// The truth of `self <= o`.
    pub fn le(&self, o: &Interval) -> Option<bool> {
        if self.end <= o.start {
            Some(true)
        } else if self.start > o.end {
            Some(false)
        } else {
            None
        }
    }

    /// The truth of `self < x`, `self > x`, `self <= x` and `self >= x`
    /// (validity is `self.is_valid`).
    pub fn lt_num(&self, x: f64) -> Option<bool> {
        if self.end < x {
            Some(true)
        } else if self.start > x {
            Some(false)
        } else {
            None
        }
    }

    pub fn gt_num(&self, x: f64) -> Option<bool> {
        if self.start > x {
            Some(true)
        } else if self.end < x {
            Some(false)
        } else {
            None
        }
    }

    pub fn le_num(&self, x: f64) -> Option<bool> {
        if self.end <= x {
            Some(true)
        } else if self.start > x {
            Some(false)
        } else {
            None
        }
    }

    pub fn ge_num(&self, x: f64) -> Option<bool> {
        if self.start >= x {
            Some(true)
        } else if self.end < x {
            Some(false)
        } else {
            None
        }
    }

    /// The truth of `self == x`.
    pub fn eq_num(&self, x: f64) -> Option<bool> {
        if self.start == x && self.end == x {
            Some(true)
        } else if self.contains_num(x) {
            None
        } else {
            Some(false)
        }
    }

    /// The truth of `self == o`.
    pub fn eq(&self, o: &Interval) -> Option<bool> {
        if self.start == o.start && self.end == o.end {
            Some(true)
        } else if self.lt(o).is_some() {
            Some(false)
        } else {
            None
        }
    }

    pub fn add_num(&self, x: f64) -> Self {
        Self::new2(self.start + x, self.end + x, self.is_valid)
    }

    pub fn add(&self, o: &Interval) -> Self {
        Self::new2(self.start + o.start, self.end + o.end, self.valid2(o))
    }

    pub fn sub_num(&self, x: f64) -> Self {
        Self::new2(self.start - x, self.end - x, self.is_valid)
    }

    /// `x - self`.
    pub fn rsub_num(&self, x: f64) -> Self {
        Self::new2(x - self.end, x - self.start, self.is_valid)
    }

    pub fn sub(&self, o: &Interval) -> Self {
        Self::new2(self.start - o.end, self.end - o.start, self.valid2(o))
    }

    pub fn neg(&self) -> Self {
        Self::new2(-self.end, -self.start, self.is_valid)
    }

    pub fn mul(&self, o: &Interval) -> Self {
        if self.is_valid == Some(false) || o.is_valid == Some(false) {
            Self::everything(Some(false))
        } else if self.is_valid.is_none() || o.is_valid.is_none() {
            Self::everything(None)
        } else {
            let p = [
                self.start * o.start,
                self.end * o.start,
                self.start * o.end,
                self.end * o.end,
            ];
            Self::new2(py_min(&p), py_max(&p), Some(true))
        }
    }

    pub fn mul_num(&self, x: f64) -> Self {
        Self::new2(self.start * x, self.end * x, self.is_valid)
    }

    pub fn div(&self, o: &Interval) -> Result<Self> {
        if self.is_valid != Some(true) {
            return Ok(Self::everything(self.is_valid));
        }
        if o.is_valid == Some(false) {
            return Ok(Self::everything(Some(false)));
        }
        if o.is_valid.is_none() {
            return Ok(Self::everything(None));
        }
        if o.contains_num(0.0) {
            return Ok(Self::everything(None));
        }
        let (this, o) = if o.end < 0.0 {
            (self.neg(), o.neg())
        } else {
            (self.clone(), o.clone())
        };
        let q = [
            float::div(this.start, o.start)?,
            float::div(this.end, o.start)?,
            float::div(this.start, o.end)?,
            float::div(this.end, o.end)?,
        ];
        // The source takes the max as start and the min as end; the
        // constructor reorders them.
        Ok(Self::new2(py_max(&q), py_min(&q), Some(true)))
    }

    pub fn div_num(&self, x: f64) -> Result<Self> {
        if self.is_valid != Some(true) {
            return Ok(Self::everything(self.is_valid));
        }
        if x == 0.0 {
            return Ok(Self::everything(Some(false)));
        }
        Ok(Self::new2(
            float::div(self.start, x)?,
            float::div(self.end, x)?,
            Some(true),
        ))
    }
}
