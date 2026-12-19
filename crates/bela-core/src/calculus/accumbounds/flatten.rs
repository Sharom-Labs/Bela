//! What `Add.flatten` and `Mul.flatten` do with `AccumulationBounds`
//! arguments: the bounds join the numeric coefficient (`coeff =
//! o.__add__(coeff)`, and numbers after them `coeff += o`), and the
//! other arguments combine as usual.

use super::{has_accum_arg, is_accum};
use crate::build::defer_error;
use crate::error::Result;
use crate::expr::{Context, Expr, Node, Special};

/// A number, an infinity, `nan` or `zoo`: what joins the coefficient.
fn is_numeric(e: &Expr) -> bool {
    matches!(e.node(), Node::Number(_))
        || matches!(
            e.node(),
            Node::Special(
                Special::Infinity
                    | Special::NegativeInfinity
                    | Special::NaN
                    | Special::ComplexInfinity
            )
        )
}

impl Context {
    /// `Add(*args)` when an argument (or a term of one) is bounds; `None`
    /// otherwise.
    pub(crate) fn accum_add_flatten(&self, args: &[Expr]) -> Option<Expr> {
        if !args
            .iter()
            .any(|a| is_accum(a) || (matches!(a.node(), Node::Add(_)) && has_accum_arg(a)))
        {
            return None;
        }
        Some(self.accum_add_flatten_(args).unwrap_or_else(|e| {
            defer_error(e);
            self.nan()
        }))
    }

    fn accum_add_flatten_(&self, args: &[Expr]) -> Result<Expr> {
        // Like Add.flatten, append nested sums to the work list, including
        // unevaluated nested Adds produced by bounds' Python operators.
        let mut seq = args.to_vec();
        let mut coeff = self.zero();
        let mut rest = vec![];
        let mut orders = vec![];
        let mut i = 0;
        while i < seq.len() {
            let o = seq[i].clone();
            i += 1;
            if matches!(o.node(), Node::Add(_)) {
                seq.extend(crate::order::sympy_args(&o));
                continue;
            }
            if matches!(o.node(), Node::Special(Special::NaN)) {
                return Ok(self.nan());
            }
            if matches!(o.node(), Node::Special(Special::ComplexInfinity)) {
                if crate::assume::facts(&coeff).finite() == Some(false) {
                    return Ok(self.nan());
                }
                coeff = self.zoo();
            } else if is_numeric(&o) {
                if is_accum(&coeff) {
                    coeff = self.accum_add(&coeff, &o)?;
                } else if is_numeric(&coeff) {
                    coeff = self.add_(vec![coeff, o]);
                }
                // Otherwise `coeff` is an unevaluated sum such as
                // `AccumBounds(-1, 1) + zoo`, and SymPy drops `o`.
                if matches!(coeff.node(), Node::Special(Special::NaN)) {
                    return Ok(coeff);
                }
            } else if is_accum(&o) {
                coeff = self.accum_add(&o, &coeff)?;
            } else if matches!(o.node(), Node::Compound(crate::expr::Compound::Order, _)) {
                orders.push(o);
            } else {
                rest.push(o);
            }
        }
        let mut rest = self.add_(rest);
        if !orders.is_empty() {
            // Bounds occupy Add.flatten's coefficient slot. Like a numeric
            // coefficient, they can be absorbed by an Order term.
            let (terms, drop_coeff) =
                self.add_absorb_orders(orders, self.make_add_args(&rest), &coeff)?;
            rest = self.add_(terms);
            if drop_coeff {
                return Ok(rest);
            }
        }
        if is_numeric(&coeff) {
            return Ok(self.add_(vec![coeff, rest]));
        }
        if rest.is_zero() {
            return Ok(coeff);
        }
        let mut terms = vec![coeff];
        terms.extend(self.make_add_args(&rest));
        Ok(self.raw_add(terms))
    }

    /// `Mul(*args)` when an argument (or a factor of one) is bounds; `None`
    /// otherwise.
    pub(crate) fn accum_mul_flatten(&self, args: &[Expr]) -> Option<Expr> {
        if !args
            .iter()
            .any(|a| is_accum(a) || (matches!(a.node(), Node::Mul(_)) && has_accum_arg(a)))
        {
            return None;
        }
        Some(self.accum_mul_flatten_(args).unwrap_or_else(|e| {
            defer_error(e);
            self.nan()
        }))
    }

    /// Continue Mul.flatten's remaining work list even when only one factor
    /// remains. Mul(single_factor) would skip normalization of held powers.
    fn accum_mul_rest(&self, rest: Vec<Expr>) -> Result<Expr> {
        if rest.len() == 1 && rest.iter().all(crate::assume::commutes) {
            let factors = self.mul_flatten_commutative(rest)?;
            Ok(self.mul_(factors))
        } else {
            Ok(self.mul_(rest))
        }
    }

    fn accum_mul_flatten_(&self, args: &[Expr]) -> Result<Expr> {
        // Mul.flatten appends nested factors to its work list rather than
        // expanding them in place. With zoo and bounds this order matters:
        // zoo overwrites the coefficient, whereas bounds * zoo is unevaluated.
        let mut seq = args.to_vec();
        let mut coeff = self.one();
        let mut rest = vec![];
        let mut imaginary = 0_u64;
        let mut i = 0;
        while i < seq.len() {
            let o = seq[i].clone();
            i += 1;
            if matches!(o.node(), Node::Mul(_)) {
                seq.extend(crate::order::sympy_args(&o));
            } else if matches!(o.node(), Node::Special(Special::ComplexInfinity)) {
                if coeff.is_zero() {
                    return Ok(self.nan());
                }
                coeff = self.zoo();
            } else if is_numeric(&o) {
                if matches!(o.node(), Node::Special(Special::NaN))
                    || (matches!(coeff.node(), Node::Special(Special::ComplexInfinity))
                        && o.is_zero())
                {
                    return Ok(self.nan());
                }
                if is_accum(&coeff) {
                    coeff = self.accum_mul(&coeff, &o)?;
                } else if is_numeric(&coeff) {
                    coeff = self.mul_(vec![coeff, o]);
                }
                // An unevaluated coefficient (bounds * zoo) is not a Number:
                // later numeric factors are ignored by SymPy's flatten loop.
            } else if is_accum(&o) {
                coeff = self.accum_mul(&o, &coeff)?;
            } else if matches!(o.node(), Node::Special(Special::ImaginaryUnit)) {
                imaginary += 1;
            } else {
                rest.push(o);
            }
        }
        // Mul.flatten accumulates I's powers separately and negates the
        // coefficient directly, rather than re-evaluating it as coeff * -1.
        if imaginary % 4 >= 2 {
            coeff = self.neg_(&coeff);
        }
        if imaginary % 2 == 1 {
            rest.push(self.special(Special::ImaginaryUnit));
        }
        if !is_accum(&coeff) {
            if is_numeric(&coeff) {
                let mut all = vec![coeff];
                all.extend(rest);
                return Ok(self.mul_(all));
            }
            // Do not feed an unevaluated bounds coefficient back through Mul:
            // that re-enters this same flattening with no progress forever.
            let rest = self.accum_mul_rest(rest)?;
            // Numeric factors created by combining powers do join coeff,
            // unlike literal numbers encountered after an unevaluated coeff.
            let (numeric, rest) = self.as_coeff_mul(&rest);
            if !numeric.is_one() {
                coeff = self.mul_(vec![coeff, numeric.expr(self)]);
            }
            if rest.is_one() {
                return Ok(coeff);
            }
            if is_numeric(&coeff) {
                return Ok(self.mul_(vec![coeff, rest]));
            }
            let mut factors = vec![coeff];
            if matches!(rest.node(), Node::Mul(_)) {
                factors.extend(crate::order::sympy_args(&rest));
            } else {
                factors.push(rest);
            }
            return self.mul_unevaluated(factors);
        }
        let rest = self.accum_mul_rest(rest)?;
        // numbers the other factors gave join the coefficient
        let (c, rest) = self.as_coeff_mul(&rest);
        if !c.is_one() {
            coeff = self.accum_mul(&coeff, &c.expr(self))?;
            if !is_accum(&coeff) {
                return Ok(self.mul_(vec![coeff, rest]));
            }
        }
        if rest.is_one() {
            return Ok(coeff);
        }
        let mut factors = vec![coeff];
        factors.extend(self.make_mul_args(&rest));
        Ok(self.raw_mul(factors))
    }
}
