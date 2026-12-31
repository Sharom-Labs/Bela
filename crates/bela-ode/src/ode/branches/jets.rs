//! The function and its derivatives that a solution gives, also one with a
//! `Piecewise` and one that is only a relation.
use super::super::util::*;
use crate::expr::{Compound, Context, Expr, Node};
use crate::hash::ExprMap;

/// Derivatives above this order are not looked at.
const ORDER: usize = 3;

/// The derivatives of an explicit solution with more operations are taken from
/// its values: written out, they are many times as long.
const LONG: i64 = 300;
/// The digits of these values, and the inverse of the distance between them.
const DIGITS: i64 = 40;
const DISTANCE: i64 = 1_000_000;

/// An equation with symbols for the function and its derivatives, and what
/// a solution has for them.
pub(super) struct Jets {
    /// The terms of the equation.
    pub terms: Vec<Expr>,
    /// The symbols, each with its value.
    pub values: Vec<(Expr, Expr)>,
    /// Whether the values hold the function only, for each symbol.
    long: bool,
    /// The free symbols other than the independent variable.
    pub others: Vec<Expr>,
}

fn is_open(e: &Expr) -> bool {
    match e.node() {
        Node::Apply(..) => true,
        Node::Compound(kind, _) => matches!(
            kind,
            Compound::Integral
                | Compound::NonElementaryIntegral
                | Compound::Derivative
                | Compound::Subs
                | Compound::Order
                | Compound::RootSum
                | Compound::Sum
        ),
        _ => false,
    }
}

/// Whether the derivatives of `e` are too long to be written out.
pub(super) fn is_long(c: &Context, e: &Expr) -> bool {
    c.count_ops(e) > LONG
}

impl Jets {
    pub fn of(c: &Context, equation: &Expr, func: &Expr, solution: &Expr) -> Option<Jets> {
        if !is_eq(solution) {
            return None;
        }
        let x = &func.args()[0];
        let whole = if is_eq(equation) {
            sub(c, &lhs(equation), &rhs(equation))
        } else {
            equation.clone()
        };
        let order = (1..=ORDER + 1)
            .rev()
            .find(|&n| crate::ode::util::diffn(c, func, x, n).is_ok_and(|d| has(&whole, &d)))?;
        if order > ORDER {
            return None;
        }
        let symbols: Vec<Expr> = (0..=order).map(|_| dummy(c, "u")).collect();
        let mut pairs = vec![];
        for (n, s) in symbols.iter().enumerate().rev() {
            let d = if n == 0 {
                func.clone()
            } else {
                diffn(c, func, x, n).ok()?
            };
            pairs.push((d, s.clone()));
        }
        let whole = xreplace(&whole, &pairs).ok()?;
        if has_where(&whole, is_open) {
            return None;
        }
        let u = &symbols[0];
        let explicit = lhs(solution) == *func && !has(&rhs(solution), func);
        let long = explicit && order <= 2 && is_long(c, &rhs(solution));
        let mut jets = if long {
            vec![rhs(solution); order + 1]
        } else if explicit {
            let mut jets = vec![rhs(solution)];
            for n in 0..order {
                jets.push(diff(c, &jets[n], x).ok()?);
            }
            jets
        } else {
            let relation = sub(c, &lhs(solution), &rhs(solution));
            let relation = xreplace(&relation, &[(func.clone(), u.clone())]).ok()?;
            let known = free(c, equation);
            let constants: Vec<Expr> = free(c, solution)
                .into_iter()
                .filter(|s| !known.contains(s) && s != x)
                .collect();
            Self::implicit(c, &relation, x, u, order, &constants)?
        };
        if jets.iter().any(|e| has_where(e, is_open)) {
            return None;
        }
        let mut others: Vec<Expr> = vec![];
        for e in jets.iter().chain(std::iter::once(&whole)) {
            for s in free(c, e) {
                if s != *x && !others.contains(&s) && !symbols[1..].contains(&s) {
                    others.push(s);
                }
            }
        }
        let relation = jets[0] == *u;
        if !relation {
            others.retain(|s| s != u);
        }
        crate::order::ordered(&mut others);
        if relation {
            jets.remove(0);
        }
        let first = usize::from(relation);
        Some(Jets {
            terms: c.make_add_args(&whole),
            values: symbols[first..].iter().cloned().zip(jets).collect(),
            long,
            others,
        })
    }

    /// The terms of the equation at a point.
    pub fn at(&self, c: &Context, x: &Expr, at: &ExprMap<Expr>) -> Option<Vec<Expr>> {
        let numbers: Vec<Expr> = if self.long {
            self.by_differences(c, x, at)?
        } else {
            let here = |(_, e): &(Expr, Expr)| c.xreplace_one(e, at);
            self.values.iter().map(here).collect()
        };
        let values: ExprMap<Expr> = self
            .values
            .iter()
            .map(|(s, _)| s.clone())
            .zip(numbers)
            .collect();
        let term = |t| c.xreplace_one(&c.xreplace_one(t, &values), at);
        Some(self.terms.iter().map(term).collect())
    }

    /// The function and its derivatives by the differences of three values.
    fn by_differences(&self, c: &Context, x: &Expr, at: &ExprMap<Expr>) -> Option<Vec<Expr>> {
        let distance = rat(c, 1, DISTANCE);
        let options = Default::default();
        let near = |steps: i64| -> Option<Expr> {
            let mut at = at.clone();
            let there = a2(c, at.get(x)?, &m2(c, &int(c, steps), &distance));
            at.insert(x.clone(), there);
            let e = c.xreplace_one(&self.values[0].1, &at);
            let e = c.evalf(&e, DIGITS, &options).ok()?;
            (free(c, &e).is_empty() && c.count_ops(&e) < 8 && !has_infinity(&e)).then_some(e)
        };
        let [before, here, after] = [near(-1)?, near(0)?, near(1)?];
        let first = div(c, &sub(c, &after, &before), &m2(c, &int(c, 2), &distance));
        let around = add(c, vec![after, before, m2(c, &int(c, -2), &here)]);
        let second = div(c, &around, &powi(c, &distance, 2));
        let mut all = vec![here, first, second];
        all.truncate(self.values.len());
        Some(
            all.iter()
                .map(|e| expand(c, e).unwrap_or_else(|_| e.clone()))
                .collect(),
        )
    }

    /// The derivatives where the relation holds. It holds for every `x` and
    /// `u` with the right value of a constant, and only so can both be chosen:
    /// a relation without one holds on its curve only.
    fn implicit(
        c: &Context,
        relation: &Expr,
        x: &Expr,
        u: &Expr,
        order: usize,
        constants: &[Expr],
    ) -> Option<Vec<Expr>> {
        let by = diff(c, relation, u).ok()?;
        if by.is_zero() {
            return None;
        }
        let slope = neg(c, &div(c, &diff(c, relation, x).ok()?, &by));
        let mut jets = vec![u.clone(), slope.clone()];
        for n in 1..order {
            let along = m2(c, &slope, &diff(c, &jets[n], u).ok()?);
            jets.push(a2(c, &diff(c, &jets[n], x).ok()?, &along));
        }
        let held = |k: &Expr| jets.iter().any(|e| has(e, k));
        let free = constants.iter().any(|k| has(relation, k) && !held(k));
        if free {
            return Some(jets);
        }
        for k in constants {
            let by = diff(c, relation, k).ok()?;
            if by.is_zero() || has(&by, k) {
                continue;
            }
            let value = neg(c, &div(c, &subs(c, relation, k, &c.zero()).ok()?, &by));
            if has_where(&value, is_open) || has_infinity(&value) {
                continue;
            }
            let pairs = [(k.clone(), value)];
            return jets.iter().map(|e| xreplace(e, &pairs).ok()).collect();
        }
        None
    }
}
