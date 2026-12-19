//! `groebner_lcm` and `groebner_gcd`: the lcm as the generator of the
//! intersection of the ideals `(f)` and `(g)`, from a lex basis of
//! `t*f, (1 - t)*g` with a new variable `t` eliminated (Cox, Little and
//! O'Shea); the gcd as `f*g / lcm`.

use std::any::Any;
use std::sync::atomic::{AtomicU64, Ordering};

use super::{Method, groebner, monomial_lcm};
use crate::domain::{PResult, PolyError};
use crate::orderings::MonomialOrder;
use crate::rings::{Gen, GenKey, PolyRing, SPoly};

/// A generator no other is equal to (SymPy's `Dummy("t")`).
#[derive(Debug)]
struct Fresh(u64);

impl GenKey for Fresh {
    fn eq_key(&self, other: &dyn GenKey) -> bool {
        other
            .as_any()
            .downcast_ref::<Fresh>()
            .is_some_and(|o| o.0 == self.0)
    }
    fn hash_key(&self) -> u64 {
        self.0
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn name(&self) -> String {
        "t".into()
    }
}

fn fresh() -> Gen {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    Gen(std::sync::Arc::new(Fresh(
        NEXT.fetch_add(1, Ordering::Relaxed),
    )))
}

/// `groebner_lcm(f, g)`.
pub fn groebner_lcm(f: &SPoly, g: &SPoly) -> PResult<SPoly> {
    if f.ring != g.ring {
        return Err(PolyError::Value("Values should be equal".into()));
    }
    let ring = &f.ring;
    let k = &ring.dom;
    if f.is_zero() || g.is_zero() {
        return Ok(SPoly::zero(ring));
    }
    if f.terms.len() <= 1 && g.terms.len() <= 1 {
        let mut p = SPoly::zero(ring);
        p.iadd_term(monomial_lcm(&f.lm(), &g.lm()), k.lcm(&f.lc(), &g.lc()));
        return Ok(p);
    }
    let (fc, f) = f.primitive()?;
    let (gc, g) = g.primitive()?;
    let lcm = k.lcm(&fc, &gc);
    let mut symbols = vec![fresh()];
    symbols.extend(ring.symbols.iter().cloned());
    let t_ring = PolyRing::with_order(symbols, k.clone(), MonomialOrder::Lex);
    // `p` times `t**e`, negated with `neg`, into `out`.
    let lift = |out: &mut SPoly, p: &SPoly, e: usize, neg: bool| {
        for (m, c) in &p.terms {
            let mut m2 = vec![e];
            m2.extend(m);
            out.iadd_term(m2, if neg { k.neg(c) } else { c.clone() });
        }
    };
    let mut ff = SPoly::zero(&t_ring);
    lift(&mut ff, &f, 1, false);
    let mut gg = SPoly::zero(&t_ring);
    lift(&mut gg, &g, 0, false);
    lift(&mut gg, &g, 1, true);
    let basis = groebner(&[ff, gg], &t_ring, Method::Buchberger)?;
    let h = basis
        .iter()
        .find(|h| h.terms.keys().all(|m| m[0] == 0))
        .ok_or_else(|| PolyError::Value("no t-free basis element".into()))?;
    let mut out = SPoly::zero(ring);
    for (m, c) in &h.terms {
        out.iadd_term(m[1..].to_vec(), k.mul(c, &lcm));
    }
    Ok(out)
}

/// `groebner_gcd(f, g)`.
pub fn groebner_gcd(f: &SPoly, g: &SPoly) -> PResult<SPoly> {
    if f.ring != g.ring {
        return Err(PolyError::Value("Values should be equal".into()));
    }
    let k = f.ring.dom.clone();
    let (gcd, f, g) = if k.is_field() {
        (None, f.clone(), g.clone())
    } else {
        let (fc, f) = f.primitive()?;
        let (gc, g) = g.primitive()?;
        (Some(k.gcd(&fc, &gc)), f, g)
    };
    let (q, _) = f.mul(&g).div_many(&[groebner_lcm(&f, &g)?])?;
    let [h]: [SPoly; 1] = q
        .try_into()
        .map_err(|_| PolyError::Value("Length should be 1".into()))?;
    match gcd {
        Some(c) => Ok(h.mul_ground(&c)),
        None => h.monic(),
    }
}
