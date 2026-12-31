//! `Mul._eval_expand_mul` for products of polynomials in plain symbols
//! with rational coefficients: the terms are multiplied as monomials and
//! collected once, giving the same sum as distributing the factors pairwise
//! (`Mul._expandsums`) and adding at every step.

use super::num::Coeff;
use crate::expr::{Context, Expr, Node};
use crate::number::Number;
use std::collections::HashMap;

/// A monomial: distinct plain symbols with their (positive) exponents, in
/// the canonical order of the symbols.
type Monomial = Vec<(Expr, u64)>;

/// A term `c*x**i*y**j*...` with an exact nonzero coefficient `c`.
fn parse_term(e: &Expr) -> Option<(Coeff, Monomial)> {
    match e.node() {
        Node::Number(n) if n.is_exact() && !n.is_zero() => Some((Coeff::Num(n.clone()), vec![])),
        Node::Mul(xs) if !e.is_ordered() => {
            let mut coeff = None;
            let mut mono = Vec::with_capacity(xs.len());
            for f in xs.iter() {
                match f.node() {
                    Node::Number(n) if n.is_exact() && !n.is_zero() && coeff.is_none() => {
                        coeff = Some(Coeff::Num(n.clone()));
                    }
                    _ => {
                        let (x, k) = power(f)?;
                        if mono.iter().any(|(y, _)| *y == x) {
                            return None;
                        }
                        mono.push((x, k));
                    }
                }
            }
            if mono.is_empty() {
                return None;
            }
            mono.sort_unstable_by(|a, b| a.0.cmp(&b.0));
            Some((coeff.unwrap_or_else(|| Coeff::int(1)), mono))
        }
        _ => power(e).map(|p| (Coeff::int(1), vec![p])),
    }
}

/// `x` or `x**k` (an integer `k >= 2`) for a plain commuting symbol `x`.
fn power(e: &Expr) -> Option<(Expr, u64)> {
    let plain = |b: &Expr| {
        matches!(b.node(), Node::Symbol(s) if s.subclass().is_none() && !s.is_wild())
            && !b.maybe_nc()
    };
    match e.node() {
        Node::Symbol(_) if plain(e) => Some((e.clone(), 1)),
        Node::Pow([b, x]) if plain(b) => match x.node() {
            Node::Number(Number::Integer(k)) => k
                .to_u32()
                .filter(|k| *k >= 2)
                .map(|k| (b.clone(), u64::from(k))),
            _ => None,
        },
        _ => None,
    }
}

/// The product of two monomials, or `None` if an exponent overflows.
fn mul_monomials(a: &Monomial, b: &Monomial) -> Option<Monomial> {
    let mut out = Vec::with_capacity(a.len() + b.len());
    let (mut i, mut j) = (0, 0);
    while i < a.len() && j < b.len() {
        match a[i].0.cmp(&b[j].0) {
            std::cmp::Ordering::Less => {
                out.push(a[i].clone());
                i += 1;
            }
            std::cmp::Ordering::Greater => {
                out.push(b[j].clone());
                j += 1;
            }
            std::cmp::Ordering::Equal => {
                out.push((a[i].0.clone(), a[i].1.checked_add(b[j].1)?));
                i += 1;
                j += 1;
            }
        }
    }
    out.extend_from_slice(&a[i..]);
    out.extend_from_slice(&b[j..]);
    Some(out)
}

type Terms = HashMap<Monomial, Coeff, crate::hash::MixBuildHasher>;

impl Context {
    /// `Mul(*plain)*Mul(*[Add(*s) for s in sums])` expanded, when every
    /// factor and every term of the sums is a monomial in plain symbols
    /// with a rational coefficient; otherwise `None`.
    pub(super) fn distribute_monomials(&self, plain: &[Expr], sums: &[Vec<Expr>]) -> Option<Expr> {
        // Equal expressions are then identical, so it does not matter
        // which of the memoized intermediate results the pairwise
        // expansion would have reused.
        if crate::expr::variants_alive() {
            return None;
        }
        let mut coeff = Coeff::int(1);
        let mut mono: Monomial = Vec::new();
        for f in plain {
            let (c, m) = parse_term(f)?;
            coeff = coeff.mul(&c);
            mono = mul_monomials(&mono, &m)?;
        }
        let parsed: Vec<Vec<(Coeff, Monomial)>> = sums
            .iter()
            .map(|s| s.iter().map(parse_term).collect::<Option<Vec<_>>>())
            .collect::<Option<_>>()?;
        let mut terms: Terms = Terms::default();
        terms.insert(mono, coeff);
        for sum in &parsed {
            // Each term has a list of its symbols and becomes an expression.
            let symbols = |m: Option<&Monomial>| m.map_or(0, Vec::len);
            let size = 2 + symbols(terms.keys().next()) + symbols(sum.first().map(|t| &t.1));
            bela_par::work::charge(terms.len() * sum.len() * size);
            if bela_par::work::stop() {
                // The pairwise expansion stops at once, too.
                return None;
            }
            let mut next =
                Terms::with_capacity_and_hasher(terms.len() * sum.len(), Default::default());
            for (m, c) in &terms {
                if bela_par::work::stop() {
                    return None;
                }
                for (tc, tm) in sum {
                    let product = mul_monomials(m, tm)?;
                    let value = c.mul(tc);
                    match next.entry(product) {
                        std::collections::hash_map::Entry::Occupied(mut o) => {
                            let sum = o.get().add(&value);
                            *o.get_mut() = sum;
                        }
                        std::collections::hash_map::Entry::Vacant(v) => {
                            v.insert(value);
                        }
                    }
                }
            }
            next.retain(|_, c| !c.is_zero());
            terms = next;
        }
        let args = terms
            .into_iter()
            .map(|(m, c)| self.monomial_term(&c, m))
            .collect();
        Some(self.add_(args))
    }

    /// `c*x**i*y**j*...` as `Add.flatten` builds a collected term.
    fn monomial_term(&self, c: &Coeff, m: Monomial) -> Expr {
        let mut factors: Vec<Expr> = m
            .into_iter()
            .map(|(x, k)| {
                if k == 1 {
                    x
                } else {
                    // Exponents are sums of `u32`s.
                    self.raw_pow(&x, &self.int(k as i64))
                }
            })
            .collect();
        if factors.is_empty() {
            return c.expr(self);
        }
        if c.is_one() {
            return if factors.len() == 1 {
                factors.pop().unwrap()
            } else {
                self.raw_mul(factors)
            };
        }
        if factors.len() == 1 {
            return self.mul_(vec![c.expr(self), factors.pop().unwrap()]);
        }
        factors.push(c.expr(self));
        self.raw_mul(factors)
    }
}
