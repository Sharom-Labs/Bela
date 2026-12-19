//! A numerical certificate covers a whole independent box, whether or not
//! all its points satisfy the asymptotic ordering. It never uses an order
//! relation as a finite inequality, or a symbolic BigO as a numeric bound.
use std::collections::HashMap;

use bela_ball::Precision;
use bela_ball_eval::{Ball, Failure, evaluate_bound_at, taylor_remainder};
use bela_core::{Context, Expr};

use super::super::{
    Expansion,
    accuracy::{Bounds, Component, Miss, Target, halves},
    raw_embedding,
};
use super::Multiple;

pub struct Certificate<'a> {
    axes: &'a [super::Axis],
    fixed: &'a HashMap<Expr, Ball>,
    original: &'a Expr,
    residual: Expr,
    radial_residual: Expr,
    radius: Expr,
    degree: usize,
    p: Precision,
}

impl<'a> Certificate<'a> {
    pub fn new(
        c: &Context,
        family: &'a Multiple,
        expansion: &Expansion,
        fixed: &'a HashMap<Expr, Ball>,
        bits: u32,
    ) -> bela_ball_eval::Result<Self> {
        let residual = c.raw_add(vec![
            family.source().clone(),
            c.raw_mul(vec![c.int_(-1), expansion.terms.clone()]),
        ]);
        let radius = c.real_dummy("radial");
        let map: Vec<_> = family
            .axes
            .iter()
            .map(|axis| {
                (
                    axis.small.clone(),
                    c.raw_mul(vec![radius.clone(), axis.small.clone()]),
                )
            })
            .collect();
        let radial_residual = raw_embedding(c, &residual, &map)
            .map_err(|_| Failure::Unsupported("cannot enclose the original joint family"))?;
        Ok(Self {
            axes: &family.axes,
            fixed,
            original: family.source(),
            residual,
            radial_residual,
            radius,
            degree: expansion.up_to,
            p: Precision::new(bits)?,
        })
    }

    fn bindings(&self, values: &[Ball]) -> HashMap<Expr, Ball> {
        let mut bindings = self.fixed.clone();
        bindings.extend(
            self.axes
                .iter()
                .zip(values)
                .map(|(axis, value)| (axis.small.clone(), value.clone())),
        );
        bindings
    }

    fn bound(&self, values: &[Ball]) -> bela_ball_eval::Result<Bounds> {
        let bindings = self.bindings(values);
        let eval = |e| evaluate_bound_at(e, &bindings, self.p.bits());
        let lower = eval(self.original)?.abs()?.bounds()?.0;
        let direct = eval(&self.residual)?.abs()?.bounds()?.1;
        // Along t -> (t*x, t*y, ...), the Taylor evaluator holds the box
        // directions fixed pointwise. It checks the actual residual,
        // including omitted low total-degree terms in ordered regimes.
        let radial = taylor_remainder(
            &self.radial_residual,
            &self.radius,
            &Ball::integer(1)?,
            &bindings,
            self.degree,
            self.p.bits(),
        )
        .and_then(|b| Ok(b.abs()?.bounds()?.1));
        let absolute = match radial {
            Ok(b) if b.compare(&direct)?.is_lt() => b,
            _ => direct,
        };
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

    fn witness(&self, values: &[Ball], t: &Target) -> bela_ball_eval::Result<bool> {
        let bindings = self.bindings(values);
        let eval = |e| evaluate_bound_at(e, &bindings, self.p.bits());
        let error = eval(&self.residual)?.abs()?;
        let error = if t.relative {
            error.div(&eval(self.original)?.abs()?, self.p)?
        } else {
            error
        };
        Ok(error.bounds()?.0.compare(&t.threshold.bounds()?.1)?.is_gt())
    }

    pub fn cover(&self, boxes: &[Vec<Component>], target: Option<&Target>) -> Result<Bounds, Miss> {
        let mut budget = 96;
        let mut result: Option<Bounds> = None;
        for part in boxes {
            if let Some(t) = target
                && self.has_witness(part, t)
            {
                return Err(Miss::Witness);
            }
        }
        for part in boxes {
            let mut values: Vec<_> = part.iter().map(|p| p.interval.clone()).collect();
            let b = self.cover_part(&mut values, target, &mut budget, 0)?;
            result = Some(match result {
                Some(r) => r.join(b).map_err(|_| Miss::Undecided)?,
                None => b,
            });
        }
        result.ok_or(Miss::Undecided)
    }

    fn has_witness(&self, part: &[Component], target: &Target) -> bool {
        // Only known members may prove that a smaller cut fails. Hull
        // midpoints of a general set are not assumed to be members.
        let mut indices = vec![0; part.len()];
        for _ in 0..64 {
            let Some(sample) = part
                .iter()
                .zip(&indices)
                .map(|(a, i)| a.samples.get(*i).cloned())
                .collect::<Option<Vec<_>>>()
            else {
                return false;
            };
            if self.witness(&sample, target).unwrap_or(false) {
                return true;
            }
            let Some(i) = (0..part.len())
                .rev()
                .find(|&i| indices[i] + 1 < part[i].samples.len())
            else {
                break;
            };
            indices[i] += 1;
            indices[i + 1..].fill(0);
        }
        false
    }

    fn cover_part(
        &self,
        values: &mut [Ball],
        target: Option<&Target>,
        budget: &mut usize,
        depth: usize,
    ) -> Result<Bounds, Miss> {
        *budget = budget.checked_sub(1).ok_or(Miss::Undecided)?;
        let mut miss = Miss::Undecided;
        if let Ok(b) = self.bound(values) {
            let Some(t) = target else {
                return Ok(b);
            };
            let bound = if t.relative {
                b.relative.as_ref()
            } else {
                Some(&b.absolute)
            };
            if let Some(bound) = bound {
                if bound
                    .compare(&t.threshold.bounds().map_err(|_| Miss::Undecided)?.0)
                    .is_ok_and(|o| !o.is_gt())
                {
                    return Ok(b);
                }
            } else {
                miss = Miss::PossibleZero;
            }
        }
        if depth == 10 || *budget < 2 {
            return Err(miss);
        }
        let i = (0..values.len())
            .map(|i| (depth + i) % values.len())
            .find(|&i| !values[i].is_exact())
            .ok_or(miss)?;
        let (a, b) = halves(&values[i]).map_err(|_| Miss::Undecided)?;
        let old = std::mem::replace(&mut values[i], a);
        let left = self.cover_part(values, target, budget, depth + 1);
        values[i] = b;
        let result = left.and_then(|left| {
            left.join(self.cover_part(values, target, budget, depth + 1)?)
                .map_err(|_| Miss::Undecided)
        });
        values[i] = old;
        result
    }
}
