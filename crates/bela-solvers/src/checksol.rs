//! `checksol(f, symbol, sol)` from `sympy/solvers/solvers.py` (`denoms` is
//! in the kernel, `build::denoms`).
#[allow(unused_imports)]
use crate::prelude::*;
#[allow(unused_imports)]
use bela_simplify::prelude::*;

use crate::assume::facts;
use crate::build::evalf::{Chop, EvalfOptions};
use crate::error::Result;
use crate::expr::{Compound, Expr, Func, Node, Special};
use crate::hash::ExprMap;
use crate::number::Number;
use crate::traverse::has_float;
use crate::util::has_where;

pub use crate::ext::solve::CheckOpts;

pub(crate) fn is_illegal(e: &Expr) -> bool {
    matches!(
        e.node(),
        Node::Special(
            Special::NaN | Special::Infinity | Special::NegativeInfinity | Special::ComplexInfinity
        )
    )
}

#[cfg(test)]
#[path = "checksol/tests.rs"]
mod tests;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait ChecksolContext {
    /// `checksol(f, {symbol: sol})`: `Some(true)` if `sol` makes `f` zero,
    /// `Some(false)` if not, `None` when undecided.
    fn checksol(&self, f: &Expr, sol: &[(Expr, Expr)], opts: CheckOpts) -> Result<Option<bool>>;
    /// `checksol(f, sol)` for a solution dict that SymPy simplifies in
    /// place when it gets that far (with the `simplify` flag).
    fn checksol_mut(
        &self,
        f: &Expr,
        sol: &mut [(Expr, Expr)],
        opts: CheckOpts,
    ) -> Result<Option<bool>>;
}

impl ChecksolContext for crate::Context {
    fn checksol(&self, f: &Expr, sol: &[(Expr, Expr)], opts: CheckOpts) -> Result<Option<bool>> {
        let mut sol = sol.to_vec();
        self.checksol_mut(f, &mut sol, opts)
    }
    fn checksol_mut(
        &self,
        f: &Expr,
        sol: &mut [(Expr, Expr)],
        opts: CheckOpts,
    ) -> Result<Option<bool>> {
        let mut residual = None;
        let zero = self.check_candidate(f, sol, opts, false, &mut residual)?;
        match (zero, residual) {
            // Small to all digits that were computed is not zero.
            (Some(true), Some(value)) => self.vanishes(&value),
            _ => Ok(zero),
        }
    }
}

pub(crate) trait ChecksolContextInternal {
    /// `solve` can rule out a candidate whose residual vanishes only on a
    /// proper algebraic locus. `checksol` itself does not assume genericity.
    /// A `Some(true)` without a proof, for a number that has no digits other
    /// than zero, leaves the number in `unproved`.
    fn check_candidate(
        &self,
        f: &Expr,
        sol: &mut [(Expr, Expr)],
        opts: CheckOpts,
        generic_parameters: bool,
        unproved: &mut Option<Expr>,
    ) -> Result<Option<bool>>;
    /// `checksol` for a candidate that a method of `solve` found, where a zero
    /// needs no proof: a solution must not be lost.
    fn solves_numerically(&self, f: &Expr, sol: &[(Expr, Expr)]) -> Result<Option<bool>>;
    /// A zero power on the positive-real domain of its exponent is
    /// conditional zero; a logarithm of that power isn't (#30866).
    fn conditional_zero_power_residual(&self, val: &Expr) -> bool;
    /// Prove identities after elimination without expanding shared subtrees.
    fn shallow_zero(&self, val: &Expr) -> bool;
    /// Whether the number `val` has no digits other than zero. One with
    /// floats is zero below the tolerance: `abs(val.n(18).n(12, chop=True)) <
    /// 1e-9`.
    fn numerically_zero(&self, val: &Expr) -> Result<Option<bool>>;
    /// Constancy over the solved variables, with the other symbols fixed.
    fn is_constant_wrt(&self, e: &Expr, wrt: &[Expr], simplify: bool) -> Result<bool>;
}

/// Outside the zero sets of its polynomial factors, a product of rational
/// powers of nonzero values is nonzero on every principal branch. The
/// rational witness establishes that each polynomial is nonzero, so the
/// excluded union is a proper algebraic subset. Positive sums of principal
/// square roots also cannot cancel: the roots lie in the right half-plane,
/// and those with zero real part are on the nonnegative imaginary axis.
/// Arbitrary sums of radicals do not have this property.
fn generic_radical_nonzero(c: &crate::Context, e: &Expr) -> bool {
    fn polynomial(e: &Expr, fuel: &mut usize, depth: usize) -> bool {
        let Some(left) = fuel.checked_sub(1) else {
            return false;
        };
        *fuel = left;
        if depth > 24 {
            return false;
        }
        match e.node() {
            Node::Symbol(s) => {
                s.given().is_empty()
                    && s.custom_assumptions().is_empty()
                    && s.subclass().is_none()
                    && !s.is_wild()
                    && !s.is_wild_function()
            }
            Node::Number(n) => n.is_exact(),
            Node::Add(args) | Node::Mul(args) => {
                args.iter().all(|arg| polynomial(arg, fuel, depth + 1))
            }
            Node::Pow([base, exponent]) => {
                matches!(exponent.as_number(), Some(Number::Integer(n)) if n.to_i64().is_some_and(|n| (0..=16).contains(&n)))
                    && polynomial(base, fuel, depth + 1)
            }
            _ => false,
        }
    }

    let mut fuel = 256;
    let witness =
        |factor| bela_core::ext::simplify_residual::exact_rational_nonzero_witness(c, factor);
    if let Node::Add(terms) = e.node() {
        if terms.len() > 16 {
            return false;
        }
        let half = c.half();
        let mut nonzero = false;
        for term in terms {
            let root = match term.node() {
                Node::Mul(args) => match args.as_ref() {
                    [coefficient, root]
                        if coefficient.as_number().is_some_and(|n| n.is_exact())
                            && facts(coefficient).positive() == Some(true) =>
                    {
                        root
                    }
                    _ => return false,
                },
                _ => term,
            };
            let Node::Pow([base, exponent]) = root.node() else {
                return false;
            };
            if exponent != &half || !polynomial(base, &mut fuel, 0) {
                return false;
            }
            nonzero |= witness(base);
        }
        return nonzero;
    }
    if !matches!(e.node(), Node::Mul(_) | Node::Pow(_)) {
        return false;
    }
    let mut stack = vec![e];
    let mut radical = false;
    let mut polynomials = vec![];
    while let Some(factor) = stack.pop() {
        if fuel == 0 || factor.args().len() > fuel {
            return false;
        }
        fuel -= 1;
        match factor.node() {
            Node::Mul(args) => stack.extend(args),
            Node::Pow([base, exponent]) => {
                match exponent.as_number() {
                    Some(n @ Number::Rational(_)) if !n.is_zero() => radical = true,
                    Some(n @ Number::Integer(_)) if !n.is_zero() => (),
                    _ => return false,
                }
                stack.push(base);
            }
            Node::Number(n) if n.is_exact() && !n.is_zero() => (),
            _ => polynomials.push(factor),
        }
    }
    radical
        && !polynomials.is_empty()
        && polynomials
            .into_iter()
            .all(|factor| polynomial(factor, &mut fuel, 0) && witness(factor))
}

impl ChecksolContextInternal for crate::Context {
    fn check_candidate(
        &self,
        f: &Expr,
        sol: &mut [(Expr, Expr)],
        opts: CheckOpts,
        generic_parameters: bool,
        unproved: &mut Option<Expr>,
    ) -> Result<Option<bool>> {
        if crate::assume::is_number(f) && crate::build::logic::is_expr(f) {
            return Ok(facts(f).zero());
        }
        let mut f = f.clone();
        if let Node::Compound(k @ (Compound::Equality | Compound::Unequality), a) = f.node() {
            let (mut b, mut e) = (a[0].clone(), a[1].clone());
            let bool_atom = |x: &Expr| crate::set_node::is_true(x) || crate::set_node::is_false(x);
            if bool_atom(&e) {
                std::mem::swap(&mut b, &mut e);
            }
            if bool_atom(&b) {
                let r = self.subs_dict(&f, sol)?;
                if crate::set_node::is_true(&r) {
                    return Ok(Some(true));
                }
                if crate::set_node::is_false(&r) {
                    return Ok(Some(false));
                }
                return Ok(None);
            } else if *k == Compound::Equality {
                f = self.add_unevaluated(vec![b, self.neg(&e)?])?;
            }
        }
        if crate::set_node::is_true(&f) {
            return Ok(Some(true));
        }
        if crate::set_node::is_false(&f) {
            return Ok(Some(false));
        }
        let is_rel = matches!(f.node(), Node::Compound(k, _) if k.is_relational());
        if !is_rel && f.is_zero() {
            return Ok(Some(true));
        }
        if sol.iter().any(|(_, v)| has_where(v, is_illegal)) {
            return Ok(Some(false));
        }
        let keys: Vec<Expr> = sol.iter().map(|(k, _)| k.clone()).collect();
        let mut val = self.subs_dict(&f, sol)?;
        if has_where(&val, is_illegal) {
            return Ok(Some(false));
        }
        if generic_parameters && !is_rel && generic_radical_nonzero(self, &val) {
            return Ok(Some(false));
        }
        // The mutating compatibility path can also simplify the returned
        // candidate. A residual-only proof cannot stand in for that work.
        if !is_rel && (val.is_zero() || (!opts.simplify && self.shallow_zero(&val))) {
            return Ok(Some(true));
        }
        let mut reps: Vec<(Expr, Expr)> = vec![];
        let mut attempt = 0;
        loop {
            if attempt == 1 {
                if !crate::assume::is_number(&val) {
                    if opts.numerical
                        && (bela_result_checkers::homogeneous_residual_nonzero(&val)
                            || bela_result_checkers::refutes_constancy(&val, &keys))
                        || !self.is_constant_wrt(&val, &keys, !opts.minimal)?
                    {
                        return Ok(Some(false));
                    }
                    let (_, v) = self.as_content_primitive(&val, false);
                    val = self.mexpand_rec(&self.as_numer_denom(&v).0);
                }
            } else if attempt == 2 {
                if opts.minimal {
                    return Ok(None);
                }
                if opts.simplify {
                    for (_, v) in sol.iter_mut() {
                        *v = self.simplified(v)?;
                    }
                }
                val = self.simplified(&self.subs_dict(&f, sol)?)?;
                if opts.force {
                    let (v, r) = self.posify(&val)?;
                    // A forced positive parameter is only a heuristic probe.
                    // It may leave the original residual's defined domain
                    // (e.g. a negative integer under sqrt(-k)). An illegal
                    // value introduced by that probe cannot disprove a root
                    // on the original, still-possible parameter domain.
                    if !r.is_empty()
                        && !has_where(&val, is_illegal)
                        && has_where(&v, is_illegal)
                        && self.conditional_zero_power_residual(&val)
                    {
                        return Ok(None);
                    }
                    val = v;
                    reps = r;
                    let exval = self.mexpand_rec(&val);
                    if crate::assume::is_number(&exval) {
                        val = exval;
                    }
                }
            } else if attempt >= 3 {
                let saw = has_where(&self.expand_mul_deep(&val), |p| match p.node() {
                    Node::Pow([_, e]) => !matches!(e.as_number(), Some(Number::Integer(_))),
                    Node::Func(..) | Node::Apply(..) => true,
                    _ => false,
                });
                if !saw {
                    return Ok(Some(false));
                }
                if opts.force {
                    let back: ExprMap<Expr> = reps.iter().cloned().collect();
                    val = self.xreplace_one(&val, &back);
                }
                let nz = facts(&val).zero().map(|z| !z);
                if let Some(nz) = nz {
                    return Ok(Some(!nz));
                }
                break;
            }
            if let Some(Number::Integer(_) | Number::Rational(_)) = val.as_number() {
                return Ok(Some(val.is_zero()));
            }
            if opts.numerical && crate::assume::is_number(&val) {
                if let Some(small) = self.numerically_zero(&val)? {
                    if small && !has_float(&val) {
                        *unproved = Some(val);
                    }
                    return Ok(Some(small));
                }
            }
            attempt += 1;
        }
        Ok(None)
    }

    fn solves_numerically(&self, f: &Expr, sol: &[(Expr, Expr)]) -> Result<Option<bool>> {
        self.check_candidate(f, &mut sol.to_vec(), CheckOpts::default(), false, &mut None)
    }

    fn shallow_zero(&self, val: &Expr) -> bool {
        if val.is_zero() {
            return true;
        }
        let Node::Add(terms) = val.node() else {
            return false;
        };
        if terms.len() > 32
            || !crate::assume::commutes(val)
            || has_where(val, |x| matches!(x.node(), Node::Number(Number::Float(_))))
        {
            return false;
        }
        let opts = crate::build::expand::Hints {
            deep: false,
            power_base: false,
            power_exp: false,
            log: false,
            multinomial: false,
            basic: false,
            ..Default::default()
        };
        let combined = bela_core::ext::simplify_residual::gcd_terms_list(self, terms, true);
        let n = self.as_numer_denom(&combined).0;
        // At most one sum in any top-level product. Repeatedly expanding
        // a large expression, even shallowly, can duplicate the other sums.
        let expand_term = |t: &Expr| {
            if let Node::Mul(args) = t.node()
                && args
                    .iter()
                    .filter(|f| matches!(f.node(), Node::Add(_)))
                    .count()
                    == 1
                && args.iter().all(|f| f.args().len() <= 32)
            {
                self.expand_with(t, &opts)
            } else {
                t.clone()
            }
        };
        if let Node::Add(terms) = n.node()
            && terms.len() <= 32
        {
            self.add_(terms.iter().map(expand_term).collect()).is_zero()
        } else {
            expand_term(&n).is_zero()
        }
    }

    fn conditional_zero_power_residual(&self, val: &Expr) -> bool {
        let Node::Pow([base, outer]) = val.node() else {
            return false;
        };
        if base.is_zero() {
            return facts(outer).positive() != Some(false);
        }
        let Node::Pow([zero, inner]) = base.node() else {
            return false;
        };
        if !zero.is_zero()
            || facts(inner).positive() == Some(false)
            || facts(outer).positive() == Some(false)
        {
            return false;
        }
        let product = self.mul_(vec![inner.clone(), outer.clone()]);
        matches!(
            product.as_number(),
            Some(Number::Integer(_) | Number::Rational(_))
        ) && facts(&product).positive() == Some(true)
    }
    fn numerically_zero(&self, val: &Expr) -> Result<Option<bool>> {
        // #30866: NaN is numeric, but cannot be compared to a tolerance.
        if matches!(val.node(), Node::Special(Special::NaN)) {
            return Ok(Some(false));
        }
        if bela_result_checkers::closed_residual_nonzero(val) {
            return Ok(Some(false));
        }
        let Ok(v) = self.evalf(val, 18, &EvalfOptions::default()) else {
            return Ok(Some(false));
        };
        let opts = EvalfOptions {
            chop: Chop::On,
            ..EvalfOptions::default()
        };
        let Ok(v) = self.evalf(&v, 12, &opts) else {
            return Ok(Some(false));
        };
        if matches!(v.node(), Node::Special(Special::NaN)) {
            return Ok(Some(false));
        }
        let a = self.func(Func::Abs, &[v])?;
        let lt = self.relational(Compound::StrictLessThan, &a, &self.float(1e-9))?;
        let small = crate::set_node::is_true(&lt);
        Ok(Some(
            small && (has_float(val) || !self.has_value_other_than_zero(val)?),
        ))
    }
    fn is_constant_wrt(&self, e: &Expr, wrt: &[Expr], simplify: bool) -> Result<bool> {
        if crate::assume::is_number(e) {
            return Ok(true);
        }
        Ok(matches!(
            self.is_constant(e, wrt, simplify, false)?,
            Some(crate::Constant::True)
        ))
    }
}
