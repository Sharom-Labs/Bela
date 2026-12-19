//! Turn a symbolic truncation into an independently certified approximation.
use std::collections::HashMap;

use bela_ball::Precision;
use bela_ball_eval::{Ball, Dyadic, Failure, evaluate_bound_at, taylor_remainder};
use bela_core::{Context, Expr};

use super::{Expansion, Family};

/// An outward enclosure of a requested component, plus enclosures of known
/// members (needed to *disprove* accuracy, not just fail to prove it).
#[derive(Clone)]
pub struct Component {
    pub interval: Ball,
    pub samples: Vec<Ball>,
}

#[derive(Clone)]
pub struct Bounds {
    pub absolute: Dyadic,
    pub relative: Option<Dyadic>,
}

impl Bounds {
    pub(super) fn join(self, other: Self) -> bela_ball_eval::Result<Self> {
        fn max(a: Dyadic, b: Dyadic) -> bela_ball_eval::Result<Dyadic> {
            Ok(if a.compare(&b)?.is_lt() { b } else { a })
        }
        Ok(Self {
            absolute: max(self.absolute, other.absolute)?,
            relative: match (self.relative, other.relative) {
                (Some(a), Some(b)) => Some(max(a, b)?),
                _ => None,
            },
        })
    }
}

/// The target is an enclosure, so proof uses its lower endpoint and a
/// counterexample must exceed its upper endpoint.
pub struct Target {
    pub relative: bool,
    pub threshold: Ball,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Miss {
    PossibleZero,
    Witness,
    Undecided,
}

pub struct Certificate<'a> {
    family: &'a Family,
    fixed: &'a HashMap<Expr, Ball>,
    original: Expr,
    residual: Expr,
    degree: usize,
    p: Precision,
}

impl<'a> Certificate<'a> {
    pub fn new(
        c: &Context,
        family: &'a Family,
        expansion: &Expansion,
        fixed: &'a HashMap<Expr, Ball>,
        bits: u32,
    ) -> bela_ball_eval::Result<Self> {
        // Keep the original tree and the proposed polynomial separate: a
        // cancellation or a rounded Float from symbolic evaluation must
        // never make a numerical proof look better than it actually is.
        let original = family
            .numeric_embedding(c, &family.source)
            .map_err(|_| Failure::Unsupported("cannot enclose the original family"))?;
        let polynomial = if matches!(family.small.node(), bela_core::Node::Symbol(_)) {
            family
                .numeric_embedding(c, &expansion.terms)
                .map_err(|_| Failure::Unsupported("cannot enclose the returned polynomial"))?
        } else {
            expansion.polynomial.clone()
        };
        let residual = c.raw_add(vec![
            original.clone(),
            c.raw_mul(vec![c.int_(-1), polynomial]),
        ]);
        Ok(Self {
            family,
            fixed,
            original,
            residual,
            degree: expansion.up_to,
            p: Precision::new(bits)?,
        })
    }

    fn at(&self, e: &Expr, interval: &Ball) -> bela_ball_eval::Result<Ball> {
        let mut bindings = self.fixed.clone();
        bindings.insert(self.family.parameter.clone(), interval.clone());
        evaluate_bound_at(e, &bindings, self.p.bits())
    }

    fn bound(&self, interval: &Ball) -> bela_ball_eval::Result<Bounds> {
        // Independently enclose the original value (and check its domain).
        let exact = self.at(&self.original, interval)?.abs()?;
        let direct = self.at(&self.residual, interval)?.abs()?.bounds()?.1;
        let absolute = match taylor_remainder(
            &self.residual,
            &self.family.parameter,
            interval,
            self.fixed,
            self.degree,
            self.p.bits(),
        )
        .and_then(|b| Ok(b.abs()?.bounds()?.1))
        {
            Ok(taylor) if taylor.compare(&direct)?.is_lt() => taylor,
            _ => direct,
        };
        let lower = exact.bounds()?.0;
        let relative = if lower.is_zero() {
            None
        } else {
            Some(
                Ball::exact(absolute.clone())
                    .div(&Ball::exact(lower), self.p)?
                    .bounds()?
                    .1,
            )
        };
        Ok(Bounds { absolute, relative })
    }

    fn witness(&self, at: &Ball, target: &Target) -> bela_ball_eval::Result<bool> {
        let error = self.at(&self.residual, at)?.abs()?;
        let error = if target.relative {
            error.div(&self.at(&self.original, at)?.abs()?, self.p)?
        } else {
            error
        };
        Ok(error
            .bounds()?
            .0
            .compare(&target.threshold.bounds()?.1)?
            .is_gt())
    }

    pub fn cover(&self, components: &[Component], target: Option<&Target>) -> Result<Bounds, Miss> {
        if target.is_some_and(|t| t.relative) {
            let mut budget = 96usize;
            for part in components {
                self.separated(&part.interval, 0, &mut budget)?;
            }
        }
        if let Some(t) = target
            && components
                .iter()
                .flat_map(|c| &c.samples)
                .any(|x| self.witness(x, t).unwrap_or(false))
        {
            return Err(Miss::Witness);
        }
        let mut budget = 96usize;
        let mut result = None::<Bounds>;
        for part in components {
            let b = self.cover_part(&part.interval, target, &mut budget, 0)?;
            result = Some(match result {
                None => b,
                Some(result) => result.join(b).map_err(|_| Miss::Undecided)?,
            });
        }
        result.ok_or(Miss::Undecided)
    }

    fn separated(&self, interval: &Ball, depth: usize, budget: &mut usize) -> Result<(), Miss> {
        *budget = budget.checked_sub(1).ok_or(Miss::PossibleZero)?;
        if let Ok(abs) = self
            .at(&self.original, interval)
            .and_then(|b| Ok(b.abs()?.bounds()?.0))
            && !abs.is_zero()
        {
            return Ok(());
        }
        if depth == 8 || interval.is_exact() {
            return Err(Miss::PossibleZero);
        }
        let (a, b) = halves(interval).map_err(|_| Miss::PossibleZero)?;
        self.separated(&a, depth + 1, budget)?;
        self.separated(&b, depth + 1, budget)
    }

    fn cover_part(
        &self,
        interval: &Ball,
        target: Option<&Target>,
        budget: &mut usize,
        depth: usize,
    ) -> Result<Bounds, Miss> {
        *budget = budget.checked_sub(1).ok_or(Miss::Undecided)?;
        let mut miss = Miss::Undecided;
        if let Ok(b) = self.bound(interval) {
            let Some(t) = target else {
                return Ok(b);
            };
            let actual = if t.relative {
                b.relative.as_ref()
            } else {
                Some(&b.absolute)
            };
            if let Some(actual) = actual {
                if actual
                    .compare(&t.threshold.bounds().map_err(|_| Miss::Undecided)?.0)
                    .is_ok_and(|x| !x.is_gt())
                {
                    return Ok(b);
                }
            } else {
                miss = Miss::PossibleZero;
            }
        }
        if depth == 8 || interval.is_exact() || *budget < 2 {
            return Err(miss);
        }
        let (left, right) = halves(interval).map_err(|_| Miss::Undecided)?;
        let a = self.cover_part(&left, target, budget, depth + 1)?;
        let b = self.cover_part(&right, target, budget, depth + 1)?;
        a.join(b).map_err(|_| Miss::Undecided)
    }

    /// Find a conservative near-zero region, considering both signs when
    /// permitted. Bounded dyadic subdivision is a discovery procedure, not
    /// evidence: only a successful interval proof includes a component.
    pub fn discover(
        &self,
        target: &Target,
        positive: bool,
        negative: bool,
    ) -> Result<(Vec<Ball>, Bounds), Miss> {
        let mut result = Vec::new();
        let mut combined = None::<Bounds>;
        let zero = Dyadic::integer(0).map_err(|_| Miss::Undecided)?;
        let mut miss = Miss::Undecided;
        for sign in [-1i64, 1] {
            if sign < 0 && positive || sign > 0 && negative {
                continue;
            }
            // Probe a small-to-large sequence around zero. Continue past an
            // unproved inner box: a relative target may be valid away from 0.
            // Doubling the exponent keeps the discovery budget logarithmic
            // even for very small target errors. Large boxes may be too
            // coarse for a proof, but no unproved box is returned.
            let radii = std::iter::successors(Some(0i64), |&exp| Some((2 * exp).max(1)))
                .take_while(|&exp| exp <= i64::from(self.p.bits()) * 2);
            for exp in radii {
                let edge = Dyadic::new(sign.into(), -exp).map_err(|_| Miss::Undecided)?;
                let center = Dyadic::new(sign.into(), -exp - 1).map_err(|_| Miss::Undecided)?;
                let interval = if sign < 0 {
                    Ball::from_bounds(edge, zero.clone())
                } else {
                    Ball::from_bounds(zero.clone(), edge)
                }
                .map_err(|_| Miss::Undecided)?;
                let ring = if sign < 0 {
                    Ball::from_bounds(interval.bounds().map_err(|_| Miss::Undecided)?.0, center)
                } else {
                    Ball::from_bounds(center, interval.bounds().map_err(|_| Miss::Undecided)?.1)
                }
                .map_err(|_| Miss::Undecided)?;
                let mut budget = 16;
                let proved = match self.cover_part(&interval, Some(target), &mut budget, 0) {
                    Ok(b) => Some((interval, b, true)),
                    Err(Miss::PossibleZero) => {
                        miss = Miss::PossibleZero;
                        self.cover_part(&ring, Some(target), &mut budget, 0)
                            .ok()
                            .map(|b| (ring, b, false))
                    }
                    Err(_) => None,
                };
                if let Some((piece, b, stops)) = proved {
                    result.push(piece);
                    combined = Some(match combined {
                        None => b,
                        Some(old) => old.join(b).map_err(|_| Miss::Undecided)?,
                    });
                    if stops {
                        break;
                    }
                }
            }
        }
        combined.map(|b| (result, b)).ok_or(miss)
    }
}

pub(super) fn halves(interval: &Ball) -> bela_ball_eval::Result<(Ball, Ball)> {
    let (lo, hi) = interval.bounds()?;
    let mid = interval.midpoint();
    Ok((
        Ball::from_bounds(lo, mid.clone())?,
        Ball::from_bounds(mid.clone(), hi)?,
    ))
}

/// Convert a ball setup error to an ordinary argument failure at the seam.
pub fn setup_error(error: Failure) -> bela_core::Error {
    bela_core::Error::InvalidArgument(format!("cannot certify series accuracy: {error}"))
}

#[cfg(test)]
mod tests;
