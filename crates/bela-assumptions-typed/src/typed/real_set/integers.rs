use super::{Bound, Part, RealSet};
use num_rational::BigRational;
use smallvec::SmallVec;
use std::cmp::Ordering;
use bela_core::{Result, interrupt};

/// A nonempty set on the integer lattice, represented by inclusive integer
/// ranges with integer holes. A gap of exactly one integer is stored as a hole;
/// larger gaps separate parts. Equality therefore compares sets, independent
/// of the original fractional bounds and noninteger holes.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct IntegerSet(RealSet);

/// The parity required of an integer witness.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Parity {
    Even,
    Odd,
}

impl Parity {
    fn matches(self, value: &BigRational) -> bool {
        debug_assert!(value.is_integer());
        value.numer().bit(0) == (self == Self::Odd)
    }
}

impl RealSet {
    /// Restrict this set to integers. `None` means no integer satisfies it,
    /// even if the original real set is nonempty.
    pub fn integer_points(&self) -> Option<IntegerSet> {
        let one = BigRational::from_integer(1.into());
        let mut parts = SmallVec::<[Part; 2]>::new();
        for part in self.parts.iter().filter_map(|part| round_part(part, &one)) {
            append_parts(&mut parts, part, &one);
        }
        (!parts.is_empty()).then_some(IntegerSet(RealSet { parts }))
    }
}

impl IntegerSet {
    /// A real interval carrier for intersections that will be restricted to
    /// integers again. Fractions in this carrier are not lattice members.
    pub(in super::super) fn carrier(&self) -> &RealSet {
        &self.0
    }

    /// Test membership without treating the space between two integers as
    /// part of the set.
    pub fn contains(&self, point: &BigRational) -> bool {
        point.is_integer() && self.0.contains(point)
    }

    /// An exact integer member, suitable for a witness of this refinement.
    /// Finite bounds are inclusive and are never holes after projection.
    pub fn witness(&self) -> BigRational {
        let first = &self.0.parts[0];
        match (&first.lo, &first.hi) {
            (Bound::Closed(n), _) | (_, Bound::Closed(n)) => n.clone(),
            _ => first.holes.first().map_or_else(
                || BigRational::from_integer(0.into()),
                |n| n - BigRational::from_integer(1.into()),
            ),
        }
    }

    /// Intersect two integer refinements. The real intersection can retain a
    /// range with no included integer, so project it again before returning.
    pub fn meet(&self, other: &Self) -> Option<Self> {
        self.0.meet(&other.0)?.integer_points()
    }

    /// Find an exact witness of the requested parity, or `None` when none
    /// can satisfy this refinement. The search visits parts and stored
    /// exclusions, not all integers in the covered ranges.
    pub fn parity_witness(&self, parity: Parity) -> Result<Option<BigRational>> {
        let one = BigRational::from_integer(1.into());
        let two = BigRational::from_integer(2.into());
        for part in &self.0.parts {
            interrupt::check()?;
            let Some(lo) = part.lo.coordinate() else {
                // This part is unbounded below. Stay strictly below its
                // first hole, or use the (included) upper bound if no holes.
                let mut n = if let Some(first) = part.holes.first() {
                    first - &one
                } else if let Some(hi) = part.hi.coordinate() {
                    hi.clone()
                } else {
                    BigRational::from_integer(0.into())
                };
                if !parity.matches(&n) {
                    n -= &one;
                }
                return Ok(Some(n));
            };
            let mut n = if parity.matches(lo) {
                lo.clone()
            } else {
                lo + &one
            };
            for hole in &part.holes {
                interrupt::check()?;
                match hole.cmp(&n) {
                    Ordering::Less => (),
                    Ordering::Equal => n += &two,
                    Ordering::Greater => break,
                }
            }
            if part.hi.coordinate().is_none_or(|hi| &n <= hi) {
                return Ok(Some(n));
            }
        }
        Ok(None)
    }
}

/// Split consecutive holes into gaps and join seams containing at most one
/// missing integer. Either operation can be needed after inward rounding.
fn append_parts(parts: &mut SmallVec<[Part; 2]>, part: Part, one: &BigRational) {
    let Part { mut lo, hi, holes } = part;
    let mut segment_holes = SmallVec::new();
    let mut holes = holes.into_iter().peekable();
    while let Some(first) = holes.next() {
        let mut last = first.clone();
        while holes.peek().is_some_and(|x| x == &(&last + one)) {
            last = holes.next().expect("consecutive hole was present");
        }
        if first == last {
            segment_holes.push(first);
        } else {
            append_segment(
                parts,
                Part {
                    lo,
                    hi: Bound::Closed(first - one),
                    holes: std::mem::take(&mut segment_holes),
                },
                one,
            );
            lo = Bound::Closed(last + one);
        }
    }
    append_segment(
        parts,
        Part {
            lo,
            hi,
            holes: segment_holes,
        },
        one,
    );
}

fn append_segment(parts: &mut SmallVec<[Part; 2]>, part: Part, one: &BigRational) {
    if let Some(last) = parts.last_mut()
        && let (Bound::Closed(hi), Bound::Closed(lo)) = (&last.hi, &part.lo)
    {
        let next = hi + one;
        if next == *lo || &next + one == *lo {
            if next != *lo {
                last.holes.push(next);
            }
            last.hi = part.hi;
            last.holes.extend(part.holes);
            return;
        }
    }
    parts.push(part);
}

fn round_part(part: &Part, one: &BigRational) -> Option<Part> {
    let mut lo = match &part.lo {
        Bound::Open(x) if x.is_integer() => Bound::Closed(x + one),
        Bound::Open(x) | Bound::Closed(x) => Bound::Closed(x.ceil()),
        bound => bound.clone(),
    };
    let mut hi = match &part.hi {
        Bound::Open(x) if x.is_integer() => Bound::Closed(x - one),
        Bound::Open(x) | Bound::Closed(x) => Bound::Closed(x.floor()),
        bound => bound.clone(),
    };
    if lo.compare_coordinate(&hi) == Ordering::Greater {
        return None;
    }
    // Interior real holes can land directly on a rounded endpoint. Strip
    // consecutive excluded integers there rather than leaving an open bound.
    let holes = part.holes.iter().filter(|x| x.is_integer());
    if let Bound::Closed(x) = &mut lo {
        for hole in holes.clone() {
            match hole.cmp(x) {
                Ordering::Less => (),
                Ordering::Equal => *x += one,
                Ordering::Greater => break,
            }
        }
    }
    if let Bound::Closed(x) = &mut hi {
        for hole in holes.clone().rev() {
            match hole.cmp(x) {
                Ordering::Greater => (),
                Ordering::Equal => *x -= one,
                Ordering::Less => break,
            }
        }
    }
    if lo.compare_coordinate(&hi) == Ordering::Greater {
        return None;
    }
    let holes = holes
        .filter(|x| {
            lo.compare_point(x) == Ordering::Less && hi.compare_point(x) == Ordering::Greater
        })
        .cloned()
        .collect();
    Some(Part { lo, hi, holes })
}
