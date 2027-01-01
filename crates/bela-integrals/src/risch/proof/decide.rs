//! Whether an element of a tower has an elementary integral, as far as a
//! proof that it has none goes.
//!
//! Each step leaves an element that has an elementary integral where the one
//! before has: Hermite reduction takes the multiple poles away, the residues
//! at the simple ones must be constants, and the coefficients of the powers of
//! the top monomial must be derivatives, or solve a Risch differential
//! equation (Bronstein, "Symbolic Integration I", 2nd ed., chapter 5). The
//! first condition that fails is the proof. They hold for constants in any
//! extension of `Q(I)`.
//!
//! An integrand may have a factor `T` that is a radical: `T**n` is a rational
//! function of monomials, and no smaller power is. The automorphisms with
//! `T -> r*T` for the roots of unity `r` commute with the derivation, so a sum
//! of elements with different radicals has an elementary integral only if each
//! one has. For `T*g` with a radical `T` free of the top monomial all of the
//! above holds over the level below with `T`, and `D(T*y)` is
//! `T*(Dy + y*DT/T)`: the steps work with `g` and [`Radical::twist`].
use super::field::{El, R, Refusal, Up, exact_quotient, has};
use super::tower::{Kind, Tower};
use bela_polys::rings::SPoly;
use num_rational::BigRational;

/// A radical `T`: a product of powers `p**n` of irreducible polynomials.
pub(super) struct Radical {
    pub(super) roots: Vec<(SPoly, BigRational)>,
    /// `DT/T`. It can be free of a monomial that `T` has: for `T = t**(1/2)`
    /// with an exponential `t`.
    pub(super) twist: El,
}

impl Radical {
    fn has(&self, v: usize) -> bool {
        self.twist.has(v) || self.roots.iter().any(|(p, _)| has(p, v))
    }
}

/// The condition that fails.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Obstruction {
    /// A residue that is not constant.
    Residue,
    /// The coefficient of a power of an exponential: its Risch differential
    /// equation has no solution.
    Equation,
    /// The leading coefficient of a polynomial in a primitive monomial is no
    /// derivative, up to a multiple of the derivative of the monomial.
    Coefficient,
    /// The integrand has a function without an algebraic differential equation
    /// over the other ones, and none of its derivatives.
    Hypertranscendental,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Verdict {
    NotElementary(Obstruction),
    /// There is no proof, or there is an elementary integral.
    Open(Refusal),
}

use Verdict::{NotElementary, Open};

const ELEMENTARY: Refusal = "no step excludes an elementary integral";

impl Tower {
    /// The integral of `T*f` for an element `f` of the first `level` levels,
    /// or of `f` without a radical.
    pub(super) fn decide(&self, level: usize, radical: Option<&Radical>, f: &El) -> R<Verdict> {
        if f.is_zero() {
            return Ok(Open(ELEMENTARY));
        }
        let Some(top) = level.checked_sub(1).and_then(|n| self.monomials.get(n)) else {
            // A constant, or one times a radical of constants.
            return Ok(Open(ELEMENTARY));
        };
        let v = top.var;
        if radical.is_some_and(|t| t.has(v)) {
            return Ok(Open("a radical has every monomial"));
        }
        let twist = radical.map(|t| &t.twist);
        let twisted = |y: &El| -> R<El> {
            let d = self.derivative(y)?;
            match twist {
                Some(t) => d.add(&t.mul(y)?),
                None => Ok(d),
            }
        };

        // The poles other than the one of an exponential at 0.
        let mut f = f.clone();
        for (p, orders) in self.poles(top, &[&f.clone()])? {
            for order in (2..=orders[0]).rev() {
                let power = p.pow(order as usize);
                if f.denom().rem(&power).map_or(true, |r| !r.is_zero()) {
                    continue;
                }
                let rest = exact_quotient(f.denom(), &power)?;
                let modulus = Up::of_poly(&p, v)?;
                let dp = self.derivative_in(&modulus, v)?.rem(&modulus)?;
                let below = Up::of_poly(&rest, v)?
                    .rem(&modulus)?
                    .mul(&dp)?
                    .scale(&self.int(1 - order)?)?
                    .inverse_mod(&modulus)?;
                let numerator = Up::of_poly(f.numer(), v)?
                    .rem(&modulus)?
                    .mul(&below)?
                    .rem(&modulus)?
                    .el(v, &self.ring)?;
                let part = numerator.div(&El::poly(p.pow(order as usize - 1))?)?;
                f = f.sub(&twisted(&part)?)?;
            }
        }
        let mut reduced = f.clone();
        for (p, orders) in self.poles(top, &[&f])? {
            if orders[0] != 1 {
                return Err("a multiple pole is left");
            }
            let residue = self.residue(&f, &p, v)?;
            if !self.is_constant_residue(&residue, &p, v, twist)? {
                return Ok(NotElementary(Obstruction::Residue));
            }
            if residue.is_zero() {
                return Err("a pole has no residue");
            }
            if twist.is_some() {
                return Ok(Open("a radical times a residue is constant"));
            }
            // The logarithms leave the other part, for an exponential up to a
            // constant times its logarithmic derivative, which has an
            // elementary integral.
            let modulus = Up::of_poly(&p, v)?;
            let dp = self.derivative_in(&modulus, v)?;
            let numerator = residue.mul(&dp)?.rem(&modulus)?.el(v, &self.ring)?;
            reduced = reduced.sub(&numerator.div(&El::poly(p)?)?)?;
        }
        if !self.is_reduced(top, &reduced)? {
            return Err("a pole is left");
        }

        match top.kind {
            Kind::Exponential => {
                let low = reduced.denom().degree_in(v).unwrap_or(0) as i64;
                let shifted = reduced.mul(&El::var(&self.ring, v).pow(low)?)?;
                let p = Up::of(&shifted, v)?;
                let mut open = None;
                for n in (0..=p.deg()).filter(|n| *n != low) {
                    let c = p.coeff(n, &self.ring);
                    if c.is_zero() {
                        continue;
                    }
                    let mut g = top.eta.mul(&self.int(n - low)?)?;
                    if let Some(t) = twist {
                        g = g.add(t)?;
                    }
                    match self.solve(level - 1, &g, &[c]) {
                        Ok(found) if found.iter().all(|s| s.constants[0].is_zero()) => {
                            return Ok(NotElementary(Obstruction::Equation));
                        }
                        Ok(_) => {}
                        Err(e) => open = Some(e),
                    }
                }
                let rest = self.decide(level - 1, radical, &p.coeff(low, &self.ring))?;
                Ok(match (rest, open) {
                    (Open(_), Some(e)) => Open(e),
                    (rest, _) => rest,
                })
            }
            Kind::Primitive => {
                let t = El::var(&self.ring, v);
                let mut p = Up::of(&reduced, v)?;
                while p.deg() > 0 {
                    let n = p.deg();
                    let lead = p.lc()?.clone();
                    let (f, g) = match twist {
                        Some(t) => (t.clone(), vec![lead]),
                        None => (self.zero(), vec![lead, top.eta.clone()]),
                    };
                    let found = self.solve(level - 1, &f, &g)?;
                    let Some(s) = found.iter().find(|s| !s.constants[0].is_zero()) else {
                        return Ok(NotElementary(Obstruction::Coefficient));
                    };
                    let mut part = s.y.mul(&t.pow(n)?)?;
                    if let Some(c) = s.constants.get(1) {
                        let c = c.div(&self.int(n + 1)?)?;
                        part = part.sub(&c.mul(&t.pow(n + 1)?)?)?;
                    }
                    let part = twisted(&part.div(&s.constants[0])?)?;
                    p = p.sub(&Up::of(&part, v)?)?;
                    if p.deg() >= n {
                        return Err("a degree doesn't decrease");
                    }
                }
                if twist.is_none() && !top.elementary {
                    return self.decide_up_to(level - 1, &p.coeff(0, &self.ring), &top.eta);
                }
                self.decide(level - 1, radical, &p.coeff(0, &self.ring))
            }
        }
    }

    /// Whether `f - c*eta` has no elementary integral for any constant `c`: what
    /// is left where the integral of `eta` is a function in the integrand that
    /// isn't elementary.
    fn decide_up_to(&self, level: usize, f: &El, eta: &El) -> R<Verdict> {
        let open = Ok(Open("the rest may be a multiple of a special function"));
        let Some(top) = level.checked_sub(1).and_then(|n| self.monomials.get(n)) else {
            return open;
        };
        if f.is_zero()
            || top.kind != Kind::Exponential
            || !self.is_reduced(top, f)?
            || !self.is_reduced(top, eta)?
        {
            return open;
        }
        let v = top.var;
        let low = [f, eta].map(|e| e.denom().degree_in(v).unwrap_or(0) as i64);
        let low = low[0].max(low[1]);
        let t = El::var(&self.ring, v).pow(low)?;
        let (p, q) = (Up::of(&f.mul(&t)?, v)?, Up::of(&eta.mul(&t)?, v)?);
        for n in (0..=p.deg()).filter(|n| *n != low) {
            let c = p.coeff(n, &self.ring);
            if c.is_zero() {
                continue;
            }
            let g = top.eta.mul(&self.int(n - low)?)?;
            let found = self.solve(level - 1, &g, &[c, q.coeff(n, &self.ring)])?;
            if found.iter().all(|s| s.constants[0].is_zero()) {
                return Ok(NotElementary(Obstruction::Equation));
            }
        }
        let (c, d) = (p.coeff(low, &self.ring), q.coeff(low, &self.ring));
        self.decide_up_to(level - 1, &c, &d)
    }

    /// Whether the residue, times the radical for `twist`, is constant at the
    /// roots `r` of `p`, which the radical is free of: with `Dr = (Dt - Dp/p')(r)`.
    fn is_constant_residue(&self, e: &Up, p: &SPoly, v: usize, twist: Option<&El>) -> R<bool> {
        let p = Up::of_poly(p, v)?;
        let slope = p.diff()?.inverse_mod(&p)?;
        let moved = e
            .diff()?
            .mul(&self.derivative_in(&p, v)?)?
            .rem(&p)?
            .mul(&slope)?;
        let mut d = self.derivative_in(e, v)?.sub(&moved)?;
        if let Some(t) = twist {
            d = d.add(&e.scale(t)?)?;
        }
        Ok(d.rem(&p)?.is_zero())
    }

    /// The tower in another order, with the monomial `at` last: it has to be
    /// primitive or exponential over all others.
    pub(super) fn with_last(&self, at: usize) -> Option<Tower> {
        let v = self.monomials[at].var;
        let mut others = self.monomials.iter().enumerate();
        if others.any(|(i, m)| i != at && m.eta.has(v)) {
            return None;
        }
        let mut tower = self.clone();
        let m = tower.monomials.remove(at);
        tower.monomials.push(m);
        Some(tower)
    }

    /// [`Tower::decide`] for a radical, over the orders of the monomials that
    /// have one without it last.
    pub(super) fn decide_radical(&self, radical: &Radical, f: &El) -> R<Verdict> {
        let mut verdict = Open("a radical has every monomial");
        for at in (0..self.monomials.len()).rev() {
            if radical.has(self.monomials[at].var) {
                continue;
            }
            let Some(tower) = self.with_last(at) else {
                continue;
            };
            match tower.decide(tower.monomials.len(), Some(radical), f) {
                Ok(NotElementary(o)) => return Ok(NotElementary(o)),
                Ok(open) => verdict = open,
                Err(e) => verdict = Open(e),
            }
        }
        for at in (0..self.monomials.len()).rev() {
            let Some(tower) = self.with_last(at) else {
                continue;
            };
            match tower.decide_by_series(&radical.roots, f) {
                Ok(NotElementary(o)) => return Ok(NotElementary(o)),
                Ok(_) => {}
                Err(e) => verdict = Open(e),
            }
        }
        Ok(verdict)
    }

    /// `T*f` for the product `T` of `p**n` over `roots`, by its expansion at 0
    /// in the last monomial `t`, an exponential. With `T0` the value of `T`
    /// there, all functions are series in `t` over the level below with such
    /// roots. In `v + sum(c*log(u))` the logarithm of `u = u0*t**s*(1 + ...)` is
    /// the one of `u0*t**s` plus a series without a constant term. So for
    /// `k != 0` the coefficient of `t**k` is the one of a derivative, and for
    /// `T0*h` there is a `y` in the level below with
    /// `Dy + (k*eta + D(T0)/T0)*y = h`.
    fn decide_by_series(&self, roots: &[(SPoly, BigRational)], f: &El) -> R<Verdict> {
        const TERMS: usize = 4;
        let level = self.monomials.len();
        let Some(top) = self.monomials.last() else {
            return Ok(Open(ELEMENTARY));
        };
        if top.kind != Kind::Exponential || f.is_zero() {
            return Ok(Open("a radical has every monomial"));
        }
        let (v, ring) = (top.var, &self.ring);
        // The coefficients from the lowest one on, and its exponent.
        let lowest = |p: &SPoly| -> R<(usize, Vec<El>)> {
            let p = Up::of_poly(p, v)?;
            let n = p.0.iter().position(|c| !c.is_zero()).ok_or("a zero")?;
            let c = (n..n + TERMS).map(|i| p.coeff(i as i64, ring)).collect();
            Ok((n, c))
        };
        let product = |a: &[El], b: &[El]| -> R<Vec<El>> {
            (0..TERMS)
                .map(|n| (0..=n).try_fold(self.zero(), |s, i| s.add(&a[i].mul(&b[n - i])?)))
                .collect()
        };
        // `(a/a[0])**n` by the recurrence from its logarithmic derivative.
        let power = |a: &[El], n: &BigRational| -> R<Vec<El>> {
            let first = a[0].inverse()?;
            let mut r = vec![self.one()];
            for k in 1..TERMS {
                let mut sum = self.zero();
                for j in 1..=k {
                    let weight = n * BigRational::from_integer(j.into())
                        - BigRational::from_integer((k - j).into());
                    let term = a[j].mul(&first)?.mul(&r[k - j])?;
                    sum = sum.add(&term.mul(&self.rational(&weight)?)?)?;
                }
                r.push(sum.div(&self.int(k as i64)?)?);
            }
            Ok(r)
        };
        let (above, a) = lowest(f.numer())?;
        let (below, b) = lowest(f.denom())?;
        let scale = b[0].inverse()?;
        let mut series = product(&a, &power(&b, &BigRational::from_integer((-1).into()))?)?;
        let mut twist = self.zero();
        for (p, n) in roots {
            let (order, c) = lowest(p)?;
            if order != 0 {
                return Ok(Open("a radical has every monomial"));
            }
            series = product(&series, &power(&c, n)?)?;
            let first = self.derivative(&c[0])?.div(&c[0])?;
            twist = twist.add(&first.mul(&self.rational(n)?)?)?;
        }
        for (i, h) in series.iter().enumerate() {
            let k = above as i64 - below as i64 + i as i64;
            if k == 0 || h.is_zero() {
                continue;
            }
            let g = top.eta.mul(&self.int(k)?)?.add(&twist)?;
            let found = self.solve(level - 1, &g, &[h.mul(&scale)?])?;
            if found.iter().all(|s| s.constants[0].is_zero()) {
                return Ok(NotElementary(Obstruction::Equation));
            }
        }
        Ok(Open(ELEMENTARY))
    }
}

/// Whether `p` has one of the generators.
pub(super) fn has_any(p: &SPoly, vars: &[usize]) -> bool {
    vars.iter().any(|&v| has(p, v))
}
