//! The Risch differential equation with constants to find:
//! `Dy + f*y = sum(c[i]*g[i])` for `y` in a level of a tower and constants
//! `c`. All solutions are found, or the search ends with an error. So where
//! none is found there is none; no degree is guessed.
//!
//! The method is the one of Bronstein, "Symbolic Integration I", 2nd ed.,
//! chapters 6 and 7: bounds for the poles of `y` and for its degree, which
//! leave a polynomial, then the reduction of the degree by the leading
//! coefficient of the derivative, and then one coefficient after the other,
//! each from an equation of the same form in the level below.
use bela_polys::rings::SPoly;

use super::field::{El, R, Up, has, lcm};
use super::linear::constant_relations;
use super::tower::{Found, Kind, Monomial, Tower};

/// The largest degree of a polynomial to look for.
const LARGEST_DEGREE: i64 = 60;

#[derive(Clone, Debug)]
pub(super) struct Solution {
    pub(super) constants: Vec<El>,
    pub(super) y: El,
}

/// A vector of constants, the right-hand side for it, and the part of the
/// solution that is known.
#[derive(Clone, Debug)]
struct Part {
    constants: Vec<El>,
    known: Up,
    right: Up,
}

impl Part {
    fn combined(parts: &[Part], by: &[El]) -> R<Part> {
        let mut r = Part {
            constants: vec![],
            known: Up(vec![]),
            right: Up(vec![]),
        };
        for (p, k) in parts.iter().zip(by) {
            r.known = r.known.add(&p.known.scale(k)?)?;
            r.right = r.right.add(&p.right.scale(k)?)?;
            for (i, c) in p.constants.iter().enumerate() {
                let c = c.mul(k)?;
                match r.constants.get_mut(i) {
                    Some(sum) => *sum = sum.add(&c)?,
                    None => r.constants.push(c),
                }
            }
        }
        Ok(r)
    }
}

/// The degree and the coefficient of the leading term at infinity.
pub(super) fn at_infinity(e: &El, v: usize) -> R<Option<(i64, El)>> {
    if e.is_zero() {
        return Ok(None);
    }
    let (n, d) = (Up::of_poly(e.numer(), v)?, Up::of_poly(e.denom(), v)?);
    Ok(Some((n.deg() - d.deg(), n.lc()?.div(d.lc()?)?)))
}

/// The order and the coefficient of the lowest term at 0.
fn at_zero(e: &El, v: usize) -> R<Option<(i64, El)>> {
    let lowest = |p: &SPoly| -> R<(i64, El)> {
        let p = Up::of_poly(p, v)?;
        let n = p.0.iter().position(|c| !c.is_zero()).unwrap_or(0);
        Ok((n as i64, p.0[n].clone()))
    };
    if e.is_zero() {
        return Ok(None);
    }
    let ((n, a), (d, b)) = (lowest(e.numer())?, lowest(e.denom())?);
    Ok(Some((n - d, a.div(&b)?)))
}

impl Tower {
    /// A basis of the vector space of all `(c, y)`.
    pub(super) fn solve(&self, level: usize, f: &El, g: &[El]) -> R<Vec<Solution>> {
        let found = if level == 0 {
            self.solve_in_constants(f, g)?
        } else {
            self.solve_in_level(level, f, g)?
        };
        for s in &found {
            let mut rest = self.derivative(&s.y)?.add(&f.mul(&s.y)?)?;
            for (c, g) in s.constants.iter().zip(g) {
                rest = rest.sub(&c.mul(g)?)?;
            }
            if !rest.is_zero() || s.constants.iter().any(|c| !self.is_constant(c)) {
                return Err("a solution is wrong");
            }
        }
        Ok(found)
    }

    fn solve_in_constants(&self, f: &El, g: &[El]) -> R<Vec<Solution>> {
        if !f.is_zero() {
            let unit = |i| {
                (0..g.len())
                    .map(|j| if i == j { self.one() } else { self.zero() })
                    .collect()
            };
            return g
                .iter()
                .enumerate()
                .map(|(i, e)| {
                    Ok(Solution {
                        constants: unit(i),
                        y: e.div(f)?,
                    })
                })
                .collect();
        }
        let mut found = self.without_y(g)?;
        found.push(Solution {
            constants: vec![self.zero(); g.len()],
            y: self.one(),
        });
        Ok(found)
    }

    /// The solutions with `y = 0`.
    fn without_y(&self, g: &[El]) -> R<Vec<Solution>> {
        if g.is_empty() {
            return Ok(vec![]);
        }
        let columns: Vec<Vec<El>> = g.iter().map(|e| vec![e.clone()]).collect();
        let found = constant_relations(&columns, &self.variables())?;
        let solution = |constants| Solution {
            constants,
            y: self.zero(),
        };
        Ok(found.into_iter().map(solution).collect())
    }

    fn solve_in_level(&self, level: usize, f: &El, g: &[El]) -> R<Vec<Solution>> {
        let top = &self.monomials[level - 1];
        let v = top.var;
        let ring = &self.ring;
        if self.monomials[level..]
            .iter()
            .any(|m| f.has(m.var) || g.iter().any(|e| e.has(m.var)))
        {
            return Err("an element is not in its level");
        }

        // The degree of `y`, first because `f` may change for it.
        let right = g.iter().map(|e| at_infinity(e, v)).collect::<R<Vec<_>>>()?;
        let right = right.into_iter().flatten().map(|(n, _)| n).max();
        let left = at_infinity(f, v)?;
        let degree = left.as_ref().map_or(i64::MIN, |(n, _)| *n);
        let most = match top.kind {
            _ if degree > 0 => right.map(|r| r - degree),
            Kind::Exponential => {
                let lead = left.filter(|(n, _)| *n == 0).map(|(_, e)| e);
                let lead = lead.unwrap_or_else(|| self.zero());
                right.max(self.cancelling_exponent(level - 1, &top.eta, &lead)?)
            }
            Kind::Primitive if degree == 0 => {
                let lead = left.ok_or("a degree is missing")?.1;
                let known = self.log_derivative(level - 1, &lead.neg(), None)?;
                let u = match &known {
                    Found::None => None,
                    Found::One(u) => u.element(ring)?,
                };
                if let Some(u) = u {
                    // `y = u*z` has no such coefficient any more.
                    let f = f.add(&self.derivative(&u)?.div(&u)?)?;
                    let g = g.iter().map(|e| e.div(&u)).collect::<R<Vec<_>>>()?;
                    return self
                        .solve(level, &f, &g)?
                        .into_iter()
                        .map(|s| {
                            Ok(Solution {
                                y: s.y.mul(&u)?,
                                ..s
                            })
                        })
                        .collect();
                }
                right
            }
            Kind::Primitive => {
                // The leading coefficient of a higher degree `n` is constant, and
                // `n*eta` plus the coefficient of `1/t` in `f` a derivative.
                let mut most = right.map_or(0, |r| (r + 1).max(0));
                if let Some((-1, lead)) = left {
                    let found = self.solve(level - 1, &self.zero(), &[lead, top.eta.clone()])?;
                    for s in found.iter().filter(|s| !s.constants[0].is_zero()) {
                        let n = s.constants[1].div(&s.constants[0])?;
                        most = most.max(n.as_integer()?.unwrap_or(0));
                    }
                }
                Some(most)
            }
        };
        let Some(most) = most else {
            return self.without_y(g);
        };

        // The poles of `y`.
        let mut elements = vec![f];
        elements.extend(g);
        let mut below = self.one();
        for (p, orders) in self.poles(top, &elements)? {
            let on_the_right = orders[1..].iter().copied().max().unwrap_or(0);
            let order = match orders[0] {
                0 => on_the_right - 1,
                1 => {
                    let residue = self.residue(f, &p, v)?;
                    let n = if residue.deg() <= 0 {
                        residue.coeff(0, ring).as_integer()?
                    } else {
                        None
                    };
                    (on_the_right - 1).max(n.unwrap_or(0))
                }
                n => on_the_right - n,
            };
            if order > LARGEST_DEGREE {
                return Err("a pole may have too high an order");
            }
            below = below.mul(&El::poly(p)?.pow(order.max(0))?)?;
        }
        let mut least = 0;
        if top.kind == Kind::Exponential {
            let right = g.iter().map(|e| at_zero(e, v)).collect::<R<Vec<_>>>()?;
            let right = right.into_iter().flatten().map(|(n, _)| n).min();
            let left = at_zero(f, v)?;
            let bound = match left {
                Some((n, _)) if n < 0 => right.map(|r| r - n),
                left => {
                    let low = left.filter(|(n, _)| *n == 0).map(|(_, e)| e);
                    let low = low.unwrap_or_else(|| self.zero());
                    let n = self.cancelling_exponent(level - 1, &top.eta, &low)?;
                    right.into_iter().chain(n).min()
                }
            };
            let Some(bound) = bound else {
                return self.without_y(g);
            };
            least = bound;
        }

        // `y = q*s` with a polynomial `q`, and the equation for it times `a`.
        let below_degree = Up::of(&below, v)?.deg();
        let degree = most - least + below_degree;
        if degree < 0 {
            return self.without_y(g);
        }
        if degree > LARGEST_DEGREE || least.abs() > LARGEST_DEGREE {
            return Err("a polynomial may have too high a degree");
        }
        let s = El::var(ring, v).pow(least)?.div(&below)?;
        let b = f.add(&self.derivative(&s)?.div(&s)?)?;
        let h = g.iter().map(|e| e.div(&s)).collect::<R<Vec<_>>>()?;
        let mut a = b.denom().clone();
        for e in &h {
            a = lcm(&a, e.denom())?;
        }
        let a = El::poly(a)?;
        let parts = h
            .iter()
            .enumerate()
            .map(|(i, e)| {
                Ok(Part {
                    constants: (0..g.len())
                        .map(|j| if i == j { self.one() } else { self.zero() })
                        .collect(),
                    known: Up(vec![]),
                    right: Up::of(&e.mul(&a)?, v)?,
                })
            })
            .collect::<R<Vec<_>>>()?;
        let found = self.polynomials(
            level,
            Up::of(&a, v)?,
            Up::of(&b.mul(&a)?, v)?,
            parts,
            degree,
        )?;
        found
            .into_iter()
            .map(|p| {
                let mut constants = p.constants;
                constants.resize(g.len(), self.zero());
                Ok(Solution {
                    constants,
                    y: p.known.el(v, ring)?.mul(&s)?,
                })
            })
            .collect()
    }

    /// The combinations of `parts` for which the one of `rows`, a polynomial
    /// for each part, is zero.
    fn restricted(&self, parts: Vec<Part>, rows: &[Up]) -> R<Vec<Part>> {
        let n = rows.iter().map(|r| r.0.len()).max().unwrap_or(0);
        if n == 0 {
            return Ok(parts);
        }
        let columns: Vec<Vec<El>> = rows
            .iter()
            .map(|r| (0..n).map(|i| r.coeff(i as i64, &self.ring)).collect())
            .collect();
        constant_relations(&columns, &self.variables())?
            .iter()
            .map(|by| Part::combined(&parts, by))
            .collect()
    }

    /// The polynomials `q` with a degree of at most `degree` and
    /// `a*Dq + b*q` the right-hand side of a combination of `parts`: in
    /// [`Part::known`] of what is returned.
    fn polynomials(
        &self,
        level: usize,
        mut a: Up,
        mut b: Up,
        mut parts: Vec<Part>,
        mut degree: i64,
    ) -> R<Vec<Part>> {
        let v = self.monomials[level - 1].var;
        // What is found is `scale` times the rest of `q`.
        let mut scale = Up::constant(self.one());
        loop {
            let g = a.gcd(&b)?;
            if g.deg() > 0 {
                let rests = parts
                    .iter()
                    .map(|p| p.right.rem(&g))
                    .collect::<R<Vec<_>>>()?;
                parts = self.restricted(parts, &rests)?;
                (a, b) = (a.div(&g)?.0, b.div(&g)?.0);
                for p in &mut parts {
                    p.right = p.right.div(&g)?.0;
                }
            }
            if degree < 0 {
                return self.finished(parts);
            }
            if a.deg() <= 0 {
                break;
            }
            // `q = a*z + r` with `b*r` the right-hand side modulo `a`.
            let inverse = b.inverse_mod(&a)?;
            let da = self.derivative_in(&a, v)?;
            for p in &mut parts {
                let r = p.right.rem(&a)?.mul(&inverse)?.rem(&a)?;
                let rest = p.right.sub(&b.mul(&r)?)?;
                let (quotient, none) = rest.div(&a)?;
                if !none.is_zero() {
                    return Err("a division has a remainder");
                }
                p.right = quotient.sub(&self.derivative_in(&r, v)?)?;
                p.known = p.known.add(&scale.mul(&r)?)?;
            }
            b = b.add(&da)?;
            scale = scale.mul(&a)?;
            degree -= a.deg();
        }
        let unit = a.lc()?.inverse()?;
        b = b.scale(&unit)?;
        for p in &mut parts {
            p.right = p.right.scale(&unit)?;
        }
        self.coefficients(level, &b, parts, degree, &scale)
    }

    /// The same for `Dq + b*q`, one coefficient after the other.
    fn coefficients(
        &self,
        level: usize,
        b: &Up,
        parts: Vec<Part>,
        degree: i64,
        scale: &Up,
    ) -> R<Vec<Part>> {
        let top = &self.monomials[level - 1];
        let above = b.deg().max(0);
        let high = (degree + above + 1) as usize;
        let too_high: Vec<Up> = parts
            .iter()
            .map(|p| Up::new(p.right.0.iter().skip(high).cloned().collect()))
            .collect();
        let mut parts = self.restricted(parts, &too_high)?;
        for n in (0..=degree).rev() {
            let next = if above > 0 {
                let lead = b.lc()?.inverse()?;
                parts
                    .into_iter()
                    .map(|p| {
                        let c = p.right.coeff(n + above, &self.ring).mul(&lead)?;
                        Ok((p, c))
                    })
                    .collect::<R<Vec<_>>>()?
            } else {
                let mut f = b.coeff(0, &self.ring);
                if top.kind == Kind::Exponential {
                    f = f.add(&top.eta.mul(&self.int(n)?)?)?;
                }
                let g: Vec<El> = parts.iter().map(|p| p.right.coeff(n, &self.ring)).collect();
                let found = self.solve(level - 1, &f, &g)?;
                found
                    .into_iter()
                    .map(|s| Ok((Part::combined(&parts, &s.constants)?, s.y)))
                    .collect::<R<Vec<_>>>()?
            };
            parts = next
                .into_iter()
                .map(|(mut p, c)| {
                    let q = Up::term(c, n as usize);
                    let left = self.derivative_in(&q, top.var)?.add(&b.mul(&q)?)?;
                    p.right = p.right.sub(&left)?;
                    p.known = p.known.add(&scale.mul(&q)?)?;
                    Ok(p)
                })
                .collect::<R<_>>()?;
        }
        self.finished(parts)
    }

    /// The combinations of `parts` without a right-hand side.
    fn finished(&self, parts: Vec<Part>) -> R<Vec<Part>> {
        let rests: Vec<Up> = parts.iter().map(|p| p.right.clone()).collect();
        self.restricted(parts, &rests)
    }

    /// Whether `e` is a polynomial in the monomial `top`, and in its inverse if
    /// it is an exponential.
    pub(super) fn is_reduced(&self, top: &Monomial, e: &El) -> R<bool> {
        Ok(self.poles(top, &[e])?.is_empty() && {
            top.kind == Kind::Exponential || !has(e.denom(), top.var)
        })
    }
}
