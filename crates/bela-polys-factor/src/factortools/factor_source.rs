//! Integer-factorization entry traversal over the caller's coefficient kinds.
use super::{Dup, Factors};
pub use crate::densetools::integer_source::FactorHost;
use crate::domain::{Coef, Dom, PolyError};
use num_bigint::BigInt;
use num_traits::Zero as _;

#[derive(Debug)]
pub enum FactorError<E> {
    Protocol(E),
    Algebra(PolyError),
    DegreeCheck,
    Index,
}
impl<E> From<E> for FactorError<E> {
    fn from(error: E) -> Self {
        Self::Protocol(error)
    }
}
type Outcome<H> = Result<
    (
        <H as crate::densetools::reversion::RevertHost>::Scalar,
        Vec<(
            <H as crate::densetools::reversion::RevertHost>::Scalar,
            usize,
        )>,
    ),
    FactorError<<H as crate::densetools::reversion::RevertHost>::Error>,
>;

fn content<H: FactorHost>(h: &H, f: &[H::Scalar]) -> Result<Coef, FactorError<H::Error>> {
    let k = h.domain();
    let mut cont = k.zero();
    for coefficient in f {
        // FiniteField's inherited Field.gcd returns one without converting
        // or inspecting either operand (including an integer zero).
        cont = if k.is_ff() {
            k.one()
        } else {
            let coefficient = if *k == Dom::ZZ {
                Coef::Int(h.index_value(coefficient)?)
            } else {
                let numerator = h.index_value(&h.attribute(coefficient, "numerator")?)?;
                let denominator = h.index_value(&h.attribute(coefficient, "denominator")?)?;
                if denominator.is_zero() {
                    return Err(FactorError::Algebra(PolyError::ZeroDivision));
                }
                Coef::Rat(num_rational::BigRational::new(numerator, denominator))
            };
            k.try_gcd(&cont, &coefficient)
                .map_err(FactorError::Algebra)?
        };
        if *k != Dom::QQ && k.is_one(&cont) {
            break;
        }
    }
    Ok(cont)
}
fn encode<H: FactorHost>(h: &H, factors: Factors<Dup>) -> Vec<(H::Scalar, usize)> {
    factors
        .into_iter()
        .map(|(f, n)| (h.list(f.iter().map(|c| h.coefficient(c)).collect()), n))
        .collect()
}
fn content_integer(cont: Coef) -> BigInt {
    match cont {
        Coef::Int(n) | Coef::Mod(n) => n,
        Coef::Rat(q) => q.to_integer(),
        _ => unreachable!("content in ZZ, QQ, or a finite field"),
    }
}
fn irreducible<H: FactorHost>(h: &H, f: &[H::Scalar]) -> Result<bool, FactorError<H::Error>> {
    let cont = content(h, &f[1..])?;
    if cont.is_zero() {
        return Ok(false);
    }
    let n = content_integer(cont);
    for (p, _) in bela_ntheory::factorint(&n) {
        let p2 = &p * &p;
        if h.truth(&h.remainder(&f[0], &h.integer_scalar(&p))?)?
            && h.truth(&h.remainder(
                f.last().expect("nonempty polynomial"),
                &h.integer_scalar(&p2),
            )?)?
        {
            return Ok(true);
        }
    }
    Ok(false)
}

/// QQ and finite fields have successful early returns and cyclotomic paths.
/// Their eventual Zassenhaus failures must not be moved ahead of those paths.
pub fn factor<H: FactorHost>(h: &H, source: &H::Scalar) -> Outcome<H> {
    let k = h.domain();
    if !matches!(k, Dom::ZZ | Dom::QQ) && !k.is_ff() {
        return Err(FactorError::Algebra(PolyError::NotImplemented(format!(
            "this algorithm works over ZZ only, got {}",
            k.name()
        ))));
    }
    if *k == Dom::ZZ {
        if let Some(crate::densebasic::Dmp::L(f)) = h.canonical(source, 0) {
            let (cont, factors) = super::dup_zz_factor(&f).map_err(FactorError::Algebra)?;
            return Ok((h.coefficient(&cont), encode(h, factors)));
        }
    }
    if !h.truth(source)? {
        h.length(source)?;
        return Ok((h.zero(), vec![]));
    }
    let original = h.items(source)?;
    let mut cont = content(h, &original)?;
    let mut g = if k.is_one(&cont) {
        original.clone()
    } else {
        let typed = original
            .iter()
            .map(|c| h.decode(c))
            .collect::<Result<Vec<_>, _>>()?;
        crate::densearith::dup_quo_ground(&typed, &cont, k)
            .map_err(FactorError::Algebra)?
            .iter()
            .map(|c| h.coefficient(c))
            .collect()
    };
    let mut g_value = if k.is_one(&cont) {
        source.clone()
    } else {
        h.list(g.clone())
    };
    let n = g.len() as isize - 1;
    let leading = g.first().cloned().unwrap_or_else(|| h.zero());
    if h.less(&leading, &h.prime(0))? {
        cont = k.neg(&cont);
        g = g.iter().map(|c| h.neg(c)).collect::<Result<Vec<_>, _>>()?;
        g_value = h.list(g.clone());
    }
    if n <= 0 {
        return Ok((h.coefficient(&cont), vec![]));
    }
    if n == 1 {
        return Ok((h.coefficient(&cont), vec![(g_value.clone(), 1)]));
    }
    if crate::polyconfig::flag("USE_IRREDUCIBLE_IN_FACTOR") && irreducible(h, &g)? {
        return Ok((h.coefficient(&cont), vec![(g_value, 1)]));
    }
    let typed = g
        .iter()
        .map(|c| h.decode(c))
        .collect::<Result<Vec<_>, _>>()?;
    let squarefree = crate::sqfreetools::dup_sqf_part(&typed, k).map_err(FactorError::Algebra)?;
    let candidates = if crate::polyconfig::flag("USE_CYCLOTOMIC_FACTOR") {
        super::dup_zz_cyclotomic_factor_in(&squarefree, k).map_err(FactorError::Algebra)?
    } else {
        None
    };
    let candidates = match candidates {
        Some(candidates) => candidates,
        None if squarefree.len() == 2 => vec![squarefree.clone()],
        None if squarefree.is_empty() => return Err(FactorError::Index),
        None if *k == Dom::ZZ => {
            super::dup_zz_zassenhaus(&squarefree).map_err(FactorError::Algebra)?
        }
        None if matches!(k, Dom::FF(_)) => {
            // Zassenhaus first computes dup_max_norm: builtin abs has no
            // implementation for a modular coefficient. Do not substitute a
            // symmetric integer representative for that source operation.
            let Dom::FF(field) = k else { unreachable!() };
            return Err(FactorError::Algebra(PolyError::Type(format!(
                "bad operand type for abs(): '{}'",
                field.source_dtype_name()
            ))));
        }
        None => {
            // Rational coefficients have abs, but QQ.sqrt is unimplemented.
            return Err(FactorError::Algebra(PolyError::NotImplemented(
                String::new(),
            )));
        }
    };
    let typed_original = original
        .iter()
        .map(|c| h.decode(c))
        .collect::<Result<Vec<_>, _>>()?;
    let factors =
        super::dup_trial_division(&typed_original, &candidates, k).map_err(FactorError::Algebra)?;
    if factors
        .iter()
        .map(|(f, n)| (f.len() as isize - 1) * *n as isize)
        .sum::<isize>()
        != original.len() as isize - 1
    {
        return Err(FactorError::DegreeCheck);
    }
    Ok((h.coefficient(&cont), encode(h, factors)))
}

#[cfg(test)]
#[path = "factor_source/tests.rs"]
mod tests;
