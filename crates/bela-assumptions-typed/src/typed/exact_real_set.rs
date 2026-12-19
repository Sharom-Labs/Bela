//! An ordered union of exact, possibly punctured intervals.

use super::exact_interval::compare_coordinates;
use super::{
    Bound, ExactBound, ExactInterval, ExactPart, ExactReal, ExactRealOrderError, IntegerSet,
    RealSet,
};
use smallvec::SmallVec;
use std::cmp::Ordering::{Greater, Less};
use bela_core::interrupt;

/// A nonempty union in which consecutive parts are strictly separated.
/// An excluded seam between two touching intervals is stored as one hole.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ExactRealSet {
    parts: SmallVec<[ExactPart; 2]>,
}

/// Shape-cap result. A hull is a weaker active refinement; the original
/// set must be retained as a general condition after falling back.
#[derive(Clone, Debug)]
pub enum CappedExactRealSet<'a> {
    Exact(&'a ExactRealSet),
    Hull {
        hull: Box<ExactInterval>,
        original: &'a ExactRealSet,
    },
}

impl ExactRealSet {
    /// Sort and normalize a union without guessing the order of endpoints
    /// when the comparison budget is exhausted.
    pub fn new(
        parts: impl IntoIterator<Item = ExactPart>,
        max_pi_bits: Option<u32>,
    ) -> Result<Option<Self>, ExactRealOrderError> {
        let mut normalized = SmallVec::<[ExactPart; 2]>::new();
        for part in sort_parts(parts.into_iter().collect(), max_pi_bits)? {
            interrupt::check().map_err(ExactRealOrderError::Algebraic)?;
            if let Some(last) = normalized.last_mut()
                && let Some(joined) = last.join_sorted(&part, max_pi_bits)?
            {
                *last = joined;
            } else {
                normalized.push(part);
            }
        }
        Ok((!normalized.is_empty()).then_some(Self { parts: normalized }))
    }

    /// The least interval containing the set. Reuse the proved endpoint
    /// order, even if the caller can no longer afford its precision.
    pub fn hull(&self) -> ExactInterval {
        ExactInterval::hull_from_ordered(
            self.parts[0].interval(),
            self.parts.last().expect("nonempty real set").interval(),
        )
    }

    /// Check part and total-hole limits. `None` leaves the respective size
    /// unbounded. A hull is retained even when the part budget is zero.
    pub fn cap_shape(
        &self,
        max_parts: Option<u32>,
        max_holes: Option<u32>,
    ) -> bela_core::Result<CappedExactRealSet<'_>> {
        let fallback = || CappedExactRealSet::Hull {
            hull: Box::new(self.hull()),
            original: self,
        };
        if max_parts.is_some_and(|limit| self.parts.len() > limit as usize) {
            return Ok(fallback());
        }
        if let Some(limit) = max_holes {
            let mut remaining = limit as usize;
            for part in &self.parts {
                interrupt::check()?;
                let Some(next) = remaining.checked_sub(part.holes().len()) else {
                    return Ok(fallback());
                };
                remaining = next;
            }
        }
        Ok(CappedExactRealSet::Exact(self))
    }

    /// Intersect in a single sweep. Consecutive result parts stay strictly
    /// separated because at least one input omits every gap between them.
    pub fn meet(
        &self,
        other: &Self,
        cap: Option<u32>,
    ) -> Result<Option<Self>, ExactRealOrderError> {
        let mut parts = SmallVec::new();
        let (mut i, mut j) = (0, 0);
        let (mut a_holes, mut b_holes) = (self.parts[0].holes(), other.parts[0].holes());
        while let (Some(a), Some(b)) = (self.parts.get(i), other.parts.get(j)) {
            interrupt::check().map_err(ExactRealOrderError::Algebraic)?;
            if let Some(interval) = a.interval_meet(b, cap)? {
                let (lo, hi) = interval.bounds();
                let left = take_holes(&mut a_holes, lo, hi, cap)?;
                let right = take_holes(&mut b_holes, lo, hi, cap)?;
                if let Some(part) = ExactPart::exclude_merged(interval, left, right, cap)? {
                    parts.push(part);
                }
            }
            let ends = compare_coordinates(a.bounds().1, b.bounds().1, cap)?;
            if ends != Greater {
                i += 1;
                a_holes = self.parts.get(i).map_or(&[], ExactPart::holes);
            }
            if ends != Less {
                j += 1;
                b_holes = other.parts.get(j).map_or(&[], ExactPart::holes);
            }
        }
        Ok((!parts.is_empty()).then_some(Self { parts }))
    }

    /// Set containment, without losing excluded points. The normalized
    /// intersection must have exactly the same members as `self`.
    pub fn is_subset(&self, other: &Self, cap: Option<u32>) -> Result<bool, ExactRealOrderError> {
        if self == other {
            return Ok(true);
        }
        Ok(self.meet(other, cap)?.as_ref() == Some(self))
    }

    /// Choose a dyadic from the first part with interior, avoiding any
    /// exclusions. If every part is a singleton, keep the first endpoint.
    pub fn witness(&self, cap: Option<u32>) -> Result<ExactReal, ExactRealOrderError> {
        for part in &self.parts {
            interrupt::check().map_err(ExactRealOrderError::Algebraic)?;
            if let Some(witness) = part.interior_witness(cap)? {
                return Ok(witness);
            }
        }
        Ok(self.parts[0]
            .bounds()
            .0
            .coordinate()
            .expect("singleton has a finite coordinate")
            .clone())
    }

    /// Project the whole union onto the integer lattice, keeping only
    /// integral holes. Precision refusal is not evidence of emptiness.
    pub fn integer_points(
        &self,
        cap: Option<u32>,
    ) -> Result<Option<IntegerSet>, ExactRealOrderError> {
        let mut parts = Vec::new();
        for part in &self.parts {
            interrupt::check().map_err(ExactRealOrderError::Algebraic)?;
            parts.extend(part.integer_part(cap)?);
        }
        Ok(RealSet::new(parts).and_then(|r| r.integer_points()))
    }

    /// Test membership by looking up the only part whose range could contain
    /// the point, then checking its openness and holes.
    pub fn contains(
        &self,
        point: &ExactReal,
        max_pi_bits: Option<u32>,
    ) -> Result<bool, ExactRealOrderError> {
        let (mut start, mut end) = (0, self.parts.len());
        while start < end {
            interrupt::check().map_err(ExactRealOrderError::Algebraic)?;
            let mid = start + (end - start) / 2;
            let before = match self.parts[mid].bounds().1 {
                Bound::NegInf => true,
                Bound::PosInf => false,
                Bound::Open(hi) | Bound::Closed(hi) => hi.compare(point, max_pi_bits)? == Less,
            };
            if before {
                start = mid + 1;
            } else {
                end = mid;
            }
        }
        match self.parts.get(start) {
            Some(part) => part.contains(point, max_pi_bits),
            None => Ok(false),
        }
    }
}

// Once the sweep passes a hole it cannot be needed by a later intersection.
// Include equal endpoints so the part constructor can open them.
fn take_holes<'a>(
    cursor: &mut &'a [ExactReal],
    lo: &ExactBound,
    hi: &ExactBound,
    cap: Option<u32>,
) -> Result<&'a [ExactReal], ExactRealOrderError> {
    let mut skip = 0;
    if let Some(lo) = lo.coordinate() {
        for hole in *cursor {
            interrupt::check().map_err(ExactRealOrderError::Algebraic)?;
            if hole.compare(lo, cap)? != Less {
                break;
            }
            skip += 1;
        }
    }
    let rest = &cursor[skip..];
    let take = if let Some(hi) = hi.coordinate() {
        let mut count = 0;
        for hole in rest {
            interrupt::check().map_err(ExactRealOrderError::Algebraic)?;
            if hole.compare(hi, cap)? == Greater {
                break;
            }
            count += 1;
        }
        count
    } else {
        rest.len()
    };
    let (selected, pending) = rest.split_at(take);
    *cursor = pending;
    Ok(selected)
}

fn sort_parts(
    mut parts: Vec<ExactPart>,
    cap: Option<u32>,
) -> Result<Vec<ExactPart>, ExactRealOrderError> {
    if parts.len() < 2 {
        return Ok(parts);
    }
    let tail = parts.split_off(parts.len() / 2);
    let mut left = sort_parts(parts, cap)?.into_iter().peekable();
    let mut right = sort_parts(tail, cap)?.into_iter().peekable();
    let mut out = Vec::with_capacity(left.len() + right.len());
    while let (Some(l), Some(r)) = (left.peek(), right.peek()) {
        interrupt::check().map_err(ExactRealOrderError::Algebraic)?;
        if l.compare_lower(r, cap)?.is_gt() {
            out.extend(right.next());
        } else {
            out.extend(left.next());
        }
    }
    out.extend(left);
    out.extend(right);
    Ok(out)
}

#[cfg(test)]
mod tests;
