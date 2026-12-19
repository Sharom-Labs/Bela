//! Ordinals in Cantor normal form (`sympy/sets/ordinals.py`): `Ordinal`,
//! `OmegaPower`, `ord0` and `omega`, with their arithmetic, comparison and
//! printing.
//!
//! An `Ordinal`'s terms are `OmegaPower(exp, mult)`s, `w**exp*mult`, with
//! decreasing exponents; `ord0` has none and `omega`'s single term
//! `OmegaPower(1, 1)` isn't one of its (empty) arguments.
//!
//! Copyright (c) SymPy Development Team, BSD-3-Clause (ported code).
#[allow(unused_imports)]
use crate::prelude::*;

use std::cmp::Ordering;

use crate::error::{Error, Result};
use crate::expr::{Compound, Expr, Node};

/// Whether `e` is an `Ordinal` (or `ord0` or `omega`).
pub fn is_ordinal(e: &Expr) -> bool {
    matches!(
        e.node(),
        Node::Compound(
            Compound::Ordinal | Compound::OrdinalZero | Compound::OrdinalOmega,
            _
        )
    )
}

/// Whether `e` is an `OmegaPower`.
pub fn is_omega_power(e: &Expr) -> bool {
    matches!(e.node(), Node::Compound(Compound::OmegaPower, _))
}

/// The arithmetic of ordinals.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum OrdinalOp {
    Add,
    Mul,
    Pow,
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait OrdinalsContext {
    /// `OmegaPower(a, b)`: `b` a positive integer, `a` an ordinal or what
    /// `Ordinal.convert` takes.
    fn omega_power(&self, a: &Expr, b: &Expr) -> Result<Expr>;
    /// `Ordinal.convert(integer_value)`.
    fn ordinal_convert(&self, v: &Expr) -> Result<Expr>;
    /// `Ordinal(*terms)`: the exponents must decrease.
    fn ordinal_new(&self, terms: Vec<Expr>) -> Result<Expr>;
    /// `OmegaPower._compare_term`: by the exponents, then the
    /// multiplicities.
    fn omega_power_cmp(&self, a: &Expr, b: &Expr) -> Ordering;
    /// The order of two ordinals (`Ordinal.__lt__`): the first differing
    /// terms, else the number of terms.
    fn ordinal_cmp(&self, a: &Expr, b: &Expr) -> Ordering;
    /// `o` as an `OmegaPower`: itself, or `OmegaPower(0, o)`.
    fn as_omega_power(&self, o: &Expr) -> Result<Expr>;
    /// The comparison `a <op> b` of ordinals (`b` converted), as the
    /// Python operators `==`, `!=`, `<`, `<=`, `>` and `>=` give it: the
    /// truth, and whether it is a SymPy Boolean (a `<` that compared two
    /// multiplicities) rather than a Python `bool`.
    fn ordinal_compare(&self, op: &str, a: &Expr, b: &Expr) -> Result<(bool, bool)>;
    /// `a < b` for two `OmegaPower`s (`b` converted): the truth, and
    /// whether it is a SymPy Boolean.
    fn omega_power_lt(&self, a: &Expr, b: &Expr) -> Result<(bool, bool)>;
    /// The leading term (`Ordinal.leading_term`).
    fn ordinal_leading_term(&self, o: &Expr) -> Result<Expr>;
    /// The trailing term (`Ordinal.trailing_term`).
    fn ordinal_trailing_term(&self, o: &Expr) -> Result<Expr>;
    /// `is_successor_ordinal`: the last term is finite.
    fn ordinal_is_successor(&self, o: &Expr) -> bool;
    /// `a <op> b` for an ordinal `a` (`b` converted; `Pow` only of
    /// `omega`, else `None` for Python's `NotImplemented`).
    fn ordinal_arith(&self, op: OrdinalOp, a: &Expr, b: &Expr) -> Result<Option<Expr>>;
}

impl OrdinalsContext for crate::Context {
    fn omega_power(&self, a: &Expr, b: &Expr) -> Result<Expr> {
        crate::install();
        self.check_all([a, b])?;
        let positive = matches!(b.node(), Node::Number(n) if n.as_integer().is_some())
            && crate::assume::facts(b).positive() == Some(true);
        if !positive {
            return Err(Error::Type(
                "multiplicity must be a positive integer".into(),
            ));
        }
        let a = if is_ordinal(a) {
            a.clone()
        } else {
            self.ordinal_convert(a)?
        };
        Ok(self.intern(Node::Compound(
            Compound::OmegaPower,
            vec![a, b.clone()].into(),
        )))
    }
    fn ordinal_convert(&self, v: &Expr) -> Result<Expr> {
        crate::install();
        self.check(v)?;
        if matches!(v.node(), Node::Number(_)) && v.is_zero() {
            return Ok(self.ord0());
        }
        let t = self.omega_power(&self.zero(), v)?;
        self.ordinal_new(vec![t])
    }
    fn ordinal_new(&self, terms: Vec<Expr>) -> Result<Expr> {
        crate::install();
        self.check_all(&terms)?;
        if let Some(t) = terms.iter().find(|t| !is_omega_power(t)) {
            return Err(Error::Attribute(format!(
                "'{}' object has no attribute 'exp'",
                crate::order::class_name(t)
            )));
        }
        for w in terms.windows(2) {
            // powers[i] >= powers[i+1], as `not powers[i] < powers[i+1]`
            if self.ordinal_cmp(&w[0].args()[0], &w[1].args()[0]) == Ordering::Less {
                return Err(Error::InvalidArgument(
                    "powers must be in decreasing order".into(),
                ));
            }
        }
        Ok(self.intern(Node::Compound(Compound::Ordinal, terms.into())))
    }
    fn omega_power_cmp(&self, a: &Expr, b: &Expr) -> Ordering {
        crate::install();
        self.omega_power_order(a, b).0
    }
    fn ordinal_cmp(&self, a: &Expr, b: &Expr) -> Ordering {
        crate::install();
        self.ordinal_order(a, b).0
    }
    fn as_omega_power(&self, o: &Expr) -> Result<Expr> {
        crate::install();
        if is_omega_power(o) {
            Ok(o.clone())
        } else {
            self.omega_power(&self.zero(), o)
        }
    }
    fn ordinal_compare(&self, op: &str, a: &Expr, b: &Expr) -> Result<(bool, bool)> {
        crate::install();
        let b = self.as_ordinal(b)?;
        let (c, sympy) = self.ordinal_order(a, &b);
        let eq = self.ordinal_eq(a, &b);
        let lt = c == Ordering::Less;
        Ok(match op {
            "==" => (eq, false),
            "!=" => (!eq, false),
            "<" => (lt, sympy),
            // `self == other or self < other`
            "<=" => (eq || lt, !eq && sympy),
            ">" => (!(eq || lt), false),
            ">=" => (!lt, false),
            _ => return Err(Error::InvalidArgument(format!("unknown comparison {op}"))),
        })
    }
    fn omega_power_lt(&self, a: &Expr, b: &Expr) -> Result<(bool, bool)> {
        crate::install();
        let b = self.as_omega_power(b)?;
        let (c, sympy) = self.omega_power_order(a, &b);
        Ok((c == Ordering::Less, sympy))
    }
    fn ordinal_leading_term(&self, o: &Expr) -> Result<Expr> {
        crate::install();
        self.ordinal_terms(o)
            .first()
            .cloned()
            .ok_or_else(|| Error::InvalidArgument("ordinal zero has no leading term".into()))
    }
    fn ordinal_trailing_term(&self, o: &Expr) -> Result<Expr> {
        crate::install();
        self.ordinal_terms(o)
            .last()
            .cloned()
            .ok_or_else(|| Error::InvalidArgument("ordinal zero has no trailing term".into()))
    }
    fn ordinal_is_successor(&self, o: &Expr) -> bool {
        crate::install();
        self.ordinal_terms(o)
            .last()
            .is_some_and(|t| self.ordinal_eq(&t.args()[0], &self.ord0()))
    }
    fn ordinal_arith(&self, op: OrdinalOp, a: &Expr, b: &Expr) -> Result<Option<Expr>> {
        crate::install();
        self.check_all([a, b])?;
        match op {
            OrdinalOp::Add => self.ordinal_add(a, &self.as_ordinal(b)?).map(Some),
            OrdinalOp::Mul => self.ordinal_mul(a, &self.as_ordinal(b)?).map(Some),
            OrdinalOp::Pow => {
                if !self.ordinal_eq(a, &self.omega()) {
                    return Ok(None);
                }
                let t = self.omega_power(b, &self.one())?;
                self.ordinal_new(vec![t]).map(Some)
            }
        }
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait OrdinalsContextInternal {
    /// [`Context::omega_power_cmp`], and whether two multiplicities (SymPy
    /// `Integer`s, whose `<` gives a SymPy Boolean) decided it.
    fn omega_power_order(&self, a: &Expr, b: &Expr) -> (Ordering, bool);
    /// [`Context::ordinal_cmp`], and whether two multiplicities decided it.
    fn ordinal_order(&self, a: &Expr, b: &Expr) -> (Ordering, bool);
    /// `o` as an ordinal: itself, or `Ordinal.convert(o)`.
    fn as_ordinal(&self, o: &Expr) -> Result<Expr>;
    /// `Ordinal.__add__`.
    fn ordinal_add(&self, a: &Expr, b: &Expr) -> Result<Expr>;
    /// `Ordinal.__mul__`.
    fn ordinal_mul(&self, a: &Expr, b: &Expr) -> Result<Expr>;
}

impl OrdinalsContextInternal for crate::Context {
    fn omega_power_order(&self, a: &Expr, b: &Expr) -> (Ordering, bool) {
        if self.ordinal_eq(&a.args()[0], &b.args()[0]) {
            let (m, n) = (a.args()[1].as_number(), b.args()[1].as_number());
            let o = match (m, n) {
                (Some(m), Some(n)) => m.cmp_value(n),
                _ => Ordering::Equal,
            };
            (o, true)
        } else {
            let (ea, eb) = (&a.args()[0], &b.args()[0]);
            let (o, sympy) = self.ordinal_order(ea, eb);
            // `ea < eb` with `eb` of a subclass (`ord0`, `omega`) of `ea`'s
            // `Ordinal`: Python calls `eb.__gt__(ea)`, a `bool`.
            let reflected = matches!(ea.node(), Node::Compound(Compound::Ordinal, _))
                && matches!(
                    eb.node(),
                    Node::Compound(Compound::OrdinalZero | Compound::OrdinalOmega, _)
                );
            (o, sympy && !reflected)
        }
    }
    fn ordinal_order(&self, a: &Expr, b: &Expr) -> (Ordering, bool) {
        let (ta, tb) = (self.ordinal_terms(a), self.ordinal_terms(b));
        for (x, y) in ta.iter().zip(&tb) {
            if !self.omega_power_eq(x, y) {
                return self.omega_power_order(x, y);
            }
        }
        (ta.len().cmp(&tb.len()), false)
    }
    fn as_ordinal(&self, o: &Expr) -> Result<Expr> {
        if is_ordinal(o) {
            Ok(o.clone())
        } else {
            self.ordinal_convert(o)
        }
    }
    fn ordinal_add(&self, a: &Expr, b: &Expr) -> Result<Expr> {
        if self.ordinal_eq(b, &self.ord0()) {
            return Ok(a.clone());
        }
        let a_terms = self.ordinal_terms(a);
        let b_terms = self.ordinal_terms(b);
        let b_lead = b_terms[0].clone();
        let b_exp = b_lead.args()[0].clone();
        let mut r = a_terms.len() as isize - 1;
        while r >= 0 && self.ordinal_cmp(&a_terms[r as usize].args()[0], &b_exp) == Ordering::Less {
            r -= 1;
        }
        let terms = if r < 0 {
            b_terms
        } else {
            let r = r as usize;
            if self.ordinal_eq(&a_terms[r].args()[0], &b_exp) {
                let mult = self.add([a_terms[r].args()[1].clone(), b_lead.args()[1].clone()])?;
                let sum = self.omega_power(&b_exp, &mult)?;
                let mut t = a_terms[..r].to_vec();
                t.push(sum);
                t.extend(b_terms[1..].iter().cloned());
                t
            } else {
                let mut t = a_terms[..=r].to_vec();
                t.extend(b_terms);
                t
            }
        };
        self.ordinal_new(terms)
    }
    fn ordinal_mul(&self, a: &Expr, b: &Expr) -> Result<Expr> {
        let zero = self.ord0();
        if self.ordinal_eq(a, &zero) || self.ordinal_eq(b, &zero) {
            return Ok(zero);
        }
        let a_terms = self.ordinal_terms(a);
        let a_exp = a_terms[0].args()[0].clone();
        let a_mult = a_terms[0].args()[1].clone();
        let b_terms = self.ordinal_terms(b);
        let mut sum = vec![];
        let shifted = |t: &Expr| -> Result<Expr> {
            let e = self.ordinal_add(&a_exp, &t.args()[0])?;
            self.omega_power(&e, &t.args()[1])
        };
        if self.ordinal_is_limit(b) {
            for t in &b_terms {
                sum.push(shifted(t)?);
            }
        } else {
            for t in &b_terms[..b_terms.len() - 1] {
                sum.push(shifted(t)?);
            }
            let b_mult = b_terms[b_terms.len() - 1].args()[1].clone();
            let m = self.mul([a_mult, b_mult])?;
            sum.push(self.omega_power(&a_exp, &m)?);
            sum.extend(a_terms[1..].iter().cloned());
        }
        self.ordinal_new(sum)
    }
}
