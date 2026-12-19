use num_bigint::BigInt;
use num_rational::BigRational;
use smallvec::SmallVec;
use std::cmp::Ordering::{self, Equal, Greater, Less};
use bela_core::{Result, interrupt};

mod integers;
pub use integers::{IntegerSet, Parity};

/// An endpoint on the real line. Infinities are always excluded.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Bound<T = BigRational> {
    NegInf,
    Open(T),
    Closed(T),
    PosInf,
}

impl<T> Bound<T> {
    pub(super) fn coordinate(&self) -> Option<&T> {
        match self {
            Self::Open(x) | Self::Closed(x) => Some(x),
            Self::NegInf | Self::PosInf => None,
        }
    }

    pub(super) fn closed(&self) -> bool {
        matches!(self, Self::Closed(_))
    }
}

impl Bound {
    fn compare_coordinate(&self, other: &Self) -> Ordering {
        match (self, other) {
            (Self::NegInf, Self::NegInf) | (Self::PosInf, Self::PosInf) => Equal,
            (Self::NegInf, _) | (_, Self::PosInf) => Less,
            (Self::PosInf, _) | (_, Self::NegInf) => Greater,
            (Self::Open(a) | Self::Closed(a), Self::Open(b) | Self::Closed(b)) => a.cmp(b),
        }
    }

    fn compare_point(&self, point: &BigRational) -> Ordering {
        match self {
            Self::NegInf => Less,
            Self::PosInf => Greater,
            Self::Open(x) | Self::Closed(x) => x.cmp(point),
        }
    }

    fn compare_lower(&self, other: &Self) -> Ordering {
        self.compare_coordinate(other)
            .then_with(|| other.closed().cmp(&self.closed()))
    }

    fn compare_upper(&self, other: &Self) -> Ordering {
        self.compare_coordinate(other)
            .then_with(|| self.closed().cmp(&other.closed()))
    }
}

/// A nonempty interval minus finitely many strictly interior points.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Part {
    lo: Bound,
    hi: Bound,
    holes: SmallVec<[BigRational; 2]>,
}

impl Part {
    /// Construct the interval between `lo` and `hi`, with the given points
    /// removed. An endpoint hole opens that end; outside points have no effect.
    /// An empty interval is `None` (including an interval with equal open ends).
    pub fn new(lo: Bound, hi: Bound, holes: impl IntoIterator<Item = BigRational>) -> Option<Self> {
        let mut holes: SmallVec<[_; 2]> = holes.into_iter().collect();
        holes.sort_unstable();
        holes.dedup();
        Self::from_sorted_holes(lo, hi, holes)
    }

    fn from_sorted_holes(
        mut lo: Bound,
        mut hi: Bound,
        mut holes: SmallVec<[BigRational; 2]>,
    ) -> Option<Self> {
        if let Bound::Closed(x) = &lo
            && holes.binary_search(x).is_ok()
        {
            lo = Bound::Open(x.clone());
        }
        if let Bound::Closed(x) = &hi
            && holes.binary_search(x).is_ok()
        {
            hi = Bound::Open(x.clone());
        }
        match lo.compare_coordinate(&hi) {
            Less => (),
            Equal if lo.closed() && hi.closed() => (),
            _ => return None,
        }
        holes.retain(|x| lo.compare_point(x) == Less && hi.compare_point(x) == Greater);
        Some(Self { lo, hi, holes })
    }

    pub fn lower(&self) -> &Bound {
        &self.lo
    }

    pub fn upper(&self) -> &Bound {
        &self.hi
    }

    pub fn holes(&self) -> &[BigRational] {
        &self.holes
    }

    /// Exact membership for a rational point.
    pub fn contains(&self, point: &BigRational) -> bool {
        let lo = self.lo.compare_point(point);
        let hi = self.hi.compare_point(point);
        (lo == Less || (lo == Equal && self.lo.closed()))
            && (hi == Greater || (hi == Equal && self.hi.closed()))
            && self.holes.binary_search(point).is_err()
    }

    /// Union of overlapping or touching parts, leaving no noncanonical seam.
    fn join(&self, next: &Self) -> Option<Self> {
        let seam = self.hi.compare_coordinate(&next.lo);
        if seam == Less {
            return None;
        }
        let lo = &self.lo;
        let hi = std::cmp::max_by(&self.hi, &next.hi, |a, b| a.compare_upper(b));
        let mut holes = merge_holes(&self.holes, &next.holes);
        // A join introduces a new candidate hole only where both open ends
        // meet. An overlapping part can instead fill an old hole.
        if seam == Equal && !self.hi.closed() && !next.lo.closed() {
            let point = next
                .lo
                .coordinate()
                .expect("touching parts meet at a finite point");
            if let Err(i) = holes.binary_search(point) {
                holes.insert(i, point.clone());
            }
        }
        holes.retain(|x| !self.contains(x) && !next.contains(x));
        Some(Self {
            lo: lo.clone(),
            hi: hi.clone(),
            holes,
        })
    }

    fn intersect(
        &self,
        other: &Self,
        a_holes: &mut &[BigRational],
        b_holes: &mut &[BigRational],
    ) -> Option<Self> {
        let lo = std::cmp::max_by(&self.lo, &other.lo, |a, b| a.compare_lower(b));
        let hi = std::cmp::min_by(&self.hi, &other.hi, |a, b| a.compare_upper(b));
        if lo.compare_coordinate(hi) == Greater {
            return None;
        }
        let holes = merge_holes(take_holes(a_holes, lo, hi), take_holes(b_holes, lo, hi));
        Self::from_sorted_holes(lo.clone(), hi.clone(), holes)
    }
}

fn merge_holes(a: &[BigRational], b: &[BigRational]) -> SmallVec<[BigRational; 2]> {
    let (mut i, mut j) = (0, 0);
    let mut out = SmallVec::new();
    while let (Some(x), Some(y)) = (a.get(i), b.get(j)) {
        match x.cmp(y) {
            Less => {
                out.push(x.clone());
                i += 1;
            }
            Equal => {
                out.push(x.clone());
                i += 1;
                j += 1;
            }
            Greater => {
                out.push(y.clone());
                j += 1;
            }
        }
    }
    out.extend(a[i..].iter().chain(&b[j..]).cloned());
    out
}

// Do not re-scan the holes of a wide part as many smaller parts overlap it.
fn take_holes<'a>(cursor: &mut &'a [BigRational], lo: &Bound, hi: &Bound) -> &'a [BigRational] {
    let skip = cursor
        .iter()
        .take_while(|x| lo.compare_point(x) == Greater)
        .count();
    let remaining = &cursor[skip..];
    let take = remaining
        .iter()
        .take_while(|x| hi.compare_point(x) != Less)
        .count();
    let (selected, pending) = remaining.split_at(take);
    *cursor = pending;
    selected
}

/// A nonempty finite union of rational-bounded intervals with holes. Parts
/// are sorted and never touch. Two open intervals that touch are represented
/// as one part with a hole, so equality of values is equality of sets.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct RealSet {
    parts: SmallVec<[Part; 2]>,
}

/// The shape budget either keeps the exact set as a refinement or uses
/// its convex hull. In the latter case the original constraint must also
/// be retained as a general condition: membership in the hull alone does
/// not prove membership in the original set.
#[derive(Clone, Debug)]
pub enum CappedRealSet<'a> {
    Exact(&'a RealSet),
    Hull { hull: Part, original: &'a RealSet },
}

impl RealSet {
    /// Form the union of the supplied parts, normalizing overlap and seams.
    pub fn new(parts: impl IntoIterator<Item = Part>) -> Option<Self> {
        let mut parts: SmallVec<[_; 2]> = parts.into_iter().collect();
        parts.sort_unstable_by(|a, b| a.lo.compare_lower(&b.lo));
        let mut normalized = SmallVec::<[Part; 2]>::new();
        for part in parts {
            if let Some(last) = normalized.last_mut()
                && let Some(joint) = last.join(&part)
            {
                *last = joint;
            } else {
                normalized.push(part);
            }
        }
        (!normalized.is_empty()).then_some(Self { parts: normalized })
    }

    pub fn parts(&self) -> &[Part] {
        &self.parts
    }

    /// The least interval containing the set; does not retain interior holes.
    pub fn hull(&self) -> Part {
        Part {
            lo: self.parts[0].lo.clone(),
            hi: self.parts.last().expect("nonempty real set").hi.clone(),
            holes: SmallVec::new(),
        }
    }

    /// Apply budgets to the number of parts and to the total number of
    /// holes in the normalized set. `None` means no limit. The fallback
    /// always keeps one hull, even when the part budget is zero.
    pub fn cap_shape(
        &self,
        max_parts: Option<u32>,
        max_holes: Option<u32>,
    ) -> Result<CappedRealSet<'_>> {
        let fallback = || CappedRealSet::Hull {
            hull: self.hull(),
            original: self,
        };
        if max_parts.is_some_and(|cap| self.parts.len() > cap as usize) {
            return Ok(fallback());
        }
        if let Some(cap) = max_holes {
            let mut remaining = cap as usize;
            for part in &self.parts {
                interrupt::check()?;
                let Some(next) = remaining.checked_sub(part.holes.len()) else {
                    return Ok(fallback());
                };
                remaining = next;
            }
        }
        Ok(CappedRealSet::Exact(self))
    }

    pub fn contains(&self, point: &BigRational) -> bool {
        let i = self
            .parts
            .partition_point(|p| p.hi.compare_point(point) == Less);
        self.parts.get(i).is_some_and(|p| p.contains(point))
    }

    /// Pick an exact member. Prefer a dyadic inside the first part with
    /// nonempty interior; if every part is a singleton, take the first.
    pub fn rational_witness(&self) -> Result<BigRational> {
        for part in &self.parts {
            interrupt::check()?;
            if part.lo.compare_coordinate(&part.hi) != Less {
                continue;
            }
            // The first hole, if any, is strictly interior. A point before
            // it suffices, irrespective of how many more holes there are.
            let hi = part.holes.first().or_else(|| part.hi.coordinate());
            return Ok(match (part.lo.coordinate(), hi) {
                (Some(lo), Some(hi)) => strict_dyadic_between(lo, hi),
                (Some(lo), None) => lo.floor() + BigInt::from(1),
                (None, Some(hi)) => hi.ceil() - BigInt::from(1),
                (None, None) => BigRational::from_integer(0.into()),
            });
        }
        Ok(self.parts[0]
            .lo
            .coordinate()
            .expect("finite singleton")
            .clone())
    }

    /// Intersect sorted parts without a Cartesian product. Return `None`
    /// for a contradiction. An intersection cannot invent touching parts:
    /// each gap between consecutive results comes from at least one input.
    pub fn meet(&self, other: &Self) -> Option<Self> {
        let mut parts = SmallVec::new();
        let (mut i, mut j) = (0, 0);
        let (mut a_holes, mut b_holes) = (self.parts[0].holes(), other.parts[0].holes());
        while let (Some(a), Some(b)) = (self.parts.get(i), other.parts.get(j)) {
            if let Some(part) = a.intersect(b, &mut a_holes, &mut b_holes) {
                parts.push(part);
            }
            let order = a.hi.compare_upper(&b.hi);
            if order != Greater {
                i += 1;
                a_holes = self.parts.get(i).map_or(&[], Part::holes);
            }
            if order != Less {
                j += 1;
                b_holes = other.parts.get(j).map_or(&[], Part::holes);
            }
        }
        (!parts.is_empty()).then_some(Self { parts })
    }
}

fn strict_dyadic_between(lo: &BigRational, hi: &BigRational) -> BigRational {
    let width = hi - lo;
    // With this grid scale, width * scale > 1, using only the bit
    // lengths of the positive numerator and denominator of the width.
    let bits = (width.denom().bits() + 1).saturating_sub(width.numer().bits());
    let scale = BigInt::from(1) << bits;
    let index = (lo * &scale).floor().to_integer() + 1;
    BigRational::new(index, scale)
}

#[cfg(test)]
mod tests;
