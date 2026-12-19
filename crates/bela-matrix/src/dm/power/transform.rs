//! Kronecker exponent layout for dense exact polynomial matrix squares.
use super::PolyMatrix;
use num_traits::Zero;
use std::sync::Arc;
use bela_mp::bigprod::{MatrixTerm, square_polynomial_matrix};
use bela_polys::domain::{Coef, Dom};
use bela_polys::rings::SPoly;

pub(super) fn polynomial_square(m: &PolyMatrix, k: &Dom) -> Option<PolyMatrix> {
    let Dom::Poly(ring) = k else { return None };
    let gaussian = match ring.dom {
        Dom::ZZ => false,
        Dom::ZZ_I => true,
        _ => return None,
    };
    let arity = ring.symbols.len();
    let mut degrees = vec![0; arity];
    let mut terms = 0;
    for entry in m.data.iter() {
        let Coef::Poly(p) = entry else { return None };
        terms = terms.max(p.terms.len());
        for (monomial, _) in &p.terms {
            for (max, &degree) in degrees.iter_mut().zip(monomial) {
                *max = (*max).max(degree);
            }
        }
    }
    if terms < 16 {
        return None;
    }
    let radices = degrees
        .into_iter()
        .map(|d| d.checked_mul(2)?.checked_add(1))
        .collect::<Option<Vec<_>>>()?;
    let slots = radices.iter().try_fold(1usize, |n, r| n.checked_mul(*r))?;
    if slots > 8192 || slots > terms.checked_mul(terms)? {
        return None;
    }
    let mut indexed = Vec::with_capacity(m.data.len());
    for entry in m.data.iter() {
        let Coef::Poly(p) = entry else { return None };
        indexed.push(
            p.terms
                .iter()
                .map(|(monomial, coef)| {
                    let index = monomial
                        .iter()
                        .zip(&radices)
                        .rev()
                        .fold(0, |i, (&power, &radix)| i * radix + power);
                    let (real, imag) = match coef {
                        Coef::Int(v) => (v, None),
                        Coef::GInt(v) => (&v.0, Some(&v.1)),
                        _ => unreachable!("checked coefficient domain"),
                    };
                    MatrixTerm { index, real, imag }
                })
                .collect(),
        );
    }
    let entries = square_polynomial_matrix(&indexed, m.n, slots, gaussian)?;
    let data = entries
        .into_iter()
        .map(|p| {
            let terms = p.into_iter().enumerate().filter_map(|(mut i, (re, im))| {
                if re.is_zero() && im.is_zero() {
                    return None;
                }
                let monomial = radices
                    .iter()
                    .map(|radix| {
                        let exponent = i % radix;
                        i /= radix;
                        exponent
                    })
                    .collect();
                let coef = if gaussian {
                    Coef::GInt(Box::new((re, im)))
                } else {
                    Coef::Int(re)
                };
                Some((monomial, coef))
            });
            Coef::Poly(Arc::new(SPoly::from_terms(ring, terms)))
        })
        .collect();
    Some(PolyMatrix {
        n: m.n,
        data,
        scale: 2 * m.scale,
    })
}
