//! Engine representation of logarithmic gains and referenced levels. These
//! are not linear multipliers. In particular a decibel does not by itself
//! say whether its linear ratio is a ratio of powers or of field amplitudes.
//! Native constructors and operation bindings await API approval in T0563.

use bela_core::assume::{Fact, ask};
use bela_core::dimension::units::{dimension, require_compatible_kinds, temperature_class};
use bela_core::{Context, Error, Expr, Func, Result};

use super::si::coherent_magnitude;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LogUnit {
    Bel,
    Decibel,
    Neper,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RatioBasis {
    Power,
    Field,
}

/// `magnitude` is a real number in the specified logarithmic unit.
/// A reference, when present, is a strictly positive linear quantity.
#[derive(Clone, Debug)]
pub struct Level {
    unit: LogUnit,
    basis: RatioBasis,
    magnitude: Expr,
    reference: Option<Expr>,
}

impl LogUnit {
    fn multiplier(self, basis: RatioBasis) -> i64 {
        match (self, basis) {
            (Self::Bel, RatioBasis::Power) | (Self::Neper, RatioBasis::Field) => 1,
            (Self::Bel, RatioBasis::Field) | (Self::Neper, RatioBasis::Power) => 2,
            (Self::Decibel, RatioBasis::Power) => 10,
            (Self::Decibel, RatioBasis::Field) => 20,
        }
    }

    /// Natural log of the linear ratio corresponding to one unit.
    fn log_step(self, cx: &Context, basis: RatioBasis) -> Result<Expr> {
        let radix_log = match self {
            Self::Neper => cx.one(),
            Self::Bel | Self::Decibel => cx.func(Func::Log, &[cx.integer(10)])?,
        };
        match self {
            Self::Neper => cx.mul([radix_log, cx.integer(self.multiplier(basis))]),
            _ => cx.div(&radix_log, &cx.integer(self.multiplier(basis))),
        }
    }
}

impl Level {
    pub fn new(
        cx: &Context,
        unit: LogUnit,
        basis: RatioBasis,
        magnitude: Expr,
        reference: Option<Expr>,
    ) -> Result<Self> {
        cx.check(&magnitude)?;
        if magnitude.has_units() || ask(&magnitude, Fact::Real) != Some(true) {
            return Err(Error::InvalidArgument(
                "a logarithmic magnitude must be a real scalar".into(),
            ));
        }
        if let Some(reference) = &reference {
            positive_magnitude(cx, reference)?;
        }
        Ok(Self {
            unit,
            basis,
            magnitude,
            reference,
        })
    }

    pub fn from_linear(
        cx: &Context,
        unit: LogUnit,
        basis: RatioBasis,
        linear: &Expr,
        reference: Option<Expr>,
    ) -> Result<Self> {
        let value = positive_magnitude(cx, linear)?;
        let ratio = if let Some(reference) = &reference {
            let base = positive_magnitude(cx, reference)?;
            dimension(linear)?.require_same(&dimension(reference)?)?;
            require_compatible_kinds(linear, reference)?;
            if let (Some(l), Some(r)) = (temperature_class(linear), temperature_class(reference))
                && l != r
            {
                return Err(Error::InvalidArgument(
                    "cannot take a logarithmic ratio of a temperature and a temperature difference"
                        .into(),
                ));
            }
            cx.div(&value, &base)?
        } else {
            // A gain is a scalar ratio, not a dimensionless physical kind.
            require_compatible_kinds(linear, &cx.one())?;
            if linear.has_units() {
                dimension(linear)?.require_same(&dimension(&cx.one())?)?;
            }
            value
        };
        let multiplier = cx.integer(unit.multiplier(basis));
        let magnitude = match unit {
            LogUnit::Neper => cx.div(&cx.func(Func::Log, &[ratio])?, &multiplier)?,
            LogUnit::Bel | LogUnit::Decibel => {
                cx.mul([multiplier, cx.func(Func::Log, &[ratio, cx.integer(10)])?])?
            }
        };
        Self::new(cx, unit, basis, magnitude, reference)
    }

    pub fn magnitude(&self) -> &Expr {
        &self.magnitude
    }

    pub fn reference(&self) -> Option<&Expr> {
        self.reference.as_ref()
    }

    pub fn in_unit(&self, cx: &Context, unit: LogUnit) -> Result<Self> {
        cx.check(&self.magnitude)?;
        if unit == self.unit {
            return Ok(self.clone());
        }
        let ratio = cx.div(
            &self.unit.log_step(cx, self.basis)?,
            &unit.log_step(cx, self.basis)?,
        )?;
        let magnitude = cx.mul([self.magnitude.clone(), ratio])?;
        Self::new(cx, unit, self.basis, magnitude, self.reference.clone())
    }

    pub fn to_linear(&self, cx: &Context) -> Result<Expr> {
        let multiplier = cx.integer(self.unit.multiplier(self.basis));
        let ratio = match self.unit {
            LogUnit::Neper => {
                cx.func(Func::Exp, &[cx.mul([self.magnitude.clone(), multiplier])?])?
            }
            LogUnit::Bel | LogUnit::Decibel => {
                cx.pow(&cx.integer(10), &cx.div(&self.magnitude, &multiplier)?)?
            }
        };
        if let Some(reference) = &self.reference {
            cx.mul([ratio, reference.clone()])
        } else {
            Ok(ratio)
        }
    }

    pub fn checked_add(&self, cx: &Context, other: &Self) -> Result<Self> {
        if self.reference.is_some() && other.reference.is_some() {
            return Err(Error::InvalidArgument(
                "cannot add two logarithmic levels; add a gain to a level".into(),
            ));
        }
        if self.basis != other.basis {
            return Err(Error::InvalidArgument(
                "logarithmic power and field ratios need an explicit correspondence".into(),
            ));
        }
        let (left, right) = if other.reference.is_some() {
            (other, self)
        } else {
            (self, other)
        };
        let converted = right.in_unit(cx, left.unit)?;
        let magnitude = cx.add([left.magnitude.clone(), converted.magnitude])?;
        Self::new(cx, left.unit, left.basis, magnitude, left.reference.clone())
    }
}

fn positive_magnitude(cx: &Context, e: &Expr) -> Result<Expr> {
    cx.check(e)?;
    dimension(e)?;
    let value = coherent_magnitude(cx, e)?;
    if ask(&value, Fact::Positive) != Some(true) {
        return Err(Error::InvalidArgument(
            "a logarithmic ratio needs strictly positive real quantities".into(),
        ));
    }
    Ok(value)
}

#[cfg(test)]
mod tests;
