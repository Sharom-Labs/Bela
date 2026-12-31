//! A sum of products can share a high or fractional power of each base.
//! Remove the shared powers on the nonzero chart and solve the resulting
//! rational equation. Inspect the excluded boundary separately.

use num_rational::BigRational;
use num_traits::{ToPrimitive, Zero};

use crate::assume::{Fact, ask};
use crate::error::{Error, Result};
use crate::expr::{Compound, Context, Expr, Node};
use crate::prelude::{
    SolveLinearContextInternal as _, SolvesetContext as _, SolvesetContextInternal as _,
};
use crate::util::{has, has_where};

mod approximate;

// Limit the residual rational grammar, not the size of the shared exponent.
const MAX_OFFSET: i64 = 32;

fn rational(f: &Expr, x: &Expr) -> bool {
    if !has(f, x) {
        return f.as_number().is_some();
    }
    if f == x {
        return true;
    }
    match f.node() {
        Node::Add(args) | Node::Mul(args) => args.iter().all(|a| rational(a, x)),
        Node::Pow([b, e]) => small_integer(e) && rational(b, x),
        _ => false,
    }
}

fn small_integer(e: &Expr) -> bool {
    e.as_number()
        .and_then(|n| n.exact_value())
        .filter(|p| p.is_integer())
        .and_then(|p| p.to_i64())
        .is_some_and(|i| i.unsigned_abs() <= MAX_OFFSET as u64)
}

fn finite_roots(c: &Context, f: &Expr, x: &Expr, domain: &Expr) -> Result<Option<Vec<Expr>>> {
    let set = match c.solveset(f, x, domain) {
        Ok(set) => set,
        Err(Error::Polynomial(_) | Error::NotImplemented(_)) => return Ok(None),
        Err(e) => return Err(e),
    };
    Ok(match set.node() {
        Node::Compound(Compound::FiniteSet, roots) => Some(roots.to_vec()),
        _ if set == c.empty_set() => Some(vec![]),
        _ => None,
    })
}

pub(crate) fn roots(c: &Context, f: &Expr, x: &Expr, domain: &Expr) -> Result<Option<Vec<Expr>>> {
    let Node::Add(terms) = f.node() else {
        return Ok(None);
    };
    if f.needs_host() || f.has_units() {
        return Ok(None);
    }
    let factors: Vec<_> = terms.iter().map(|t| c.make_mul_args(t)).collect();
    let mut bases = Vec::new();
    for factor in factors.iter().flatten() {
        if let Node::Pow([base, e]) = factor.node()
            && has(base, x)
            && e.as_number().is_some()
            && !small_integer(e)
            && !bases.contains(base)
        {
            if !rational(base, x) {
                return Ok(None);
            }
            bases.push(base.clone());
        }
    }
    if bases.is_empty() || !c.free_symbols(f).iter().all(|v| v == x) {
        return Ok(None);
    }
    let mut exponents = vec![vec![BigRational::zero(); bases.len()]; terms.len()];
    let mut residual_terms = vec![];
    for (i, factors) in factors.iter().enumerate() {
        let mut remainder = vec![];
        for factor in factors {
            if let Some(j) = bases.iter().position(|b| b == factor) {
                exponents[i][j] += BigRational::from_integer(1.into());
            } else if let Node::Pow([base, exponent]) = factor.node()
                && let Some(j) = bases.iter().position(|b| b == base)
            {
                let Some(e) = exponent.as_number() else {
                    return Ok(None);
                };
                let Some(e) = e.exact_value() else {
                    return Ok(None);
                };
                exponents[i][j] += e;
            } else {
                if !rational(factor, x) {
                    return Ok(None);
                }
                remainder.push(factor.clone());
            }
        }
        residual_terms.push(remainder);
    }
    let minima: Vec<_> = (0..bases.len())
        .map(|j| exponents.iter().map(|e| &e[j]).min().unwrap())
        .collect();
    let offsets: Option<Vec<Vec<_>>> = exponents
        .iter()
        .map(|row| {
            row.iter()
                .zip(&minima)
                .map(|(e, min)| {
                    let offset = e - *min;
                    offset
                        .to_i64()
                        .filter(|v| offset.is_integer() && *v <= MAX_OFFSET)
                })
                .collect()
        })
        .collect();
    let Some(offsets) = offsets else {
        if has_where(f, |e| e.as_number().is_some_and(|n| !n.is_exact()))
            && (c.is_reals(domain) || c.is_complexes(domain))
        {
            return approximate::roots(c, x, &bases, &exponents, &residual_terms);
        }
        return Ok(None);
    };
    for (term, row) in residual_terms.iter_mut().zip(offsets) {
        for (base, n) in bases.iter().zip(row) {
            if n != 0 {
                term.push(c.pow_(base, &c.int(n)));
            }
        }
    }
    let residual = c.add_(residual_terms.into_iter().map(|v| c.mul_(v)).collect());
    let Some(candidates) = finite_roots(c, &residual, x, domain)? else {
        return Ok(None);
    };
    let mut out = vec![];
    let poles = c.simple_dens(f, std::slice::from_ref(x));
    'candidate: for candidate in candidates {
        let mut unknown = false;
        for b in bases.iter().chain(&poles) {
            let value = c.xreplace1(b, x, &candidate);
            match (ask(&value, Fact::Finite), ask(&value, Fact::Zero)) {
                (Some(false), _) | (_, Some(true)) => continue 'candidate,
                (Some(true), Some(false)) => {}
                _ => unknown = true,
            }
        }
        if unknown {
            // A root with undecidable domain membership is not certified.
            return Ok(None);
        }
        out.push(candidate);
    }
    for (j, base) in bases.iter().enumerate() {
        // A negative power of a zero base is undefined in the original
        // expression, even when clearing denominators creates a root there.
        if exponents.iter().any(|e| e[j] < BigRational::zero()) {
            continue;
        }
        let Some(boundary) = finite_roots(c, base, x, domain)? else {
            return Ok(None);
        };
        for value in boundary {
            let original = c.xreplace1(f, x, &value);
            match (ask(&original, Fact::Zero), ask(&original, Fact::Finite)) {
                (Some(true), Some(true)) => {
                    if !out.contains(&value) {
                        out.push(value);
                    }
                }
                (Some(false), _) | (_, Some(false)) => {}
                _ => return Ok(None),
            }
        }
    }
    Ok(Some(out))
}
