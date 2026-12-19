//! Sparse polynomial string layout, including rational monomial exponents.
use bela_polys::{
    domain::{Coef, Dom},
    rings::{Gen, PolyRing},
};

/// Runtime printing callbacks; sign, term order and power layout stay owned.
pub trait PolynomialStringHost {
    type Error;
    fn generator(&self, value: &Gen) -> Result<String, Self::Error>;
    fn coefficient(&self, domain: &Dom, value: &Coef) -> Result<String, Self::Error>;
    fn coefficient_factor(&self, domain: &Dom, value: &Coef) -> Result<String, Self::Error>;
}

pub fn sparse<
    E: num_traits::Zero + num_traits::One + PartialOrd + std::fmt::Display,
    H: PolynomialStringHost,
>(
    host: &H,
    ring: &PolyRing,
    terms: Vec<(Vec<E>, Coef)>,
    zero: bool,
) -> Result<String, H::Error> {
    let k = &ring.dom;
    if zero {
        return host.coefficient(k, &k.zero());
    }
    let symbols = ring
        .symbols
        .iter()
        .map(|g| host.generator(g))
        .collect::<Result<Vec<_>, _>>()?;
    let mut parts = Vec::new();
    for (monomial, coefficient) in terms {
        let negative = k.is_negative(&coefficient);
        parts.push(if negative { " - " } else { " + " }.to_owned());
        let text = if monomial.iter().all(|e| e.is_zero()) {
            let text = host.coefficient(k, &coefficient)?;
            match text.strip_prefix('-') {
                Some(rest) if negative => rest.to_owned(),
                _ => text,
            }
        } else {
            let coefficient = if negative {
                k.neg(&coefficient)
            } else {
                coefficient
            };
            if k.is_one(&coefficient) {
                String::new()
            } else {
                host.coefficient_factor(k, &coefficient)?
            }
        };
        let mut factors = Vec::new();
        for (i, exponent) in monomial.iter().take(symbols.len()).enumerate() {
            if exponent.is_zero() {
                continue;
            }
            if exponent.is_one() {
                factors.push(symbols[i].clone());
            } else {
                let power = exponent.to_string();
                factors.push(if exponent < &E::zero() || power.contains('/') {
                    format!("{}**({power})", symbols[i])
                } else {
                    format!("{}**{power}", symbols[i])
                });
            }
        }
        if !text.is_empty() {
            factors.insert(0, text);
        }
        parts.push(factors.join("*"));
    }
    if parts.is_empty() {
        return host.coefficient(k, &k.zero());
    }
    if parts.remove(0) == " - " {
        parts.insert(0, "-".to_owned());
    }
    Ok(parts.concat())
}

/// This codec is for the exact lexicographic expression-series family.
/// Other parent orders/domains keep their existing mathematical snapshots.
pub fn series_dictionary_parent(ring: &PolyRing) -> bool {
    ring.dom == Dom::QQ && ring.order == bela_polys::orderings::MonomialOrder::Lex
}

pub fn order_series_terms(terms: &mut [(Vec<num_rational::BigRational>, Coef)]) {
    terms.sort_by(|a, b| b.0.cmp(&a.0));
}

#[cfg(test)]
#[path = "polynomial_print/polynomial_publication_tests.rs"]
mod polynomial_publication_tests;
