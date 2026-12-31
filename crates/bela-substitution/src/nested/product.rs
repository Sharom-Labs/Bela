//! Products of powers of polynomials in one variable, the form in which a root
//! disappears as soon as what is under it is a square.
use bela_core::number::Number;
use bela_core::traverse::{has, post_order};
use bela_core::{Context, Expr, Node};
use bela_polytools::poly::Mult;
use bela_polytools::prelude::*;

/// More nodes than this in one factor take too long.
const NODES: usize = 400;

/// `constant` times the `powers`, base and exponent.
#[derive(Clone)]
pub(super) struct Product {
    pub(super) constant: Expr,
    pub(super) powers: Vec<(Expr, Expr)>,
    /// What the product must be multiplied by to be equal to the expression:
    /// quotients such as `sqrt(t**2)/t`, whose derivative is zero.
    pub(super) turns: Vec<(Expr, Expr)>,
}

pub(super) fn integer(e: &Expr) -> Option<i64> {
    match e.as_number()? {
        Number::Integer(n) => n.to_i64(),
        _ => None,
    }
}

/// How often a polynomial has a factor.
pub(super) fn count(times: &Mult) -> Option<i64> {
    match times {
        Mult::Py(n) => Some(*n),
        Mult::Ex(e) => integer(e),
    }
}

/// Whether `e` is a number that isn't an integer.
pub(super) fn is_fraction(e: &Expr) -> bool {
    matches!(e.as_number(), Some(Number::Rational(_)))
}

/// Whether `e` has a power of a function of `t` that isn't an integer.
pub(super) fn has_root(e: &Expr, t: &Expr) -> bool {
    post_order(std::slice::from_ref(e)).iter().any(|n| {
        matches!(n.node(), Node::Pow([base, power])
            if integer(power).is_none() && has(base, t))
    })
}

/// Products with the powers of functions of `t`.
#[derive(Clone, Copy)]
pub(super) struct Products<'a> {
    pub(super) c: &'a Context,
    pub(super) t: &'a Expr,
}

impl Products<'_> {
    fn constant(&self, constant: Expr) -> Product {
        Product {
            constant,
            powers: vec![],
            turns: vec![],
        }
    }

    fn power_of(&self, base: Expr, exponent: Expr) -> Product {
        Product {
            powers: vec![(base, exponent)],
            ..self.constant(self.c.int(1))
        }
    }

    fn is_rational(&self, p: &Product) -> bool {
        let rational = |(b, e): &(Expr, Expr)| integer(e).is_some() && !has_root(b, self.t);
        p.powers.iter().all(rational)
    }

    /// `p` as an expression, without the turns.
    pub(super) fn expression(&self, p: &Product) -> Expr {
        let mut factors = vec![p.constant.clone()];
        factors.extend(p.powers.iter().map(|(b, e)| self.c.pow_(b, e)));
        self.c.mul_(factors)
    }

    pub(super) fn turns(&self, p: &Product) -> Expr {
        let powers = p.turns.iter().map(|(b, e)| self.c.pow_(b, e));
        self.c.mul_(powers.collect())
    }

    /// The sum of two exponents in one form.
    fn sum(&self, terms: Vec<Expr>) -> Option<Expr> {
        let sum = self.c.add_(terms);
        self.exponent(sum)
    }

    pub(super) fn exponent(&self, e: Expr) -> Option<Expr> {
        if e.as_number().is_some() {
            return Some(e);
        }
        self.c.cancel(&e, &[]).ok()
    }

    pub(super) fn insert(
        &self,
        powers: &mut Vec<(Expr, Expr)>,
        base: &Expr,
        exponent: &Expr,
    ) -> Option<()> {
        match powers.iter().position(|(b, _)| b == base) {
            Some(i) => {
                let sum = self.sum(vec![powers[i].1.clone(), exponent.clone()])?;
                if sum.is_zero() {
                    powers.remove(i);
                } else {
                    powers[i].1 = sum;
                }
            }
            None if exponent.is_zero() => (),
            None => powers.push((base.clone(), exponent.clone())),
        }
        Some(())
    }

    pub(super) fn times(&self, parts: Vec<Product>) -> Option<Product> {
        let mut out = self.constant(self.c.int(1));
        let mut constants = vec![];
        for p in parts {
            constants.push(p.constant);
            for (b, e) in &p.powers {
                self.insert(&mut out.powers, b, e)?;
            }
            for (b, e) in &p.turns {
                self.insert(&mut out.turns, b, e)?;
            }
        }
        out.constant = self.c.mul_(constants);
        Some(out)
    }

    /// `e**power` for a constant, up to a constant factor.
    fn constant_power(&self, e: &Expr, power: &Expr) -> Option<Expr> {
        Some(match e.node() {
            Node::Mul(factors) => {
                let powers = factors.iter().map(|f| self.constant_power(f, power));
                self.c.mul_(powers.collect::<Option<_>>()?)
            }
            Node::Pow([base, exponent]) if exponent.as_number().is_some() => {
                let power = self.c.mul_(vec![exponent.clone(), power.clone()]);
                self.c.pow_(base, &self.exponent(power)?)
            }
            _ => self.c.pow_(e, power),
        })
    }

    fn raised(&self, p: &Product, power: &Expr) -> Option<Product> {
        let raised = |powers: &[(Expr, Expr)]| {
            let each = powers.iter().map(|(b, e)| {
                let e = self.c.mul_(vec![e.clone(), power.clone()]);
                Some((b.clone(), self.exponent(e)?))
            });
            each.collect::<Option<Vec<_>>>()
        };
        if integer(power).is_some() {
            return Some(Product {
                constant: self.c.pow_(&p.constant, power),
                powers: raised(&p.powers)?,
                turns: raised(&p.turns)?,
            });
        }
        let mut out = Product {
            constant: self.constant_power(&p.constant, power)?,
            powers: raised(&p.powers)?,
            turns: raised(&p.turns)?,
        };
        let whole = self.c.pow_(&self.expression(p), power);
        let turn = self.c.div_(&whole, &self.expression(&out));
        if !turn.is_one() {
            self.insert(&mut out.turns, &turn, &self.c.int(1))?;
        }
        Some(out)
    }

    /// The coefficients of a polynomial, the leading one first.
    pub(super) fn coefficients(&self, p: &Expr) -> Option<Vec<Expr>> {
        let t = std::slice::from_ref(self.t);
        let found = bela_core::ext::polys::polys()
            .all_coeffs(self.c, p, t)
            .ok()?;
        (!found.is_empty()).then_some(found)
    }

    /// A rational function of `t` as a product of irreducible polynomials.
    fn factored(&self, e: &Expr) -> Option<Product> {
        let c = self.c;
        if !has(e, self.t) {
            return Some(self.constant(e.clone()));
        }
        let (above, below) = c.fraction(&c.together_(e), false);
        let mut parts = vec![];
        for (part, sign) in [(above, 1), (below, -1)] {
            let (constant, factors) = c.factor_list(&part, &[]).ok()?;
            parts.push(self.constant(c.pow_(&constant, &c.int(sign))));
            for (factor, times) in factors {
                let times = count(&times)?;
                let power = c.int(sign * times);
                if !has(&factor, self.t) {
                    parts.push(self.constant(c.pow_(&factor, &power)));
                    continue;
                }
                // `1 - t` and `t - 1` are the same factor.
                let leading = self.coefficients(&factor)?.swap_remove(0);
                if c.could_extract_minus_sign(&leading) {
                    parts.push(self.constant(c.pow_(&c.int(-1), &power)));
                    parts.push(self.power_of(c.expand_(&c.neg_(&factor)), power));
                } else {
                    parts.push(self.power_of(factor, power));
                }
            }
        }
        self.times(parts)
    }

    /// `e` as a product. A root stays `whole` in a sum: a sign that changes there
    /// can't be put right by a factor.
    pub(super) fn of(&self, e: &Expr, whole: bool) -> Option<Product> {
        let c = self.c;
        if !has(e, self.t) {
            return Some(self.constant(e.clone()));
        }
        if e == self.t {
            return Some(self.power_of(e.clone(), c.int(1)));
        }
        match e.node() {
            Node::Mul(factors) => {
                let parts = factors.iter().map(|f| self.of(f, whole));
                self.times(parts.collect::<Option<_>>()?)
            }
            Node::Pow([base, power]) if !has(power, self.t) => {
                let inner = self.of(base, whole)?;
                if !whole || integer(power).is_some() {
                    return self.raised(&inner, power);
                }
                let polynomial = |(_, e): &(Expr, Expr)| integer(e).is_some_and(|e| e > 0);
                let mut root = self.expression(&inner);
                if inner.powers.iter().all(polynomial) && !has_root(&root, self.t) {
                    root = c.expand_(&root);
                }
                Some(self.power_of(root, power.clone()))
            }
            Node::Add(terms) => self.sum_of(terms),
            _ => None,
        }
    }

    fn sum_of(&self, terms: &[Expr]) -> Option<Product> {
        let c = self.c;
        let terms: Vec<Product> = terms
            .iter()
            .map(|e| self.of(e, true))
            .collect::<Option<_>>()?;
        let same = |p: &Product| p.turns == terms[0].turns;
        let turns = if terms.iter().all(same) {
            terms[0].turns.clone()
        } else {
            vec![]
        };
        // The least power of each factor is common to all terms.
        let mut bases: Vec<&Expr> = vec![];
        for (b, _) in terms.iter().flat_map(|p| &p.powers) {
            if !bases.contains(&b) {
                bases.push(b);
            }
        }
        let mut common = vec![];
        for b in bases {
            let zero = c.int(0);
            let of = |p: &Product| {
                p.powers
                    .iter()
                    .find(|(a, _)| a == b)
                    .map(|(_, e)| e.clone())
            };
            let exponents: Vec<Expr> = terms
                .iter()
                .map(|p| of(p).unwrap_or(zero.clone()))
                .collect();
            let first = &exponents[0];
            let mut least = c.int(0);
            let mut comparable = true;
            for e in &exponents {
                let difference = self.sum(vec![e.clone(), c.neg_(first)])?;
                if difference.as_number().is_none() {
                    comparable = false;
                } else if c.is_lt(&difference, &least) == Some(true) {
                    least = difference;
                }
            }
            if comparable {
                let least = self.sum(vec![first.clone(), least])?;
                if !least.is_zero() {
                    common.push((b.clone(), least));
                }
            }
        }
        let mut inverse = vec![];
        for (b, e) in &common {
            inverse.push((b.clone(), c.neg_(e)));
        }
        let mut rest = vec![];
        for p in terms {
            let inverse = Product {
                powers: inverse.clone(),
                ..self.constant(c.int(1))
            };
            let p = Product { turns: vec![], ..p };
            rest.push(self.times(vec![p, inverse])?);
        }
        let sum = c.add_(rest.iter().map(|p| self.expression(p)).collect());
        if post_order(std::slice::from_ref(&sum)).len() > NODES {
            return None;
        }
        let rest = if sum.is_zero() || !has(&sum, self.t) {
            self.constant(sum)
        } else if rest.iter().all(|p| self.is_rational(p)) {
            self.factored(&sum)?
        } else if matches!(sum.node(), Node::Add(_)) {
            self.power_of(sum, c.int(1))
        } else {
            // Its terms have become one.
            self.of(&sum, true)?
        };
        let common = Product {
            powers: common,
            turns,
            ..self.constant(c.int(1))
        };
        self.times(vec![rest, common])
    }
}
