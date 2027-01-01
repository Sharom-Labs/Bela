//! A tower of monomials over a field of constants: the rational functions over
//! `Q(I)` in some parameters. Level 0 has the constants alone, and every
//! further level one more monomial, either primitive (its derivative is in the
//! level below) or exponential (its logarithmic derivative is).
//!
//! The variable of integration is a primitive monomial like any other, with
//! the derivative 1. A new monomial is accepted only when it is proved that it
//! is transcendental and adds no constants (Bronstein, "Symbolic Integration
//! I", 2nd ed., theorems 5.1.1 and 5.1.2): a primitive one when its derivative
//! is no derivative in the level below, an exponential one when no multiple of
//! its logarithmic derivative is one of an element there.
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

use bela_polys::rings::{PolyRing, SPoly};
use num_rational::BigRational;
use num_traits::{ToPrimitive as _, Zero as _};

use super::field::{
    El, Factors, R, Up, factor, has, lifted, no_variables, rational, with_variable,
};
use super::linear::{Combination, rational_combination};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Primitive,
    Exponential,
}

#[derive(Clone, Debug)]
pub(super) struct Monomial {
    /// Its generator in the ring.
    pub(super) var: usize,
    pub(super) kind: Kind,
    /// The derivative, or the logarithmic one of an exponential.
    pub(super) eta: El,
    /// Whether it is elementary over the levels below.
    pub(super) elementary: bool,
}

#[derive(Clone, Debug)]
pub(super) struct Tower {
    pub(super) ring: Arc<PolyRing>,
    pub(super) monomials: Vec<Monomial>,
    factors: RefCell<HashMap<SPoly, Factors>>,
}

/// An element `u` by its logarithmic derivative: `n` in the exponent `-n/1` of
/// the unknown exponential, and `u`.
pub(super) struct LogDerivative {
    pub(super) extra: Option<BigRational>,
    powers: Vec<(El, BigRational)>,
}

impl LogDerivative {
    /// `u`, where all exponents are integers.
    pub(super) fn element(&self, ring: &Arc<PolyRing>) -> R<Option<El>> {
        let mut u = El::one(ring);
        for (p, n) in &self.powers {
            if !n.is_integer() {
                return Ok(None);
            }
            let n = n.to_integer().to_i64().ok_or("an exponent is too large")?;
            u = u.mul(&p.pow(n)?)?;
        }
        Ok(Some(u))
    }
}

impl Tower {
    pub(super) fn new() -> Tower {
        Tower {
            ring: no_variables(),
            monomials: vec![],
            factors: RefCell::default(),
        }
    }

    /// A new generator of the ring: a parameter, until a monomial uses it.
    pub(super) fn add_variable(&mut self, name: &str) -> R<usize> {
        self.ring = with_variable(&self.ring, name);
        for m in &mut self.monomials {
            m.eta = m.eta.lift(&self.ring)?;
        }
        self.factors.borrow_mut().clear();
        Ok(self.ring.ngens() - 1)
    }

    pub(super) fn add_monomial(&mut self, m: Monomial) -> R<()> {
        let eta = m.eta.lift(&self.ring)?;
        let level = self.monomials.len();
        let new = match m.kind {
            Kind::Primitive => {
                let found = self.solve(level, &self.zero(), std::slice::from_ref(&eta))?;
                found.iter().all(|s| s.constants[0].is_zero())
            }
            Kind::Exponential => matches!(self.log_derivative(level, &eta, None)?, Found::None),
        };
        if !new {
            return Err("a function isn't independent of the others");
        }
        self.monomials.push(Monomial { eta, ..m });
        Ok(())
    }

    /// The tower with a root `w` of the exponential `t = w**q` in its place. A
    /// monomial above it stays one: a relation over the field with `w` gives
    /// one without it, by the trace or the norm.
    pub(super) fn with_root(&self, at: usize, q: usize) -> R<Tower> {
        let v = self.monomials[at].var;
        let mut tower = self.clone();
        tower.factors.borrow_mut().clear();
        for m in &mut tower.monomials {
            m.eta = m.eta.spread(v, q)?;
        }
        let m = &mut tower.monomials[at];
        m.eta = m.eta.div(&El::int(&self.ring, q as i64)?)?;
        Ok(tower)
    }

    pub(super) fn zero(&self) -> El {
        El::zero(&self.ring)
    }

    pub(super) fn one(&self) -> El {
        El::one(&self.ring)
    }

    pub(super) fn int(&self, n: i64) -> R<El> {
        El::int(&self.ring, n)
    }

    pub(super) fn variables(&self) -> Vec<usize> {
        self.monomials.iter().map(|m| m.var).collect()
    }

    /// Whether `e` is free of monomials.
    pub(super) fn is_constant(&self, e: &El) -> bool {
        !self.monomials.iter().any(|m| e.has(m.var))
    }

    pub(super) fn factor(&self, p: &SPoly) -> R<Factors> {
        let p = lifted(p, &self.ring)?;
        if let Some(f) = self.factors.borrow().get(&p) {
            return Ok(f.clone());
        }
        let f = factor(&p)?;
        self.factors.borrow_mut().insert(p, f.clone());
        Ok(f)
    }

    /// The derivative of a polynomial.
    pub(super) fn derivative_of(&self, p: &SPoly) -> R<El> {
        let mut r = self.zero();
        for m in &self.monomials {
            if !has(p, m.var) {
                continue;
            }
            let mut d = El::poly(p.diff_in(m.var))?.mul(&m.eta)?;
            if m.kind == Kind::Exponential {
                d = d.mul(&El::var(&self.ring, m.var))?;
            }
            r = r.add(&d)?;
        }
        Ok(r)
    }

    pub(super) fn derivative(&self, e: &El) -> R<El> {
        let dn = self.derivative_of(e.numer())?;
        let dd = self.derivative_of(e.denom())?;
        let d = El::poly(e.denom().clone())?;
        dn.sub(&e.mul(&dd)?)?.div(&d)
    }

    /// The logarithmic derivative.
    pub(super) fn dlog(&self, p: &SPoly) -> R<El> {
        self.derivative_of(p)?.div(&El::poly(p.clone())?)
    }

    /// The derivative of a polynomial in the generator `v`.
    pub(super) fn derivative_in(&self, p: &Up, v: usize) -> R<Up> {
        Up::of(&self.derivative(&p.el(v, &self.ring)?)?, v)
    }

    /// The irreducible factors with the generator `v` in the denominators of
    /// `elements`, except `v` itself if it is an exponential, and the
    /// multiplicity in each.
    pub(super) fn poles(&self, top: &Monomial, elements: &[&El]) -> R<Vec<(SPoly, Vec<i64>)>> {
        let mut found: Vec<(SPoly, Vec<i64>)> = vec![];
        for (i, e) in elements.iter().enumerate() {
            for (p, n) in self.factor(e.denom())?.powers {
                if !has(&p, top.var) || self.is_special(top, &p) {
                    continue;
                }
                let at = found.iter().position(|(q, _)| *q == p).unwrap_or_else(|| {
                    found.push((p, vec![0; elements.len()]));
                    found.len() - 1
                });
                found[at].1[i] = n as i64;
            }
        }
        Ok(found)
    }

    fn is_special(&self, top: &Monomial, p: &SPoly) -> bool {
        top.kind == Kind::Exponential && *p == SPoly::generator(&self.ring, top.var)
    }

    /// The residue of `e` at the roots of `p`, a simple factor of its
    /// denominator: `a/(u*Dp)` modulo `p` for `e = a/(p*u)`. For a root `r` of
    /// `p` it is the coefficient of `D(t - r)/(t - r)`.
    pub(super) fn residue(&self, e: &El, p: &SPoly, v: usize) -> R<Up> {
        let rest = super::field::exact_quotient(e.denom(), p)?;
        let (p, rest) = (Up::of_poly(p, v)?, Up::of_poly(&rest, v)?);
        let dp = self.derivative_in(&p, v)?.rem(&p)?;
        let below = rest.rem(&p)?.mul(&dp)?.inverse_mod(&p)?;
        Up::of_poly(e.numer(), v)?.rem(&p)?.mul(&below)?.rem(&p)
    }

    /// Whether `h` is the logarithmic derivative of a radical over the first
    /// `level` levels, or `h - n*extra` for a rational number `n`: a linear
    /// system over the rational numbers.
    ///
    /// Such a radical is a constant times rational powers of the exponentials
    /// and of irreducible polynomials. The pole of the logarithmic derivative
    /// of one of these cancels with none of another one in the same monomial,
    /// so the polynomials are factors of the denominators of `h`, `extra`, the
    /// logarithmic derivatives of the exponentials, and the ones of such
    /// polynomials in higher monomials.
    pub(super) fn log_derivative(&self, level: usize, h: &El, extra: Option<&El>) -> R<Found> {
        let mut terms: Vec<El> = extra.into_iter().cloned().collect();
        let mut elements: Vec<Option<El>> = vec![None; terms.len()];
        for m in &self.monomials[..level] {
            if m.kind == Kind::Exponential {
                terms.push(m.eta.clone());
                elements.push(Some(El::var(&self.ring, m.var)));
            }
        }
        let exponentials: Vec<SPoly> = self
            .monomials
            .iter()
            .filter(|m| m.kind == Kind::Exponential)
            .map(|m| SPoly::generator(&self.ring, m.var))
            .collect();
        let mut seen: Vec<SPoly> = vec![];
        let mut next = 0;
        let mut denominators = vec![h.denom().clone()];
        loop {
            while let Some(t) = terms.get(next) {
                denominators.push(t.denom().clone());
                next += 1;
            }
            let Some(d) = denominators.pop() else { break };
            for (p, _) in self.factor(&d)?.powers {
                if seen.contains(&p) || exponentials.contains(&p) {
                    continue;
                }
                seen.push(p.clone());
                let dlog = self.dlog(&p)?;
                if !dlog.is_zero() {
                    terms.push(dlog);
                    elements.push(Some(El::poly(p)?));
                }
            }
        }
        Ok(match rational_combination(h, &terms)? {
            Combination::None => Found::None,
            Combination::Many => return Err("the exponentials have a relation"),
            Combination::One(q) => {
                let extra = extra.map(|_| q[0].clone());
                let powers = elements
                    .into_iter()
                    .zip(q)
                    .filter_map(|(e, n)| Some((e?, n)))
                    .filter(|(_, n)| !n.is_zero())
                    .collect();
                Found::One(LogDerivative { extra, powers })
            }
        })
    }

    /// The integer `n` for which `Dy + (n*eta + f)*y = 0` has a solution other
    /// than 0 in the first `level` levels. There is at most one where `eta` is
    /// the logarithmic derivative of a monomial over them.
    pub(super) fn cancelling_exponent(&self, level: usize, eta: &El, f: &El) -> R<Option<i64>> {
        let Found::One(found) = self.log_derivative(level, &f.neg(), Some(eta))? else {
            return Ok(None);
        };
        let n = found.extra.clone().unwrap_or_else(BigRational::zero);
        if !n.is_integer() || found.element(&self.ring)?.is_none() {
            return Ok(None);
        }
        let n = n.to_integer().to_i64().ok_or("an exponent is too large")?;
        Ok(Some(n))
    }

    pub(super) fn rational(&self, q: &BigRational) -> R<El> {
        rational(&self.ring, q)
    }
}

/// What [`Tower::log_derivative`] has found.
pub(super) enum Found {
    None,
    One(LogDerivative),
}
