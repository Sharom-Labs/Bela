//! Fraction-free monic normal forms over QQ. Scaling the complete working
//! dividend and remainder together avoids a rational normalization per update.

use num_bigint::BigInt;
use num_traits::{One as _, Zero as _};

use bela_par::work::charge;

use crate::domain::{Coef, Dom, PResult, PolyError, within_work};
use crate::rings::{PolyRing, SPoly, mono_div, mono_mul};

pub(super) fn normal_monic(f: &SPoly, divisors: &[SPoly]) -> PResult<SPoly> {
    if divisors.is_empty() {
        return f.monic();
    }
    // Single-word rational arithmetic is cheap; converting all reducers to ZZ
    // costs more than it saves there. Switch once coefficients need multiple
    // machine words, where repeated normalization dominates normal forms.
    let multiword = |p: &SPoly| {
        p.terms.values().any(|c| match c {
            Coef::Rat(q) => q.numer().bits() > 64 || q.denom().bits() > 64,
            Coef::Int(n) => n.bits() > 64,
            _ => false,
        })
    };
    if !matches!(f.k(), Dom::QQ) || !(multiword(f) || divisors.iter().any(multiword)) {
        return f.rem_many(divisors)?.monic();
    }
    fraction_free(f, divisors)
}

fn fraction_free(f: &SPoly, divisors: &[SPoly]) -> PResult<SPoly> {
    if divisors.is_empty() {
        return f.monic();
    }
    if !matches!(f.k(), Dom::QQ) {
        return f.rem_many(divisors)?.monic();
    }
    if divisors.iter().any(SPoly::is_zero) {
        return Err(PolyError::ZeroDivision);
    }
    if f.is_zero() {
        return Ok(f.clone());
    }
    if divisors.iter().any(|g| g.ring != f.ring) {
        return Err(PolyError::Value(
            "self and f must have the same ring".into(),
        ));
    }
    let ring = PolyRing::with_order(f.ring.symbols.clone(), Dom::ZZ, f.ring.order);
    let integral = |p: &SPoly| p.clear_denoms().1.set_ring(&ring);
    let mut p = integral(f)?;
    // Converting a term takes as long as a few steps with one.
    charge(4 * divisors.iter().map(|g| g.terms.len()).sum::<usize>());
    let gs: Vec<SPoly> = divisors.iter().map(integral).collect::<PResult<_>>()?;
    let lts: Vec<_> = gs.iter().map(SPoly::lt).collect();
    let mut r = SPoly::zero(&ring);
    while let Some((pm, pc)) = p.leading_term().map(|(m, c)| (m.clone(), c.clone())) {
        within_work()?;
        let mut divided = false;
        for (g, (gm, gc)) in gs.iter().zip(&lts) {
            let Some(m) = mono_div(&pm, gm) else {
                continue;
            };
            let (Coef::Int(pc), Coef::Int(gc)) = (&pc, gc) else {
                unreachable!("integer coefficients");
            };
            let common = crate::intgcd::gcd(pc, gc);
            let scale = Coef::Int(gc / &common);
            let factor = Coef::Int(-(pc / common));
            if !Dom::ZZ.is_one(&scale) {
                for c in p.terms.values_mut().chain(r.terms.values_mut()) {
                    *c = Dom::ZZ.mul(c, &scale);
                }
            }
            charge(g.terms.len() + (p.terms.len() + r.terms.len()) / 4);
            for (fm, fc) in &g.terms {
                p.iadd_term(mono_mul(fm, &m), Dom::ZZ.mul(fc, &factor));
            }
            // Remove only a COMMON content: independently making p and r
            // primitive would change the normal form, not just its scale.
            let mut content = BigInt::zero();
            for c in p.terms.values().chain(r.terms.values()) {
                let Coef::Int(c) = c else {
                    unreachable!("integer coefficients");
                };
                content = crate::intgcd::gcd(&content, c);
                if content.is_one() {
                    break;
                }
            }
            if !content.is_zero() && !content.is_one() {
                let content = Coef::Int(content);
                for c in p.terms.values_mut().chain(r.terms.values_mut()) {
                    *c = Dom::ZZ.exquo(c, &content)?;
                }
            }
            divided = true;
            break;
        }
        if !divided {
            r.iadd_term(pm.clone(), pc);
            p.terms.remove(&pm);
        }
    }
    r.set_ring(&f.ring)?.monic()
}

#[cfg(test)]
#[path = "normal/tests.rs"]
mod tests;
