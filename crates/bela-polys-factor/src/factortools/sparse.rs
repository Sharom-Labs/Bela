//! Gauss's lemma in a sparse coefficient ring, before dense Wang lifting.

use super::*;
use crate::rings::{Gen, PolyRing, SPoly};

pub(super) fn linear_content(f: &Dmp, u: usize) -> PResult<Option<(Coef, Factors<Dmp>)>> {
    let ring = PolyRing::new((0..=u).map(|i| Gen::named(&format!("x{i}"))).collect(), ZZ);
    let f = SPoly::from_dense(&ring, f);
    Ok(split(&f)?.map(|(c, factors)| {
        let mut factors: Vec<_> = factors
            .into_iter()
            .map(|(g, m)| (g.to_dense(), m))
            .collect();
        sort_dmp_factors(&mut factors);
        (c, factors)
    }))
}

fn split(f: &SPoly) -> PResult<Option<(Coef, Factors<SPoly>)>> {
    let ring = &f.ring;
    let n = ring.ngens();
    if n < 3 {
        return Ok(None);
    }
    // Use any degree-one generator, not just the first in lex order.
    // Small coefficient slices make the exact content computation cheaper.
    let Some(i) = (0..n)
        .filter(|&i| f.degree_in(i) == Some(1))
        .min_by_key(|&i| {
            let a = f.terms.keys().filter(|m| m[i] == 1).count();
            a.min(f.terms.len() - a)
        })
    else {
        return Ok(None);
    };
    let smaller = SPoly::ring_without(ring, i);
    let a = f.coeff_wrt(i, 1).set_ring(&smaller)?;
    let b = f.coeff_wrt(i, 0).set_ring(&smaller)?;
    let (h, a, b) = match a.cofactors(&b) {
        Ok(result) => result,
        Err(PolyError::HeuristicGCDFailed) => return Ok(None),
        Err(e) => return Err(e),
    };
    // The cofactors have already been verified by exact division. Build
    // the primitive part from them instead of dividing the full input.
    let primitive = a
        .set_ring(ring)?
        .mul(&SPoly::generator(ring, i))
        .add(&b.set_ring(ring)?);
    // gcd(a,b) is the full coefficient content. The quotient is primitive
    // and linear over ZZ[other variables], hence irreducible by Gauss.
    let (coefficient, factors) = if h.is_ground() {
        (h.constant(), vec![])
    } else if let Some(result) = split(&h)? {
        result
    } else {
        let (c, fs) = dmp_zz_factor(&h.to_dense(), n - 2)?;
        (
            c,
            fs.into_iter()
                .map(|(g, m)| (SPoly::from_dense(&smaller, &g), m))
                .collect(),
        )
    };
    let mut out = vec![(primitive, 1)];
    for (factor, multiplicity) in factors {
        out.push((factor.set_ring(ring)?, multiplicity));
    }
    Ok(Some((coefficient, out)))
}
