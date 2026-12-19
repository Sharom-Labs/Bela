//! Exact product dimensions, separate from unit scales and quantity kinds.
//!
//! An untagged dimensionless value can be multiplied into any system. A
//! nonzero power vector belongs to exactly one ordered basis; equal vector
//! components in different systems do not justify a unit conversion.

use std::fmt;

use num_rational::BigRational;
use num_traits::{One, Zero};

use crate::{Error, Result};

/// An ordered basis for dimensions. This does not identify a module of
/// units: metres and inches, for example, use the same SI basis.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
#[non_exhaustive]
pub enum DimensionSystem {
    Si,
}

impl DimensionSystem {
    /// Base units in exponent-vector order: length, mass, time, electric
    /// current, temperature, amount of substance and luminous intensity.
    pub const fn basis(self) -> &'static [&'static str] {
        match self {
            Self::Si => &["m", "kg", "s", "A", "K", "mol", "cd"],
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Hash)]
struct Powers {
    system: DimensionSystem,
    exponents: Box<[BigRational]>,
}

/// A dimension is an exact product of rational powers of base dimensions.
/// A zero vector is stored canonically as dimensionless. Distinctions such
/// as angle versus a pure ratio belong to the quantity kind, not here.
#[derive(Clone, Debug, Eq, PartialEq, Hash)]
pub struct Dimension(Option<Powers>);

impl Dimension {
    pub const DIMENSIONLESS: Self = Self(None);

    pub fn new(system: DimensionSystem, exponents: Box<[BigRational]>) -> Result<Self> {
        if exponents.len() != system.basis().len() {
            return Err(Error::InvalidArgument(format!(
                "the {system:?} basis needs {} dimension exponents, got {}",
                system.basis().len(),
                exponents.len()
            )));
        }
        Ok(Self::from_powers(system, exponents))
    }

    fn from_powers(system: DimensionSystem, exponents: Box<[BigRational]>) -> Self {
        if exponents.iter().all(Zero::is_zero) {
            Self::DIMENSIONLESS
        } else {
            Self(Some(Powers { system, exponents }))
        }
    }

    pub fn powers(&self) -> Option<(DimensionSystem, &[BigRational])> {
        self.0.as_ref().map(|p| (p.system, p.exponents.as_ref()))
    }

    pub fn require_same(&self, other: &Self) -> Result<()> {
        if self == other {
            Ok(())
        } else {
            Err(Error::InvalidArgument(format!(
                "incompatible dimensions: {self} and {other}"
            )))
        }
    }

    pub fn multiply(&self, other: &Self) -> Result<Self> {
        self.combine(other, false)
    }

    pub fn divide(&self, other: &Self) -> Result<Self> {
        self.combine(other, true)
    }

    fn combine(&self, other: &Self, subtract: bool) -> Result<Self> {
        match (&self.0, &other.0) {
            (_, None) => Ok(self.clone()),
            (None, Some(_)) if subtract => Ok(other.power(&(-BigRational::one()))),
            (None, Some(_)) => Ok(other.clone()),
            (Some(a), Some(b)) if a.system != b.system => Err(Error::InvalidArgument(format!(
                "cannot combine different dimension systems: {:?} and {:?}",
                a.system, b.system
            ))),
            (Some(a), Some(b)) => Ok(Self::from_powers(
                a.system,
                a.exponents
                    .iter()
                    .zip(&b.exponents)
                    .map(|(x, y)| if subtract { x - y } else { x + y })
                    .collect(),
            )),
        }
    }

    pub fn power(&self, exponent: &BigRational) -> Self {
        match &self.0 {
            _ if exponent.is_zero() => Self::DIMENSIONLESS,
            None => Self::DIMENSIONLESS,
            Some(p) => Self::from_powers(
                p.system,
                p.exponents.iter().map(|power| power * exponent).collect(),
            ),
        }
    }
}

impl fmt::Display for Dimension {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Some(powers) = &self.0 else {
            return f.write_str("dimensionless");
        };
        let mut separator = "";
        for (axis, power) in powers.system.basis().iter().zip(&powers.exponents) {
            if !power.is_zero() {
                write!(f, "{separator}{axis}")?;
                if !power.is_one() {
                    write!(f, "^({power})")?;
                }
                separator = "·";
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;

pub mod units;
