//! Monomial orders, from `sympy/polys/orderings.py`.
//!
//! An order maps a monomial to a sort key; `lex` compares the exponent
//! tuples, `grlex` the total degree first, `grevlex` the total degree and
//! then the reversed, negated exponents. The inverse orders (`ilex`, ...)
//! negate every number of the key.

use std::cmp::Ordering;

/// A monomial order of `sympy.polys.orderings`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum MonomialOrder {
    #[default]
    Lex,
    Grlex,
    Grevlex,
    Ilex,
    Igrlex,
    Igrevlex,
}

impl MonomialOrder {
    /// The order named `name` (`monomial_key(name)`).
    pub fn from_name(name: &str) -> Option<MonomialOrder> {
        Some(match name {
            "lex" => MonomialOrder::Lex,
            "grlex" => MonomialOrder::Grlex,
            "grevlex" => MonomialOrder::Grevlex,
            "ilex" => MonomialOrder::Ilex,
            "igrlex" => MonomialOrder::Igrlex,
            "igrevlex" => MonomialOrder::Igrevlex,
            _ => return None,
        })
    }

    /// `str(order)`.
    pub fn name(self) -> &'static str {
        match self {
            MonomialOrder::Lex => "lex",
            MonomialOrder::Grlex => "grlex",
            MonomialOrder::Grevlex => "grevlex",
            MonomialOrder::Ilex => "ilex",
            MonomialOrder::Igrlex => "igrlex",
            MonomialOrder::Igrevlex => "igrevlex",
        }
    }

    /// `order.is_global`.
    pub fn is_global(self) -> bool {
        matches!(
            self,
            MonomialOrder::Lex | MonomialOrder::Grlex | MonomialOrder::Grevlex
        )
    }

    /// The order an inverse order inverts, or `None` for a global one.
    pub fn base(self) -> MonomialOrder {
        match self {
            MonomialOrder::Ilex => MonomialOrder::Lex,
            MonomialOrder::Igrlex => MonomialOrder::Grlex,
            MonomialOrder::Igrevlex => MonomialOrder::Grevlex,
            o => o,
        }
    }

    /// `InverseOrder(order)`.
    pub fn inverse(self) -> MonomialOrder {
        match self {
            MonomialOrder::Lex => MonomialOrder::Ilex,
            MonomialOrder::Grlex => MonomialOrder::Igrlex,
            MonomialOrder::Grevlex => MonomialOrder::Igrevlex,
            MonomialOrder::Ilex => MonomialOrder::Lex,
            MonomialOrder::Igrlex => MonomialOrder::Grlex,
            MonomialOrder::Igrevlex => MonomialOrder::Grevlex,
        }
    }

    /// `order(monom)` with the nested tuples flattened: the flat key
    /// compares as SymPy's nested key does.
    pub fn key(self, monom: &[usize]) -> Vec<i64> {
        let total: i64 = monom.iter().map(|&e| e as i64).sum();
        let m = monom.iter().map(|&e| e as i64);
        let key: Vec<i64> = match self.base() {
            MonomialOrder::Lex => m.collect(),
            MonomialOrder::Grlex => std::iter::once(total).chain(m).collect(),
            _ => std::iter::once(total)
                .chain(monom.iter().rev().map(|&e| -(e as i64)))
                .collect(),
        };
        if self.is_global() {
            key
        } else {
            key.into_iter().map(|k| -k).collect()
        }
    }

    /// Compare two monomials by their keys.
    pub fn cmp(self, a: &[usize], b: &[usize]) -> Ordering {
        if self == MonomialOrder::Lex {
            return a.cmp(b);
        }
        self.key(a).cmp(&self.key(b))
    }
}

/// A monomial order as a sort key, for the algorithms (as
/// `distributedmodules`) that take SymPy's order callables.
pub trait MonomialKey {
    /// The key of `monom`; monomials compare as their keys.
    fn key(&self, monom: &[usize]) -> Vec<i64>;
}

impl MonomialKey for MonomialOrder {
    fn key(&self, monom: &[usize]) -> Vec<i64> {
        MonomialOrder::key(*self, monom)
    }
}

#[cfg(test)]
#[path = "orderings/tests.rs"]
mod tests;
