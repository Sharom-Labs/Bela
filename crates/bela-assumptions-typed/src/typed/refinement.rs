use super::{Bound, IntegerSet, Part, RealSet};
use num_rational::BigRational;

/// The finite ordered portion of the sort chain. `Nat` includes zero.
/// Complex and extended sorts do not use this real interval carrier.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OrderedSort {
    Nat,
    Int,
    Rat,
    Real,
}

/// The constraints have no common point in the resulting sort.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EmptyRefinement;

/// Which signs are inhabited, not an independent set of assumptions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PossibleSigns {
    pub negative: bool,
    pub zero: bool,
    pub positive: bool,
}

/// A nonempty rational-bounded refinement. The only way to constrain one
/// is by intersection; narrowing to an integer sort rounds endpoints and
/// removes noninteger holes before the value becomes observable.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct OrderedRefinement {
    sort: OrderedSort,
    values: Values,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Values {
    Dense(RealSet),
    Lattice(IntegerSet),
}

impl OrderedRefinement {
    /// The sort without any extra assumptions.
    pub fn unrestricted(sort: OrderedSort) -> Self {
        Self::from_constraint(sort, ray(Bound::NegInf)).expect("ordered sorts are nonempty")
    }

    /// Meet the whole sort with a real interval constraint.
    pub fn from_constraint(sort: OrderedSort, mut set: RealSet) -> Result<Self, EmptyRefinement> {
        if sort == OrderedSort::Nat {
            set = set
                .meet(&ray(Bound::Closed(zero())))
                .ok_or(EmptyRefinement)?;
        }
        let values = match sort {
            OrderedSort::Nat | OrderedSort::Int => {
                Values::Lattice(set.integer_points().ok_or(EmptyRefinement)?)
            }
            OrderedSort::Rat | OrderedSort::Real => Values::Dense(set),
        };
        Ok(Self { sort, values })
    }

    pub fn sort(&self) -> OrderedSort {
        self.sort
    }

    /// Intersect in the smaller common sort, rejecting a contradiction.
    pub fn meet(&self, other: &Self) -> Result<Self, EmptyRefinement> {
        let set = self
            .carrier()
            .meet(other.carrier())
            .ok_or(EmptyRefinement)?;
        Self::from_constraint(self.sort.min(other.sort), set)
    }

    /// Exact membership for rational test points. A fraction never belongs
    /// to an integer refinement, even when it is inside its real carrier.
    pub fn contains_rational(&self, point: &BigRational) -> bool {
        match &self.values {
            Values::Dense(set) => set.contains(point),
            Values::Lattice(set) => set.contains(point),
        }
    }

    /// Read sign information from the set, including excluded zero.
    pub fn possible_signs(&self) -> PossibleSigns {
        let parts = self.carrier().parts();
        let lower = parts[0].lower();
        let upper = parts.last().expect("nonempty refinement").upper();
        let zero = zero();
        PossibleSigns {
            negative: match lower {
                Bound::NegInf => true,
                Bound::Open(x) | Bound::Closed(x) => x < &zero,
                Bound::PosInf => false,
            },
            zero: self.contains_rational(&zero),
            positive: match upper {
                Bound::PosInf => true,
                Bound::Open(x) | Bound::Closed(x) => x > &zero,
                Bound::NegInf => false,
            },
        }
    }

    fn carrier(&self) -> &RealSet {
        match &self.values {
            Values::Dense(set) => set,
            Values::Lattice(set) => set.carrier(),
        }
    }
}

fn ray(lower: Bound) -> RealSet {
    RealSet::new(Part::new(lower, Bound::PosInf, [])).expect("nonempty ray")
}

fn zero() -> BigRational {
    BigRational::from_integer(0.into())
}

#[cfg(test)]
mod tests;
