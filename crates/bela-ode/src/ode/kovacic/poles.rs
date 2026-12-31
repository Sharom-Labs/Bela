//! The poles of `r` in `z'' = r*z`, and the exponents they allow.
use super::field::{Field, Fraction};
use crate::Result;
use bela_polys::domain::Coef;
use bela_polytools::poly::Poly;

/// The poles at the roots of one irreducible factor of the denominator.
pub(super) struct Pole {
    pub factor: Poly,
    pub size: i64,
    pub order: usize,
    /// For a pole of order 2 the root of `1 + 4*b`, with `b` the coefficient
    /// of `1/(x - c)**2`, if both are constants of the field.
    pub spread: Option<Coef>,
    /// For a pair of poles of order 2 without a `spread`: that root as
    /// `u + v*t` with `t = factor'/2`, and `t**2` modulo the factor.
    pub twist: Option<[Coef; 3]>,
    /// Whether another field could have more exponents for this pole.
    pub hidden: bool,
}

pub(super) struct Normal {
    pub r: Fraction,
    pub poles: Vec<Pole>,
    /// The order at infinity: the degree of the denominator less that of the
    /// numerator (`i64::MAX` for `r = 0`).
    pub order: i64,
    /// As `Pole::spread`, for infinity and order 2 there.
    pub spread: Option<Coef>,
}

fn spread(f: &Field, b: &Coef) -> Result<Option<Coef>> {
    f.root(&f.dom.add(&f.int(1), &f.dom.mul(&f.int(4), b)))
}

/// The square root of `value`, a polynomial modulo the quadratic `factor`.
fn twist(f: &Field, factor: &Poly, value: &Poly) -> Result<Option<[Coef; 3]>> {
    let half = f.ratio(1, 2)?;
    let zero = f.int(0);
    let (below, value) = (f.coefficients(factor), f.coefficients(value));
    let middle = f.dom.mul(&half, &below[1]);
    let square = f.dom.sub(&f.dom.mul(&middle, &middle), &below[2]);
    let (slope, constant) = match value.as_slice() {
        [] => return Ok(None),
        [constant] => (zero.clone(), constant.clone()),
        [slope, constant] => (slope.clone(), constant.clone()),
        _ => return Ok(None),
    };
    let constant = f.dom.sub(&constant, &f.dom.mul(&slope, &middle));
    // u**2 + v**2*square = constant, 2*u*v = slope
    if slope.is_zero() {
        let v = f.root(&f.over(&constant, &square)?)?;
        return Ok(v.map(|v| [zero, v, square]));
    }
    let norm = f.dom.sub(
        &f.dom.mul(&constant, &constant),
        &f.dom.mul(&square, &f.dom.mul(&slope, &slope)),
    );
    let Some(norm) = f.root(&norm)? else {
        return Ok(None);
    };
    for norm in [norm.clone(), f.dom.neg(&norm)] {
        let of_u = f.dom.mul(&half, &f.dom.add(&constant, &norm));
        if of_u.is_zero() {
            continue;
        }
        if let Some(u) = f.root(&of_u)? {
            let v = f.over(&f.dom.mul(&half, &slope), &u)?;
            return Ok(Some([u, v, square]));
        }
    }
    Ok(None)
}

impl Normal {
    pub fn new(f: &Field, r: Fraction) -> Result<Normal> {
        let mut poles = vec![];
        for (factor, order) in f.factors(&r.den)? {
            let size = f.degree(&factor);
            let mut pole = Pole {
                factor,
                size,
                order,
                spread: None,
                twist: None,
                hidden: order > 2 && size > 1,
            };
            if order == 2 {
                let square = f.times(&pole.factor, &pole.factor)?;
                let slope = f.slope(&pole.factor)?;
                let rest = f.divided(&r.den, &square)?;
                let below = f.times(&rest, &f.times(&slope, &slope)?)?;
                let b = f.quotient_modulo(&r.num, &below, &pole.factor)?;
                if f.degree(&b) <= 0 {
                    let b = f.coefficients(&b).pop().unwrap_or_else(|| f.int(0));
                    pole.spread = spread(f, &b)?;
                }
                if pole.spread.is_none() && size == 2 {
                    let four = f.scaled(&b, &f.int(4));
                    pole.twist = twist(f, &pole.factor, &f.plus(&f.one(), &four)?)?;
                }
                // A constant without a root here has one in a field where the
                // solutions are conjugate, and case 2 finds their product.
                pole.hidden = f.degree(&b) > 0 && pole.twist.is_none();
            }
            poles.push(pole);
        }
        let order = f.order_at_infinity(&r);
        let spread = if order == 2 {
            spread(f, &f.coefficients(&r.num)[0])?
        } else {
            None
        };
        Ok(Normal {
            r,
            poles,
            order,
            spread,
        })
    }

    /// `[1, x - c, ...]`: the product of all the factors.
    pub fn product(&self, f: &Field) -> Result<Poly> {
        self.poles
            .iter()
            .try_fold(f.one(), |p, pole| f.times(&p, &pole.factor))
    }

    /// `sum(weight*factor'/factor)`.
    pub fn logarithmic(&self, f: &Field, weights: &[Coef]) -> Result<Fraction> {
        let mut out = f.zero();
        for (pole, w) in self.poles.iter().zip(weights) {
            let part = f.fraction(f.slope(&pole.factor)?, pole.factor.clone())?;
            out = f.sum(&out, &f.multiple(&part, w))?;
        }
        Ok(out)
    }
}

/// Every way to choose one of the options per place, at most `limit` ways;
/// `None` if there are more.
pub(super) fn choices(options: &[usize], limit: usize) -> Option<Vec<Vec<usize>>> {
    let total = options.iter().try_fold(1usize, |n, k| n.checked_mul(*k))?;
    if total > limit {
        return None;
    }
    let mut out = vec![vec![]];
    for k in options {
        out = out
            .into_iter()
            .flat_map(|chosen: Vec<usize>| {
                (0..*k).map(move |i| {
                    let mut next = chosen.clone();
                    next.push(i);
                    next
                })
            })
            .collect();
    }
    Some(out)
}
