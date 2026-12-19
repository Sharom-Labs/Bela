//! Independent certificates over QQ[x]. No calls to factor, resultant or sqf.
use crate::{Verdict, admissible, gcd::div_rem, local, polynomial::Normalizer};
use num_rational::BigRational as Q;
use num_traits::{One, Signed, Zero};
use bela_core::{Expr, Node};

#[derive(Clone, Debug)]
pub struct Factorization {
    pub unit: Expr,
    pub factors: Vec<(Expr, u32)>,
}

#[derive(Clone, Copy, Debug)]
pub enum FactorClaim {
    Irreducible,
    SquareFree,
}

fn unknown() -> Verdict {
    Verdict::Unknown {
        reason: "unsupported bounded QQ[x] certificate",
    }
}

pub(crate) fn polynomial(f: &Expr, x: &Expr) -> Option<Vec<Q>> {
    if !x.same_context(f) || !matches!(x.node(), Node::Symbol(_)) {
        return None;
    }
    let mut fuel = 1024;
    admissible(x, false, 0, &mut fuel).ok()?;
    admissible(f, false, 0, &mut fuel).ok()?;
    let ([_, p], true) = Normalizer::default().univariate([x, f]).ok()? else {
        return None;
    };
    (p.len() <= 17 && p.iter().all(bounded)).then_some(p)
}

fn bounded(q: &Q) -> bool {
    q.numer().bits().max(q.denom().bits()) <= 4096
}

fn contradiction(like: &Expr, method: &'static str) -> Verdict {
    local::equal(like, Q::one(), Q::zero(), method)
}

fn coprime(mut a: Vec<Q>, mut b: Vec<Q>, fuel: &mut usize) -> Option<bool> {
    while !b.is_empty() {
        let (_, r) = div_rem(a, &b, fuel)?;
        a = b;
        b = r;
    }
    Some(a.len() == 1)
}

pub(crate) fn multiply(a: &[Q], b: &[Q], fuel: &mut usize) -> Option<Vec<Q>> {
    let mut p = vec![Q::zero(); a.len() + b.len() - 1];
    for (i, a) in a.iter().enumerate() {
        for (j, b) in b.iter().enumerate() {
            *fuel = fuel.checked_sub(1)?;
            p[i + j] += a * b;
            if !bounded(&p[i + j]) {
                return None;
            }
        }
    }
    Some(p)
}

/// Certify normalized nonconstant blocks with exact reconstruction, and
/// either irreducibility (linear/quadratic) or square-freeness and pairwise coprimality.
pub fn check_factorization(f: &Expr, x: &Expr, out: &Factorization, mode: FactorClaim) -> Verdict {
    let Some(input) = polynomial(f, x) else {
        return unknown();
    };
    let Some(unit) = local::rational(&out.unit).filter(|_| f.same_context(&out.unit)) else {
        return unknown();
    };
    let method = match mode {
        FactorClaim::Irreducible => "QQ reconstruction and irreducibility",
        FactorClaim::SquareFree => "QQ reconstruction, square-freeness and coprime blocks",
    };
    if input.is_empty() || out.factors.len() > 16 {
        return unknown();
    }
    if unit.is_zero() {
        return contradiction(f, method);
    }
    let mut product = vec![unit];
    let mut preceding = Vec::new();
    let mut multiplicities = std::collections::BTreeSet::new();
    let mut fuel = 16384;
    for (factor, count) in &out.factors {
        let Some(p) = polynomial(factor, x) else {
            return unknown();
        };
        if p.len() < 2 || !p.last().is_some_and(One::is_one) || *count == 0 || *count > 16 {
            return contradiction(f, method);
        }
        if (p.len() - 1) * (*count as usize) + product.len() > input.len() {
            return contradiction(f, method);
        }
        match mode {
            FactorClaim::Irreducible => {
                if preceding.contains(&p) {
                    return contradiction(f, method);
                }
                match p.len() {
                    2 => (),
                    3 => {
                        let disc = &p[1] * &p[1] - &p[0] * Q::from_integer(4.into());
                        if !disc.is_negative()
                            && disc.numer().sqrt().pow(2) == *disc.numer()
                            && disc.denom().sqrt().pow(2) == *disc.denom()
                        {
                            return contradiction(f, method);
                        }
                    }
                    _ => return unknown(),
                }
            }
            FactorClaim::SquareFree => {
                if !multiplicities.insert(*count) {
                    return contradiction(f, method);
                }
                let derivative = p
                    .iter()
                    .enumerate()
                    .skip(1)
                    .map(|(i, q)| q * Q::from_integer(i.into()))
                    .collect();
                for q in std::iter::once(derivative).chain(preceding.iter().cloned()) {
                    match coprime(p.clone(), q, &mut fuel) {
                        Some(true) => (),
                        Some(false) => return contradiction(f, method),
                        None => return unknown(),
                    }
                }
            }
        }
        for _ in 0..*count {
            let Some(next) = multiply(&product, &p, &mut fuel) else {
                return unknown();
            };
            product = next;
        }
        preceding.push(p);
    }
    if product != input {
        return contradiction(f, method);
    }
    Verdict::ProvenByExactCheck { method }
}

/// Check both cofactor identities and a unit last Euclidean remainder.
pub fn check_cofactors(f: &Expr, g: &Expr, x: &Expr, claim: &[Expr; 3]) -> Verdict {
    let Some(a) = polynomial(f, x) else {
        return unknown();
    };
    let Some(b) = polynomial(g, x) else {
        return unknown();
    };
    let [d, u, v] = claim;
    let (Some(d), Some(u), Some(v)) = (polynomial(d, x), polynomial(u, x), polynomial(v, x)) else {
        return unknown();
    };
    let method = "monic gcd, exact cofactor reconstruction and coprimality";
    if a.is_empty() && b.is_empty() {
        return unknown();
    }
    if !d.last().is_some_and(One::is_one) {
        return contradiction(f, method);
    }
    let mut fuel = 16384;
    let mul = |w: &[Q], fuel: &mut usize| {
        if w.is_empty() {
            Some(Vec::new())
        } else {
            multiply(&d, w, fuel)
        }
    };
    let (Some(aa), Some(bb)) = (mul(&u, &mut fuel), mul(&v, &mut fuel)) else {
        return unknown();
    };
    if aa != a || bb != b {
        return contradiction(f, method);
    }
    match coprime(u, v, &mut fuel) {
        Some(true) => Verdict::ProvenByExactCheck { method },
        Some(false) => contradiction(f, method),
        None => unknown(),
    }
}

/// Check a signed resultant by elimination on its Sylvester matrix, rather than
/// the producer's polynomial remainder sequence.
pub fn check_resultant(f: &Expr, g: &Expr, x: &Expr, claimed: &Expr) -> Verdict {
    let (Some(mut a), Some(mut b), Some(value)) =
        (polynomial(f, x), polynomial(g, x), local::rational(claimed))
    else {
        return unknown();
    };
    if !f.same_context(claimed) {
        return unknown();
    }
    let method = "signed Sylvester determinant over QQ";
    if a.is_empty() || b.is_empty() {
        return local::equal(claimed, Q::zero(), value, method);
    }
    a.reverse();
    b.reverse();
    let (m, n) = (a.len() - 1, b.len() - 1);
    let size = m + n;
    if size > 12 {
        return unknown();
    }
    let mut rows = vec![vec![Q::zero(); size]; size];
    for (i, row) in rows[..n].iter_mut().enumerate() {
        row[i..i + a.len()].clone_from_slice(&a);
    }
    for (i, row) in rows[n..].iter_mut().enumerate() {
        row[i..i + b.len()].clone_from_slice(&b);
    }
    let mut det = Q::one();
    for k in 0..size {
        let Some(i) = (k..size).find(|&i| !rows[i][k].is_zero()) else {
            return local::equal(claimed, Q::zero(), value, method);
        };
        if i != k {
            rows.swap(i, k);
            det = -det;
        }
        let (top, rest) = rows.split_at_mut(k + 1);
        let pivot = &top[k];
        det *= &pivot[k];
        if !bounded(&det) {
            return unknown();
        }
        for row in rest {
            let ratio = &row[k] / &pivot[k];
            for j in k + 1..size {
                row[j] -= &ratio * &pivot[j];
                if !bounded(&row[j]) {
                    return unknown();
                }
            }
        }
    }
    local::equal(claimed, det, value, method)
}

#[cfg(test)]
#[path = "poly_cert/tests.rs"]
mod tests;
