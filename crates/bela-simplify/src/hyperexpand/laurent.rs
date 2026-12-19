//! Apply a contiguous-relation plan entirely in QQ[z,z^-1,(z-1)^-1] when possible.
//! Keeping the row in coefficient form avoids repeatedly differentiating,
//! expanding and cancelling sums of rational expressions.

use std::collections::BTreeMap;

use crate::Result;
use crate::expr::{Context, Expr, Node};
use crate::number::{Integer, Number};

use super::{Mat, Op};

const LIMIT: i64 = 64;

#[derive(Clone, Default)]
struct Laurent(BTreeMap<i64, Number>);

impl Laurent {
    fn one() -> Self {
        Self(BTreeMap::from([(0, Number::one())]))
    }

    fn accumulate(&mut self, power: i64, coefficient: Number) -> Option<()> {
        if !(-LIMIT..=LIMIT).contains(&power) {
            return None;
        }
        let sum = if let Some(old) = self.0.remove(&power) {
            old.add(&coefficient)?
        } else {
            coefficient
        };
        if !sum.is_zero() {
            self.0.insert(power, sum);
        }
        Some(())
    }

    fn add(&mut self, rhs: &Self) -> Option<()> {
        for (&p, c) in &rhs.0 {
            self.accumulate(p, c.clone())?;
        }
        Some(())
    }

    fn mul(&self, rhs: &Self) -> Option<Self> {
        let mut r = Self::default();
        for (&p, a) in &self.0 {
            for (&q, b) in &rhs.0 {
                r.accumulate(p + q, a.mul(b)?)?;
            }
        }
        Some(r)
    }

    fn euler(&self) -> Option<Self> {
        let mut r = Self::default();
        for (&p, c) in &self.0 {
            r.accumulate(p, c.mul(&Number::Integer(Integer::from(p)))?)?;
        }
        Some(r)
    }
}

/// A Laurent numerator divided by `(z-1)^pole`. Adding over the greater
/// pole order, rather than multiplying both denominators, keeps the
/// derivative rows small even before removing removable poles.
#[derive(Clone, Default)]
struct Coefficient {
    numerator: Laurent,
    pole: u32,
}

impl Laurent {
    fn monomial(power: i64, coefficient: Number) -> Option<Self> {
        let mut r = Self::default();
        r.accumulate(power, coefficient)?;
        Some(r)
    }

    fn times_z_minus_one(&mut self) -> Option<()> {
        let old = std::mem::take(&mut self.0);
        for (p, a) in old {
            self.accumulate(p, a.neg())?;
            self.accumulate(p + 1, a)?;
        }
        Some(())
    }

    /// Synthetic division, valid also for Laurent polynomials (factor out
    /// the lowest power of z before dividing).
    fn divide_z_minus_one(&self) -> Option<Self> {
        let (&lo, _) = self.0.first_key_value()?;
        let (&hi, _) = self.0.last_key_value()?;
        let mut r = Self::default();
        let mut partial = Number::zero();
        for p in (lo..=hi).rev() {
            if let Some(a) = self.0.get(&p) {
                partial = partial.add(a)?;
            }
            if p != lo {
                r.accumulate(p - 1, partial.clone())?;
            }
        }
        partial.is_zero().then_some(r)
    }
}

impl Coefficient {
    fn from_laurent(numerator: Laurent) -> Self {
        Self { numerator, pole: 0 }
    }

    fn read(e: &Expr, z: &Expr, budget: &mut usize) -> Option<Self> {
        *budget = budget.checked_sub(1)?;
        if e == z {
            return Some(Self::from_laurent(Laurent::monomial(1, Number::one())?));
        }
        match e.node() {
            Node::Number(n @ (Number::Integer(_) | Number::Rational(_))) => {
                Some(Self::from_laurent(Laurent::monomial(0, n.clone())?))
            }
            Node::Add(args) => args.iter().try_fold(Self::default(), |mut r, a| {
                r.add(&Self::read(a, z, budget)?)?;
                Some(r)
            }),
            Node::Mul(args) => args
                .iter()
                .try_fold(Self::from_laurent(Laurent::one()), |r, a| {
                    r.mul(&Self::read(a, z, budget)?)
                }),
            Node::Pow([base, exp]) => {
                let Number::Integer(n) = exp.as_number()? else {
                    return None;
                };
                let n = n.to_i64()?;
                if !(-LIMIT..=LIMIT).contains(&n) {
                    return None;
                }
                let mut b = Self::read(base, z, budget)?;
                if n < 0 {
                    b = b.reciprocal()?;
                }
                (0..n.unsigned_abs()).try_fold(Self::from_laurent(Laurent::one()), |r, _| r.mul(&b))
            }
            _ => None,
        }
    }

    fn reciprocal(mut self) -> Option<Self> {
        let mut pole = 0;
        while self.numerator.0.len() > 1 {
            self.numerator = self.numerator.divide_z_minus_one()?;
            pole += 1;
        }
        let (&power, coefficient) = self.numerator.0.first_key_value()?;
        let mut numerator =
            Laurent::monomial(-power, coefficient.pow_integer(&Integer::from(-1))?)?;
        for _ in 0..self.pole {
            numerator.times_z_minus_one()?;
        }
        Some(Self { numerator, pole })
    }

    fn reduce(&mut self) {
        if self.numerator.0.is_empty() {
            self.pole = 0;
        }
        while self.pole != 0 && self.numerator.0.len() > 1 {
            let Some(divided) = self.numerator.divide_z_minus_one() else {
                break;
            };
            self.numerator = divided;
            self.pole -= 1;
        }
    }

    fn add(&mut self, rhs: &Self) -> Option<()> {
        if rhs.numerator.0.is_empty() {
            return Some(());
        }
        if self.numerator.0.is_empty() {
            *self = rhs.clone();
            return Some(());
        }
        if rhs.pole > self.pole {
            for _ in self.pole..rhs.pole {
                self.numerator.times_z_minus_one()?;
            }
            self.pole = rhs.pole;
        }
        if rhs.pole == self.pole {
            self.numerator.add(&rhs.numerator)
        } else {
            let mut numerator = rhs.numerator.clone();
            for _ in rhs.pole..self.pole {
                numerator.times_z_minus_one()?;
            }
            self.numerator.add(&numerator)
        }
    }

    fn mul(&self, rhs: &Self) -> Option<Self> {
        let pole = self.pole + rhs.pole;
        if i64::from(pole) > LIMIT {
            return None;
        }
        Some(Self {
            numerator: self.numerator.mul(&rhs.numerator)?,
            pole,
        })
    }

    fn euler(&self) -> Option<Self> {
        let mut numerator = self.numerator.euler()?;
        if self.pole == 0 {
            return Some(Self::from_laurent(numerator));
        }
        numerator.times_z_minus_one()?;
        let minus_pole = Number::Integer(Integer::from(-i64::from(self.pole)));
        for (&p, a) in &self.numerator.0 {
            numerator.accumulate(p + 1, a.mul(&minus_pole)?)?;
        }
        Some(Self {
            numerator,
            pole: self.pole + 1,
        })
    }

    fn into_expr(self, c: &Context, z: &Expr) -> Expr {
        let shift = self
            .numerator
            .0
            .first_key_value()
            .map_or(0, |(&p, _)| (-p).max(0));
        let numerator = c.add_(
            self.numerator
                .0
                .into_iter()
                .map(|(p, v)| c.mul_(vec![c.number(v), c.pow_(z, &c.int(p + shift))]))
                .collect(),
        );
        let denominator = c.mul_(vec![
            c.pow_(z, &c.int(shift)),
            c.pow_(&c.sub_(z, &c.one()), &c.int(i64::from(self.pole))),
        ]);
        c.div_(&numerator, &denominator)
    }
}

fn derive(row: &[Coefficient], matrix: &[Vec<Coefficient>]) -> Option<Vec<Coefficient>> {
    row.iter()
        .enumerate()
        .map(|(j, item)| {
            let mut r = item.euler()?;
            for (item, m) in row.iter().zip(matrix) {
                r.add(&item.mul(&m[j])?)?;
            }
            Some(r)
        })
        .collect()
}

fn apply(
    row: &[Coefficient],
    coeffs: &[Coefficient],
    matrix: &[Vec<Coefficient>],
) -> Option<Vec<Coefficient>> {
    let mut value = row.to_vec();
    let mut out = vec![Coefficient::default(); row.len()];
    for (k, coefficient) in coeffs.iter().enumerate() {
        if k != 0 {
            value = derive(&value, matrix)?;
        }
        for (result, derivative) in out.iter_mut().zip(&value) {
            result.add(&derivative.mul(coefficient)?)?;
        }
    }
    Some(out)
}

pub(super) fn carry(
    c: &Context,
    row: &[Expr],
    matrix: &Mat,
    ops: &[Op],
    z: &Expr,
) -> Result<Option<Vec<Expr>>> {
    if ops.is_empty() || row.len() > 8 || ops.len() > 64 || ops.iter().any(|o| o.coeffs.len() > 8) {
        return Ok(None);
    }
    let mut budget = 2048;
    let mut read = |v: &[Expr]| {
        v.iter()
            .map(|e| Coefficient::read(e, z, &mut budget))
            .collect::<Option<Vec<_>>>()
    };
    let Some(mut row) = read(row) else {
        return Ok(None);
    };
    let Some(matrix) = matrix.iter().map(|v| read(v)).collect::<Option<Vec<_>>>() else {
        return Ok(None);
    };
    for op in ops.iter().rev() {
        crate::interrupt::check()?;
        let Some(coefficients) = read(&op.coeffs) else {
            return Ok(None);
        };
        let Some(mut next) = apply(&row, &coefficients, &matrix) else {
            return Ok(None);
        };
        next.iter_mut().for_each(Coefficient::reduce);
        row = next;
    }
    Ok(Some(row.into_iter().map(|p| p.into_expr(c, z)).collect()))
}
