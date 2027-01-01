//! `Expr.equals` from `sympy/core/expr.py`, with `Expr.is_constant` and
//! `Expr._random` (in [`constant`], at fixed sample points).
//!
//! Numeric self-consistency proofs by solving for integer-based powers
//! precede the `minimal_polynomial` proof.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::Result;
use crate::assume::{Fact, ask, is_number};
use crate::error::Error;
use crate::expr::{Expr, Func, Node, Special};
use crate::number::Number;
use crate::order::sympy_args;
use crate::settings::SimplifyOpts;
use crate::traverse::post_order;
pub use constant::Constant;
use constant::DEFAULT_BOUNDS;

pub mod constant;
pub(crate) use constant::at_default as rng_at_default;
pub mod full;
pub mod interval_witness;
pub mod rational_witness;
pub mod surds;
mod witnesses;
pub use full::EqualsValue;

fn unsupported(m: &str) -> Error {
    Error::Unsupported(format!("equals: {m}"))
}

fn common_multiple(a: u64, b: u64) -> Option<u64> {
    (a / num_integer::gcd(a, b)).checked_mul(b)
}

/// The degree of the field of the `n`-th roots of unity: how many of the
/// numbers up to `n` have no common divisor with it (`None` for a large `n`).
fn roots_of_unity_degree(n: u64) -> Option<u64> {
    (n <= 100_000).then(|| (1..=n).filter(|k| num_integer::gcd(*k, n) == 1).count() as u64)
}

/// An upper bound for the degree of the algebraic parts of the number
/// `e`: the product of the degrees of its distinct radicals and of the
/// field of all its roots of unity (`None` past `u64`, or for a large order),
/// and whether `e` has a part that is not algebraic (a power with a
/// non-rational exponent, another function).
/// Such a part's own arguments are not counted: `minimal_polynomial`
/// raises `NotAlgebraic` on reaching it.
fn degree_bound(e: &Expr) -> (Option<u64>, bool) {
    let pi_denom = |a: &Expr| -> Option<u64> {
        // the denominator q of a rational multiple of pi (or I*pi)
        let mut q = 1u64;
        for f in post_order(std::slice::from_ref(a)) {
            if let Some(Number::Rational(r)) = f.as_number() {
                q = q.checked_mul(r.denom().to_i64()?.unsigned_abs())?;
            }
        }
        Some(q)
    };
    let mut d: Option<u64> = Some(1);
    // The order of a root of unity whose powers give all of them.
    let mut order: Option<u64> = Some(1);
    let mut transcendental = false;
    let mut seen = crate::hash::ExprSet::default();
    let mut stack = vec![e.clone()];
    while let Some(n) = stack.pop() {
        if !seen.insert(n.clone()) {
            continue;
        }
        let k = match n.node() {
            Node::Pow([_, x]) => match x.as_number() {
                Some(Number::Rational(r)) => r.denom().to_i64().map(i64::unsigned_abs),
                Some(Number::Integer(_)) => Some(1),
                _ => {
                    transcendental = true;
                    continue;
                }
            },
            Node::Special(Special::ImaginaryUnit) => {
                order = order.and_then(|n| common_multiple(n, 4));
                Some(1)
            }
            Node::Special(Special::GoldenRatio) => Some(2),
            Node::Special(Special::TribonacciConstant) => Some(3),
            Node::Func(Func::Exp | Func::Sin | Func::Cos | Func::Tan, a) => {
                order = pi_denom(&a[0])
                    .and_then(|q| common_multiple(4, q.checked_mul(2)?))
                    .zip(order)
                    .and_then(|(n, m)| common_multiple(n, m));
                Some(1)
            }
            Node::Func(..) | Node::Apply(..) => {
                transcendental = true;
                continue;
            }
            _ => Some(1),
        };
        d = d.zip(k).and_then(|(d, k)| d.checked_mul(k));
        stack.extend(n.args().iter().cloned());
    }
    let d = d
        .zip(order.and_then(roots_of_unity_degree))
        .and_then(|(d, k)| d.checked_mul(k));
    (d, transcendental)
}

/// Whether there is a Float anywhere in `e`.
fn has_float(e: &Expr) -> bool {
    post_order(std::slice::from_ref(e))
        .iter()
        .any(|n| matches!(n.as_number(), Some(Number::Float(_))))
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait EqualsContext {
    /// `a.equals(b)`: `Some(true)` or `Some(false)` when decided, `None`
    /// when SymPy returns `None`. Used by protocols whose next step
    /// depends on undecidability; public `Expr.equals` can prove more.
    fn equals_run(&self, a: &Expr, b: &Expr) -> Result<Option<bool>>;
    /// The difference `equals` decides about:
    /// `factor_terms(simplify(a - b), radical=True)` (the result of
    /// `equals(failing_expression=True)` when undecided).
    fn equals_diff_run(&self, a: &Expr, b: &Expr) -> Result<Expr>;
    /// `bool(a.equals(b))`: whether `equals` returns True. A difference
    /// with a significant nonzero value is never proved zero, so this
    /// decides more cases than [`Context::equals`].
    fn equals_is_true_run(&self, a: &Expr, b: &Expr) -> Result<bool>;
}

impl EqualsContext for crate::Context {
    fn equals_run(&self, a: &Expr, b: &Expr) -> Result<Option<bool>> {
        constant::with_seeded_rng(|| self.equals_impl(a, b, false))
    }
    fn equals_diff_run(&self, a: &Expr, b: &Expr) -> Result<Expr> {
        self.check_all([a, b])?;
        let s = self.simplify(&self.sub_(a, b), SimplifyOpts::default())?;
        Ok(self.factor_terms_r(&s, true, false, false, true))
    }
    fn equals_is_true_run(&self, a: &Expr, b: &Expr) -> Result<bool> {
        Ok(constant::with_seeded_rng(|| self.equals_impl(a, b, true))? == Some(true))
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait EqualsContextInternal {
    fn equals_impl(&self, a: &Expr, b: &Expr, only_true: bool) -> Result<Option<bool>>;
    fn equals_guarded(&self, a: &Expr, b: &Expr, only_true: bool) -> Result<Option<bool>>;
    /// `diff.as_coeff_mul()[1]` as `equals` takes it.
    fn equals_factors(&self, diff: &Expr) -> Vec<Expr>;
    /// The end of `equals` for a noncommutative difference, through
    /// `diff.is_constant(simplify=False, failing_number=True)`: with a
    /// noncommutative free symbol, no values are substituted and only the
    /// commutative symbols are differentiated against, so the result is
    /// `False` or `None`.
    fn equals_nc(&self, diff: &Expr) -> Result<Option<bool>>;
    /// Whether an evaluated number `a + b*I` has a part with significance.
    fn has_significant_value(&self, v: &Expr) -> bool;
    /// The end of `equals` for a commutative difference with free symbols,
    /// through `diff.is_constant(simplify=False, failing_number=True)`.
    fn equals_symbolic(&self, diff: &Expr) -> Result<Option<bool>>;
    /// `Expr._random()` of a number: its value, at a precision that gives
    /// significance, or `None`.
    fn random_number_value(&self, e: &Expr) -> Result<Option<Expr>>;
}

impl EqualsContextInternal for crate::Context {
    fn equals_impl(&self, a: &Expr, b: &Expr, only_true: bool) -> Result<Option<bool>> {
        crate::recursion::nested(|| self.equals_guarded(a, b, only_true))?
    }
    fn equals_guarded(&self, a: &Expr, b: &Expr, only_true: bool) -> Result<Option<bool>> {
        self.check_all([a, b])?;
        if a == b {
            return Ok(Some(true));
        }
        if !Self::is_expr_node(a) || !Self::is_expr_node(b) {
            return Ok(Some(false));
        }
        let original_diff = self.sub_(a, b);
        let s = self.simplify(&original_diff, SimplifyOpts::default())?;
        let diff = self.factor_terms_r(&s, true, false, false, true);
        if matches!(diff.node(), Node::Special(Special::NaN))
            && diff != original_diff
            && self.free_symbols(&original_diff).is_empty()
        {
            // A numerical expression becoming undefined is not evidence
            // that its two sampled values differ. Preserve numerical-only
            // evaluation errors, rather than letting NaN certify nonzero.
            self.random_number_value(&original_diff)?;
            return Ok(None);
        }
        if diff.as_number().is_some_and(Number::is_zero) {
            return Ok(Some(true));
        }
        let has_add_mod = post_order(std::slice::from_ref(&diff))
            .iter()
            .any(|n| matches!(n.node(), Node::Add(_) | Node::Func(Func::Mod, _)));
        if !has_add_mod {
            return Ok(Some(false));
        }
        // A number that isn't zero decides nothing, and simplifying what is left
        // may take out another one, again and again.
        let mut factors = self.equals_factors(&diff);
        factors.retain(|f| f.as_number().is_none_or(Number::is_zero));
        if factors.len() > 1 {
            let zero = self.zero();
            let mut fz = vec![];
            for f in &factors {
                match self.equals(f, &zero) {
                    Ok(v) => fz.push(v),
                    // An undecided factor might be zero; the value test
                    // below can still show that the product is not.
                    Err(Error::Unsupported(_)) if only_true => fz.push(None),
                    Err(e) => return Err(e),
                }
            }
            if fz.iter().all(Option::is_some) {
                return Ok(Some(fz.contains(&Some(true))));
            }
        }
        if diff.maybe_nc() && !crate::assume::commutes(&diff) {
            return self.equals_nc(&diff);
        }
        if !is_number(&diff) {
            return self.equals_symbolic(&diff);
        }
        // constant is True: a value with significance proves nonzero.
        if let Some(nd) = self.random_number_value(&diff)? {
            if !(nd.as_number().is_some_and(Number::is_zero)) {
                if crate::build::compare::is_comparable(&nd) {
                    return Ok(Some(false));
                }
                // With floats in it, the algebraic proofs below would work on
                // binary fractions with huge numerators for minutes.
                if (only_true || has_float(&diff)) && self.has_significant_value(&nd) {
                    return Ok(Some(false));
                }
            }
        }
        if let Ok(Some(zero)) = crate::ext::certified_sign::algebraic_zero(&diff) {
            return Ok(Some(zero));
        }
        if let Some(value) = self.equals_surd_proof(&diff)? {
            return Ok(Some(value));
        }
        // Keep the degree safeguard for unresolved algebraic proofs.
        let has_surds = post_order(std::slice::from_ref(&diff)).iter().any(|n| {
            matches!(n.node(), Node::Pow([b, _]) if matches!(b.as_number(), Some(Number::Integer(_))))
        });
        // A part that is not algebraic makes minimal_polynomial raise
        // NotAlgebraic (equals is then undecided), once it has the
        // minimal polynomials of the algebraic parts before it.
        if has_surds && degree_bound(&diff).0.is_none_or(|d| d > 64) {
            return Err(unsupported("proving a numeric difference zero"));
        }
        match crate::ext::polys::polys().minimal_polynomial(self, &diff) {
            Ok((mp, _)) => Ok(Some(matches!(mp.node(), Node::Symbol(_)))),
            Err(Error::Polynomial(m)) if m.starts_with("NotAlgebraic") => Ok(None),
            Err(_) if has_surds => Err(unsupported("proving a numeric difference zero")),
            Err(e) if crate::ext::polys::is_not_algebraic_or_impl(&e) => Ok(None),
            Err(e) => Err(e),
        }
    }
    fn equals_factors(&self, diff: &Expr) -> Vec<Expr> {
        // diff.as_coeff_mul()[1]: Mul.as_coeff_mul(rational=True) removes
        // a Rational coefficient; another negative Number becomes -1 times
        // its negation, which stays a factor.
        match diff.node() {
            Node::Mul(_) => {
                let mut args = sympy_args(diff);
                let lead = &args[0];
                let is_number_class = lead.as_number().is_some()
                    || matches!(
                        lead.node(),
                        Node::Special(Special::Infinity | Special::NegativeInfinity | Special::NaN)
                    );
                if matches!(
                    lead.as_number(),
                    Some(Number::Integer(_) | Number::Rational(_))
                ) {
                    args[1..].to_vec()
                } else if is_number_class && ask(lead, Fact::ExtendedNegative) == Some(true) {
                    args[0] = self.neg_(lead);
                    args
                } else {
                    args
                }
            }
            _ => vec![diff.clone()],
        }
    }
    fn equals_nc(&self, diff: &Expr) -> Result<Option<bool>> {
        let mut free: Vec<Expr> = self.free_symbols(diff).into_iter().collect();
        if free.iter().all(crate::assume::commutes) {
            return Err(unsupported(
                "a noncommutative difference of commutative symbols",
            ));
        }
        free.sort_by_key(crate::order::sort_key);
        for w in free.iter().filter(|w| crate::assume::commutes(w)) {
            let deriv = self.diff1(diff, w)?;
            if !deriv.is_zero() {
                let (_, t) = self.as_coeff_add(&deriv);
                let pure = t.is_zero() || self.pure_complex(&deriv).is_some();
                // is_constant gives its failing number (None) or False.
                return Ok(if pure { Some(false) } else { None });
            }
        }
        // fuzzy_not(fuzzy_or(den.is_zero for den in denoms(diff)))
        for p in post_order(std::slice::from_ref(diff)) {
            if !Self::is_expr_node(&p) {
                continue;
            }
            let (_, den) = self.fraction(&p, false);
            if den.is_one() {
                continue;
            }
            for d in self.make_mul_args(&den) {
                if crate::assume::facts(&d).zero() == Some(true) {
                    return Ok(Some(false));
                }
            }
        }
        // constant True: `diff._random()` is None for noncommutative
        // symbols; constant None: None.
        Ok(None)
    }
    fn has_significant_value(&self, v: &Expr) -> bool {
        let Some((re, im)) = self.as_real_imag(v, true, None) else {
            return false;
        };
        [re, im]
            .iter()
            .any(|p| p.as_number().is_some_and(|n| !n.is_zero() && n.prec() != 1))
    }
    fn equals_symbolic(&self, diff: &Expr) -> Result<Option<bool>> {
        let Some(constant) = self.is_constant_failing(diff)? else {
            return Err(unsupported("a difference with non-symbol free symbols"));
        };
        Ok(match constant {
            Constant::False => Some(false),
            Constant::Unknown => None,
            // a comparable nonzero value proves the difference nonzero
            Constant::True => match self.random_value(diff, None, DEFAULT_BOUNDS) {
                Ok(Some(nd))
                    if !nd.as_number().is_some_and(Number::is_zero)
                        && crate::build::compare::is_comparable(&nd) =>
                {
                    Some(false)
                }
                Err(Error::Unsupported(_)) | Ok(_) => None,
                Err(error) => return Err(error),
            },
            // `constant not in (True, None) and constant != 0`: a nonzero
            // number other than 1 (the integer 1 compares equal to True;
            // a Float 1.0 doesn't, and a Float 0.0 is != 0)
            Constant::Failing(n) => match n.as_number() {
                Some(Number::Integer(i)) if i.is_zero() || *i == 1.into() => None,
                _ => Some(false),
            },
        })
    }
    fn random_number_value(&self, e: &Expr) -> Result<Option<Expr>> {
        self.random_value(e, None, DEFAULT_BOUNDS)
    }
}
