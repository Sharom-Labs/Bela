//! Sparse, bounded GCD certificates. Failed guesses never change the fallback.

use super::{MonomialOrder, PolyRing, SPoly};
use crate::domain::{Coef, Dom, PResult};
use crate::euclidtools::dup_inner_gcd;

impl SPoly {
    /// Exact division only, with a work cap for unsuccessful sparse guesses.
    pub(crate) fn exact_div_bounded(&self, divisor: &Self) -> PResult<Option<Self>> {
        if divisor.is_zero() {
            return Ok(None);
        }
        let term_limit = 4 * self.terms.len() + 64;
        let limit = term_limit.min(65536);
        let mut work = 16usize
            .saturating_mul(self.terms.len().saturating_add(divisor.terms.len()))
            .saturating_add(256);
        let mut pending = self.clone();
        let mut quotient = Self::zero(&self.ring);
        let (dm, dc) = divisor.lt();
        let k = self.k();
        for _ in 0..limit {
            bela_par::work::leave_sometimes();
            let Some((m, c)) = pending.leading_term() else {
                return Ok(Some(quotient));
            };
            if pending.terms.len() > term_limit || !bounded(c) {
                return Ok(None);
            }
            let Some((delta, value)) = self.term_div((m, c), (&dm, &dc))? else {
                return Ok(None);
            };
            let cancel_leading = m.len() == dm.len()
                && dm.len() == delta.len()
                && matches!(
                    (k, c, &dc),
                    (Dom::ZZ, Coef::Int(_), Coef::Int(_)) | (Dom::QQ, Coef::Rat(_), Coef::Rat(_))
                );
            let leading = cancel_leading.then(|| m.clone());
            let Some(remaining) = work.checked_sub(divisor.terms.len()) else {
                return Ok(None);
            };
            work = remaining;
            let negative = k.neg(&value);
            quotient.iadd_term(delta.clone(), value);
            if let Some(leading) = leading {
                // Exact coefficient and monomial division already proves this
                // cancellation. Do not multiply/add only to rediscover zero.
                pending.terms.remove(&leading);
            }
            for (m, c) in divisor.terms.iter() {
                if cancel_leading && m == &dm {
                    continue;
                }
                let Some(shifted) = m
                    .iter()
                    .zip(&delta)
                    .map(|(a, b)| a.checked_add(*b))
                    .collect::<Option<Vec<_>>>()
                else {
                    return Ok(None);
                };
                pending.iadd_term(shifted, k.mul(c, &negative));
            }
        }
        Ok(pending.is_zero().then_some(quotient))
    }

    /// Recover an affine cofactor from parallel univariate line images.
    /// Exact division and a degree-preserving coprimality certificate are
    /// required before accepting it. No probabilistic answer escapes.
    pub(crate) fn sparse_cofactor_gcd(&self, g: &Self) -> PResult<Option<(Self, Self, Self)>> {
        if !matches!(self.k(), Dom::ZZ | Dom::QQ)
            || self.ring.order != MonomialOrder::Lex
            || self.is_zero()
            || g.is_zero()
        {
            return Ok(None);
        }
        // Divisibility is particularly useful for coefficient contents.
        for (a, b, swap) in [(self, g, false), (g, self, true)] {
            if a.terms.len() >= b.terms.len()
                && let Some(q) = a.exact_div_bounded(b)?
            {
                let h = if self.k().is_field() {
                    b.monic()?
                } else if b.lc().as_int() < &0.into() {
                    b.neg()
                } else {
                    b.clone()
                };
                let unit = self.k().quo(&b.lc(), &h.lc())?;
                let one = Self::ground(&self.ring, unit.clone());
                let q = q.mul_ground(&unit);
                return Ok(Some(if swap { (h, one, q) } else { (h, q, one) }));
            }
        }
        let n = self.ring.ngens();
        let degree = |p: &Self| {
            p.terms
                .keys()
                .map(|m| m.iter().fold(0usize, |a, b| a.saturating_add(*b)))
                .max()
                .unwrap_or(0)
        };
        let (df, dg) = (degree(self), degree(g));
        if n < 3
            || df.max(dg) > 12
            || self.terms.len().max(g.terms.len()) > 4096
            || !self.terms.values().chain(g.terms.values()).all(bounded)
        {
            return Ok(None);
        }
        let qring = PolyRing::new(self.ring.symbols.clone(), Dom::QQ);
        // Small deterministic directions; unlucky images are simply rejected.
        for (trial, modulus) in [11, 13, 17].into_iter().enumerate() {
            let direction: Vec<_> = (0..n)
                .map(|i| ((i * (2 * trial + 3) + trial * 7) % modulus + 1) as i64)
                .collect();
            let f0 = self.line_image(&direction, None);
            let g0 = g.line_image(&direction, None);
            if f0.len() != df + 1 || g0.len() != dg + 1 {
                continue;
            }
            let (_, a, b) = dup_inner_gcd(&f0, &g0, self.k())?;
            let (source, base, swapped) = if a.len() == 2 {
                (self, a, false)
            } else if b.len() == 2 {
                (g, b, true)
            } else {
                continue;
            };
            let q = &Dom::QQ;
            let ratio = |p: &[Coef]| -> PResult<Coef> {
                q.quo(
                    &q.convert_from(&p[1], self.k())?,
                    &q.convert_from(&p[0], self.k())?,
                )
            };
            let constant = ratio(&base)?;
            let mut candidate = Self::ground(&qring, constant.clone());
            let mut slope = q.zero();
            let mut valid = true;
            for (i, &ai) in direction.iter().enumerate() {
                let fi = self.line_image(&direction, Some(i));
                let gi = g.line_image(&direction, Some(i));
                if fi.len() != df + 1 || gi.len() != dg + 1 {
                    valid = false;
                    break;
                }
                let (_, a, b) = dup_inner_gcd(&fi, &gi, self.k())?;
                let image = if swapped { b } else { a };
                if image.len() != 2 {
                    valid = false;
                    break;
                }
                let c = q.sub(&ratio(&image)?, &constant);
                slope = q.add(&slope, &q.mul(&c, &q.from_int(ai)));
                let mut m = vec![0; n];
                m[i] = 1;
                candidate.iadd_term(m, c);
            }
            if !valid || !q.is_one(&slope) {
                continue;
            }
            let candidate = if *self.k() == Dom::ZZ {
                candidate
                    .clear_denoms()
                    .1
                    .set_ring(&self.ring)?
                    .primitive()?
                    .1
            } else {
                candidate
            };
            let Some(h) = source.exact_div_bounded(&candidate)? else {
                continue;
            };
            let h = if *self.k() == Dom::ZZ {
                let mut h = h.primitive()?.1;
                if h.lc().as_int() < &0.into() {
                    h = h.neg();
                }
                h.mul_ground(&self.k().gcd(&self.content(), &g.content()))
            } else {
                h.monic()?
            };
            let Some(a) = self.exact_div_bounded(&h)? else {
                continue;
            };
            let Some(b) = g.exact_div_bounded(&h)? else {
                continue;
            };
            // Degree preservation rules out factors disappearing on the line.
            // Thus coprime images certify coprime multivariate cofactors.
            let al = a.line_image(&direction, None);
            let bl = b.line_image(&direction, None);
            if al.len() == degree(&a) + 1
                && bl.len() == degree(&b) + 1
                && dup_inner_gcd(&al, &bl, self.k())?.0.len() == 1
            {
                return Ok(Some((h, a, b)));
            }
        }
        Ok(None)
    }

    /// xi = direction[i]*t (+1 for the selected coordinate). Work depends
    /// on sparse support and total degree, not the recursive dense box.
    fn line_image(&self, direction: &[i64], shift: Option<usize>) -> Vec<Coef> {
        let k = self.k();
        // The certificate's degree bound keeps these tables small. Preserve
        // the domain's exact pow operation (including its coefficient kind),
        // but compute each direction power once rather than once per term.
        let mut degrees = vec![0; direction.len()];
        for m in self.terms.keys() {
            for (i, &power) in m.iter().enumerate() {
                degrees[i] = degrees[i].max(power);
            }
        }
        let powers: Vec<Vec<Coef>> = direction
            .iter()
            .zip(degrees)
            .map(|(&value, degree)| {
                let value = k.from_int(value);
                (0..=degree).map(|power| k.pow(&value, power)).collect()
            })
            .collect();
        let mut out = vec![];
        for (m, c) in self.terms.iter() {
            let total: usize = m.iter().sum();
            if out.len() <= total {
                out.resize(total + 1, k.zero());
            }
            let e = shift.map_or(0, |i| m[i]);
            let mut ground = c.clone();
            for (i, &power) in m.iter().enumerate() {
                if Some(i) != shift && power != 0 {
                    ground = k.mul(&ground, &powers[i][power]);
                }
            }
            let mut binomial = 1i64;
            for j in 0..=e {
                // Both domains here are exact (ZZ or QQ). Avoid allocating
                // identity coefficients and multiplying by direction^0.
                let term = if binomial == 1 {
                    ground.clone()
                } else {
                    k.mul(&ground, &k.from_int(binomial))
                };
                let term = match shift {
                    Some(i) if j != 0 => k.mul(&term, &powers[i][j]),
                    _ => term,
                };
                out[total - e + j] = k.add(&out[total - e + j], &term);
                if j < e {
                    binomial = binomial * (e - j) as i64 / (j + 1) as i64;
                }
            }
        }
        while out.last().is_some_and(Coef::is_zero) {
            out.pop();
        }
        out.reverse();
        out
    }
}

fn bounded(c: &Coef) -> bool {
    match c {
        Coef::Int(n) => n.bits() <= 4096,
        Coef::Rat(q) => q.numer().bits() <= 4096 && q.denom().bits() <= 4096,
        _ => false,
    }
}

#[cfg(test)]
#[path = "sparse_gcd/tests.rs"]
mod tests;

#[cfg(test)]
mod cancellation_tests;
