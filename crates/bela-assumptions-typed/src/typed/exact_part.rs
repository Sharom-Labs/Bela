//! An exact interval with a finite set of excluded points.

use super::exact_interval::compare_coordinates;
use super::{
    Bound, ExactBound, ExactInterval, ExactReal, ExactRealOrderError, IntegerSet, Part, RealSet,
};
use std::cmp::Ordering::{self, Equal, Greater, Less};
use bela_core::interrupt;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ExactPart {
    interval: ExactInterval,
    holes: Vec<ExactReal>,
}

impl ExactPart {
    /// Exclusion of an included endpoint makes that endpoint open. Ignore
    /// outside exclusions and return `None` only for a proved empty part.
    pub fn new(
        lo: ExactBound,
        hi: ExactBound,
        holes: impl IntoIterator<Item = ExactReal>,
        max_pi_bits: Option<u32>,
    ) -> Result<Option<Self>, ExactRealOrderError> {
        let Some(interval) = ExactInterval::new(lo, hi, max_pi_bits)? else {
            return Ok(None);
        };
        Self::restrict_holes(interval, holes, false, max_pi_bits)
    }

    fn restrict_holes(
        mut interval: ExactInterval,
        holes: impl IntoIterator<Item = ExactReal>,
        already_sorted: bool,
        max_pi_bits: Option<u32>,
    ) -> Result<Option<Self>, ExactRealOrderError> {
        let (lo, hi) = interval.bounds();
        let (mut open_lo, mut open_hi) = (false, false);
        let mut inside = Vec::new();
        for hole in holes {
            check()?;
            if let Some(bound) = lo.coordinate() {
                match hole.compare(bound, max_pi_bits)? {
                    Less => continue,
                    Equal => {
                        open_lo |= lo.closed();
                        continue;
                    }
                    Greater => (),
                }
            }
            if let Some(bound) = hi.coordinate() {
                match hole.compare(bound, max_pi_bits)? {
                    Greater => continue,
                    Equal => {
                        open_hi |= hi.closed();
                        continue;
                    }
                    Less => (),
                }
            }
            inside.push(hole);
        }
        if open_lo || open_hi {
            let replace = |bound: &ExactBound, open| match bound {
                Bound::Closed(point) if open => Bound::Open(point.clone()),
                other => other.clone(),
            };
            let Some(opened) =
                ExactInterval::new(replace(lo, open_lo), replace(hi, open_hi), max_pi_bits)?
            else {
                return Ok(None);
            };
            interval = opened;
        }
        Ok(Some(Self {
            interval,
            holes: if already_sorted {
                inside
            } else {
                sort_and_dedup(inside, max_pi_bits)?
            },
        }))
    }

    pub fn contains(
        &self,
        point: &ExactReal,
        max_pi_bits: Option<u32>,
    ) -> Result<bool, ExactRealOrderError> {
        if !self.interval.contains(point, max_pi_bits)? {
            return Ok(false);
        }
        let (mut start, mut end) = (0, self.holes.len());
        while start < end {
            check()?;
            let mid = start + (end - start) / 2;
            match self.holes[mid].compare(point, max_pi_bits)? {
                Less => start = mid + 1,
                Equal => return Ok(false),
                Greater => end = mid,
            }
        }
        Ok(true)
    }

    pub(super) fn interval(&self) -> &ExactInterval {
        &self.interval
    }

    pub(super) fn bounds(&self) -> (&ExactBound, &ExactBound) {
        self.interval.bounds()
    }

    pub(super) fn holes(&self) -> &[ExactReal] {
        &self.holes
    }

    pub(super) fn interval_meet(
        &self,
        other: &Self,
        cap: Option<u32>,
    ) -> Result<Option<ExactInterval>, ExactRealOrderError> {
        self.interval.meet(&other.interval, cap)
    }

    pub(super) fn compare_lower(
        &self,
        other: &Self,
        cap: Option<u32>,
    ) -> Result<Ordering, ExactRealOrderError> {
        let (lo, other_lo) = (self.bounds().0, other.bounds().0);
        Ok(compare_coordinates(lo, other_lo, cap)?
            .then_with(|| other_lo.closed().cmp(&lo.closed())))
    }

    /// Join overlapping or touching parts, given that `self` comes first.
    /// Filling a hole in either input includes the point in the union.
    pub(super) fn join_sorted(
        &self,
        other: &Self,
        cap: Option<u32>,
    ) -> Result<Option<Self>, ExactRealOrderError> {
        let ((lo, hi), (other_lo, other_hi)) = (self.bounds(), other.bounds());
        let seam = compare_coordinates(hi, other_lo, cap)?;
        if seam == Less {
            return Ok(None);
        }
        let upper = compare_coordinates(hi, other_hi, cap)?
            .then_with(|| hi.closed().cmp(&other_hi.closed()));
        let selected_hi = if upper == Less { other_hi } else { hi };
        let mut holes = merge_holes(self.holes.iter().cloned(), other.holes.iter().cloned(), cap)?;
        if seam == Equal && !hi.closed() && !other_lo.closed() {
            let excluded = hi
                .coordinate()
                .expect("two nonempty intervals touch at a finite point");
            holes = merge_holes(holes.into_iter(), std::iter::once(excluded.clone()), cap)?;
        }
        let mut keep = Vec::new();
        for hole in holes {
            if !self.contains(&hole, cap)? && !other.contains(&hole, cap)? {
                keep.push(hole);
            }
        }
        let interval = ExactInterval::new(lo.clone(), selected_hi.clone(), cap)?
            .expect("a union includes its two nonempty inputs");
        Ok(Some(Self {
            interval,
            holes: keep,
        }))
    }

    /// Intersect two exact punctured intervals, merging the sorted holes in
    /// linear time. A hole can become an excluded endpoint of the result.
    pub fn meet(
        &self,
        other: &Self,
        max_pi_bits: Option<u32>,
    ) -> Result<Option<Self>, ExactRealOrderError> {
        let Some(interval) = self.interval_meet(other, max_pi_bits)? else {
            return Ok(None);
        };
        Self::exclude_merged(interval, &self.holes, &other.holes, max_pi_bits)
    }

    pub(super) fn exclude_merged(
        interval: ExactInterval,
        left: &[ExactReal],
        right: &[ExactReal],
        cap: Option<u32>,
    ) -> Result<Option<Self>, ExactRealOrderError> {
        let holes = merge_holes(left.iter().cloned(), right.iter().cloned(), cap)?;
        Self::restrict_holes(interval, holes, true, cap)
    }

    /// Find a dyadic member in the interior, if there is one.
    pub(super) fn interior_witness(
        &self,
        cap: Option<u32>,
    ) -> Result<Option<ExactReal>, ExactRealOrderError> {
        let (lo, hi) = self.bounds();
        if lo.closed() && hi.closed() && compare_coordinates(lo, hi, cap)? == Equal {
            return Ok(None);
        }
        // The first excluded point is strictly inside the interval. Any
        // point strictly before it and after the lower bound is included.
        if let Some(hole) = self.holes.first() {
            let cell = ExactInterval::new(lo.clone(), Bound::Open(hole.clone()), cap)?
                .expect("an interior hole is strictly above the lower bound");
            cell.witness(cap).map(Some)
        } else {
            self.interval.witness(cap).map(Some)
        }
    }

    /// On the integer lattice only the integral holes can exclude points.
    pub fn integer_points(
        &self,
        max_pi_bits: Option<u32>,
    ) -> Result<Option<IntegerSet>, ExactRealOrderError> {
        Ok(self
            .integer_part(max_pi_bits)?
            .and_then(|p| RealSet::new([p]))
            .and_then(|r| r.integer_points()))
    }

    pub(super) fn integer_part(
        &self,
        max_pi_bits: Option<u32>,
    ) -> Result<Option<Part>, ExactRealOrderError> {
        let (lo, hi) = self.interval.integer_bounds(max_pi_bits)?;
        let mut holes = Vec::new();
        for hole in &self.holes {
            check()?;
            if let Some(q) = hole.as_rational().filter(|q| q.is_integer()) {
                holes.push(q.clone());
            }
        }
        Ok(Part::new(lo, hi, holes))
    }
}

fn check() -> Result<(), ExactRealOrderError> {
    interrupt::check().map_err(ExactRealOrderError::Algebraic)
}

// A comparator can decline at the precision cap. An infallible sort with
// a placeholder ordering after failure would violate its total-order contract.
fn sort_and_dedup(
    mut xs: Vec<ExactReal>,
    max_pi_bits: Option<u32>,
) -> Result<Vec<ExactReal>, ExactRealOrderError> {
    if xs.len() <= 1 {
        return Ok(xs);
    }
    let right = xs.split_off(xs.len() / 2);
    merge_holes(
        sort_and_dedup(xs, max_pi_bits)?.into_iter(),
        sort_and_dedup(right, max_pi_bits)?.into_iter(),
        max_pi_bits,
    )
}

fn merge_holes(
    left: impl ExactSizeIterator<Item = ExactReal>,
    right: impl ExactSizeIterator<Item = ExactReal>,
    max_pi_bits: Option<u32>,
) -> Result<Vec<ExactReal>, ExactRealOrderError> {
    let (mut left, mut right) = (left.peekable(), right.peekable());
    let mut out = Vec::with_capacity(left.len() + right.len());
    while let (Some(a), Some(b)) = (left.peek(), right.peek()) {
        check()?;
        match a.compare(b, max_pi_bits)? {
            Less => out.extend(left.next()),
            Greater => out.extend(right.next()),
            Equal => {
                left.next();
                out.extend(right.next());
            }
        }
    }
    out.extend(left);
    out.extend(right);
    Ok(out)
}

#[cfg(test)]
mod tests;
