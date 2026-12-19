//! Native monomial-to-coefficient queries on expressions.

use crate::options::PolyOpts;
use crate::prelude::*;
use bela_core::{Context, Error, Expr, Node, Result};

pub fn coefficients(c: &Context, expr: &Expr, symbols: &[Expr]) -> Result<Vec<(Expr, Expr)>> {
    c.check_owned(expr)?;
    c.check_all(symbols)?;
    if symbols.is_empty() {
        let mut entries: Vec<(Expr, Expr)> = Vec::new();
        for term in c.make_add_args(expr) {
            let (factor, monomial) = c.as_coeff_mul(&term);
            let coefficient = factor.expr(c);
            if let Some((_, sum)) = entries.iter_mut().find(|(key, _)| *key == monomial) {
                *sum = c.add_(vec![sum.clone(), coefficient]);
            } else if !coefficient.is_zero() {
                entries.push((monomial, coefficient));
            }
        }
        return Ok(entries);
    }
    if symbols.iter().any(|s| !matches!(s.node(), Node::Symbol(_))) {
        return Err(Error::Type("coefficient generators must be symbols".into()));
    }
    let polynomial = c.poly_new_opts(expr, &PolyOpts::with_gens(symbols))?;
    Ok(c.poly_terms(&polynomial)
        .into_iter()
        .filter_map(|(powers, value)| {
            if value.is_zero() {
                return None;
            }
            let key = c.mul_(
                polynomial
                    .gens
                    .iter()
                    .zip(powers)
                    .map(|(g, p)| c.pow_(g, &c.integer(num_bigint::BigInt::from(p))))
                    .collect(),
            );
            Some((key, value))
        })
        .collect())
}

pub fn coefficient_of(c: &Context, expr: &Expr, monomial: &Expr) -> Result<Expr> {
    c.check_owned(monomial)?;
    let valid = c.make_mul_args(monomial).iter().all(|e| match e.node() {
        Node::Symbol(_) => true,
        Node::Pow([base, power]) => matches!(base.node(), Node::Symbol(_))
            && matches!(power.as_number(), Some(bela_core::Number::Integer(n)) if !n.is_negative()),
        _ => e.is_one(),
    });
    if !valid {
        return Err(Error::Type(
            "coefficient_of expects a monomial in symbols".into(),
        ));
    }
    let vars: Vec<_> = if monomial.is_one() {
        c.free_symbols(expr)
    } else {
        c.free_symbols(monomial)
    }
    .into_iter()
    .collect();
    if vars.is_empty() && monomial.is_one() {
        return Ok(expr.clone());
    }
    Ok(coefficients(c, expr, &vars)?
        .into_iter()
        .find_map(|(key, value)| (&key == monomial).then_some(value))
        .unwrap_or_else(|| c.zero()))
}

#[cfg(test)]
mod tests;
