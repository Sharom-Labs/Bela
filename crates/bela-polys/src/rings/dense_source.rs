//! Dense-to-sparse publication without eagerly coercing source coefficients.
use super::{Monom, PolyRing, SPoly};
use crate::domain::Coef;
use std::sync::Arc;

pub trait DenseSourceHost {
    type Value;
    type Error;
    fn length(&self, value: &Self::Value) -> Result<usize, Self::Error>;
    fn item(&self, value: &Self::Value, index: usize) -> Result<Self::Value, Self::Error>;
    fn truth(&self, value: &Self::Value) -> Result<bool, Self::Error>;
    fn coefficient(&self, value: &Self::Value) -> Result<Coef, Self::Error>;
}

fn terms<H: DenseSourceHost>(
    h: &H,
    source: &H::Value,
    level: isize,
    monomial: &mut Monom,
    out: &mut Vec<(Monom, H::Value)>,
) -> Result<(), H::Error> {
    let count = h.length(source)?;
    // dmp_to_dict inserts the constant coefficient first at every level.
    for exponent in 0..count {
        let coefficient = h.item(source, count - exponent - 1)?;
        monomial.push(exponent);
        if level == 0 {
            if h.truth(&coefficient)? {
                out.push((monomial.clone(), coefficient));
            }
        } else {
            terms(h, &coefficient, level - 1, monomial, out)?;
        }
        monomial.pop();
    }
    Ok(())
}

/// IPolys.from_dense first constructs dmp_to_dict, then converts its values
/// through ring.from_dict, in dictionary insertion order. Coercing the dense
/// list beforehand reverses exception precedence and inspects discarded zeros.
pub fn from_dense<H: DenseSourceHost>(
    ring: &Arc<PolyRing>,
    h: &H,
    source: &H::Value,
) -> Result<SPoly, H::Error> {
    let mut raw = Vec::new();
    terms(
        h,
        source,
        ring.ngens() as isize - 1,
        &mut Vec::new(),
        &mut raw,
    )?;
    let mut converted = Vec::with_capacity(raw.len());
    for (monomial, coefficient) in raw {
        converted.push((monomial, h.coefficient(&coefficient)?));
    }
    Ok(SPoly::from_terms(ring, converted))
}

#[cfg(test)]
#[path = "dense_source/tests.rs"]
mod tests;
