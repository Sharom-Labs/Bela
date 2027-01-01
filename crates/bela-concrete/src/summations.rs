//! `Sum.doit` and `summation` from `sympy/concrete/summations.py`:
//! `eval_sum` with `eval_sum_direct`, `eval_sum_symbolic` (linearity,
//! telescoping, Faulhaber's formula, geometric sums and Gosper's
//! algorithm), and the parts of `eval_sum_hyper` and `eval_sum_residue`
//! that decide when they don't apply.
//!
//! What isn't ported raises `NotImplementedError` (`Error::Unsupported`)
//! where SymPy would compute something: `hyperexpand` (the closed forms of
//! convergent hypergeometric series), residues and the zeta-function form of `Sum.eval_zeta_function`.
//!
//! Ported from SymPy 1.14, Copyright (c) SymPy Development Team,
//! BSD-3-Clause.

#![allow(clippy::collapsible_if, clippy::collapsible_else_if)]
#[allow(unused_imports)]
use crate::prelude::*;
use bela_polytools::prelude::OptionsConstructContext as _;
use bela_polytools::prelude::PartfracContext as _;
use bela_polytools::prelude::PolyMoreContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;
#[allow(unused_imports)]
use bela_sets::prelude::*;

use crate::assume::{Fact, facts};
use crate::error::{Error, Result};
use crate::expr::{Compound, Expr, Func, Node, Special};
use crate::hash::ExprMap;
use crate::number::Number;
use crate::order::sympy_args;
use crate::traverse::post_order;

use crate::build::concrete::iab;
use crate::build::summation_support::{has, is_nan, truthy, unsupported};

pub(crate) mod definite;
pub(crate) mod digamma;
pub mod direct;
pub(crate) mod exceptions;
pub(crate) mod gaps;
pub(crate) mod harmonic;
pub mod hypergeometric;
mod illegal;
mod raised_parameters;
pub mod residues;
pub mod symbolic;
pub mod telescoping;

fn is_special(e: &Expr, s: Special) -> bool {
    matches!(e.node(), Node::Special(t) if *t == s)
}

/// Whether a polynomial error is SymPy's `PolynomialError` (or one of its
/// subclasses), as opposed to the other `BasePolynomialError`s.
pub(crate) fn is_polynomial_error(e: &Error) -> bool {
    match e {
        Error::Polynomial(m) => {
            let kind = m.split_once(": ").map_or("", |(k, _)| k);
            !matches!(
                kind,
                "ExactQuotientFailed"
                    | "CoercionFailed"
                    | "GeneratorsNeeded"
                    | "DomainError"
                    | "NotInvertible"
            )
        }
        _ => false,
    }
}

/// The number of `oo`, `-oo`, `zoo` and `nan` in `e` (`_illegal` counts).
fn n_illegal(e: &Expr) -> usize {
    // `x.count(_)` counts the matching nodes of the preorder traversal.
    let own = usize::from(matches!(
        e.node(),
        Node::Special(
            Special::Infinity | Special::NegativeInfinity | Special::ComplexInfinity | Special::NaN
        )
    ));
    own + e.args().iter().map(n_illegal).sum::<usize>()
}

/// The result of `_eval_sum_hyper`: a finite prefix and a zero or
/// hypergeometric tail with its convergence condition.
pub(crate) enum Hyper {
    Finite(Expr),
    /// `numeric`: `f0*hyperexpand(h)` is a number (`is_number`); `unsure`:
    /// it may or may not be (hyperexpand would decide).
    Series {
        prefix: Expr,
        /// `combsimp(f).subs(i, 0)*hyperexpand(h)`, or why it couldn't be
        /// expanded.
        res: std::result::Result<Expr, Error>,
        /// The parameters `ap`, `bq`, the argument, and the first factor.
        series: (Vec<Expr>, Vec<Expr>, Expr, Expr),
        f0: Expr,
        cond: Expr,
        numeric: bool,
        unsure: bool,
    },
}

/// Whether `e` is `oo`, `-oo`, `zoo` or `nan`.
fn is_illegal(e: &Expr) -> bool {
    matches!(
        e.node(),
        Node::Special(
            Special::Infinity | Special::NegativeInfinity | Special::ComplexInfinity | Special::NaN
        )
    )
}

#[cfg(test)]
mod rational_tail_tests {
    use super::*;
    use crate::expr::Context;

    #[test]
    fn whole_term_gosper_precedes_partial_fractions() {
        crate::test_support::install_subsystems();
        let c = Context::new();
        let k = c.symbol("k");
        let den = c.mul_((0..6).map(|j| c.add_(vec![k.clone(), c.int(j)])).collect());
        let f = c.div_(&c.one(), &den);
        assert_eq!(
            c.try_rational_gosper_sum(&f, &k, &c.one(), &c.special(Special::Infinity)),
            Some(c.div_(&c.one(), &c.int(600)))
        );
    }

    #[test]
    fn never_telescope_across_boundary_or_interior_poles() {
        let c = Context::new();
        let k = c.symbol("k");
        for pole in [1, 3] {
            for multiplicity in [1, 2] {
                let singular = c.pow_(&c.sub_(&k, &c.int(pole)), &c.int(multiplicity));
                let regular = c.pow_(&c.add_(vec![k.clone(), c.one()]), &c.int(3 - multiplicity));
                let f = c.div_(&c.one(), &c.mul_(vec![singular, regular]));
                assert!(
                    c.try_rational_gosper_sum(&f, &k, &c.one(), &c.special(Special::Infinity))
                        .is_none()
                );
            }
        }
    }

    #[test]
    fn nonsummable_rational_tail_keeps_the_existing_path() {
        let c = Context::new();
        let k = c.symbol("k");
        let f = c.div_(&c.one(), &c.add_(vec![c.pow_(&k, &c.int(3)), c.one()]));
        assert!(
            c.try_rational_gosper_sum(&f, &k, &c.one(), &c.special(Special::Infinity))
                .is_none()
        );
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait SummationsContext {
    /// `telescopic(L, R, (i, a, b))`.
    fn telescopic_pub(
        &self,
        l: &Expr,
        r: &Expr,
        i: &Expr,
        a: &Expr,
        b: &Expr,
    ) -> Result<Option<Expr>>;
    /// `_dummy_with_inherited_properties_concrete(Tuple(x, a, b))`.
    fn dummy_with_inherited_pub(&self, xab: &Expr) -> Result<Option<Expr>>;
    /// `Sum.eval_zeta_function(f, limits)` of the Sum `e`: a Hurwitz zeta
    /// function where it converges, else `e`.
    fn eval_zeta_function(
        &self,
        e: &Expr,
        f: &Expr,
        i: &Expr,
        a: &Expr,
        b: &Expr,
    ) -> Result<Option<Expr>>;
    /// `eval_sum(f, (i, a, b))`.
    fn eval_sum(&self, f: &Expr, i: &Expr, a: &Expr, b: &Expr) -> Result<Option<Expr>>;
}

impl SummationsContext for crate::Context {
    fn telescopic_pub(
        &self,
        l: &Expr,
        r: &Expr,
        i: &Expr,
        a: &Expr,
        b: &Expr,
    ) -> Result<Option<Expr>> {
        self.check_all([l, r, i, a, b])?;
        self.telescopic(l, r, i, a, b)
    }
    fn dummy_with_inherited_pub(&self, xab: &Expr) -> Result<Option<Expr>> {
        self.check(xab)?;
        self.dummy_with_inherited(xab, false)
    }
    fn eval_zeta_function(
        &self,
        e: &Expr,
        f: &Expr,
        i: &Expr,
        a: &Expr,
        b: &Expr,
    ) -> Result<Option<Expr>> {
        use crate::build::compare::is_comparable;
        if is_comparable(a) && is_comparable(b) && self.is_gt(a, b) == Some(true) {
            let one = self.one();
            // The same limits again for `b = a - 1`: SymPy's RecursionError.
            return crate::recursion::nested(|| {
                self.eval_zeta_function(
                    e,
                    f,
                    i,
                    &self.add_(vec![b.clone(), one.clone()]),
                    &self.sub_(a, &one),
                )
            })?;
        }
        // `zeta(s, q)` is the sum from a finite lower limit.
        if !is_special(b, Special::Infinity) || is_special(a, Special::NegativeInfinity) {
            return Ok(None);
        }
        let w = self.wild("w", &[], vec![i.clone()], vec![])?;
        let y = self.wild("y", &[], vec![i.clone()], vec![])?;
        let z = self.wild("z", &[], vec![i.clone()], vec![])?;
        let base = self.add_(vec![self.mul_(vec![w.clone(), i.clone()]), y.clone()]);
        let pat = self.pow_(&base, &self.neg_(&z));
        let Some(m) = self.pattern_match(f, &pat, false)? else {
            return Ok(None);
        };
        if m.0.is_empty() {
            return Ok(None);
        }
        let get = |k: &Expr| {
            m.0.iter()
                .find(|(w, _)| w == k)
                .map(|(_, v)| v.clone())
                .ok_or_else(|| Error::Key(crate::display::to_str(k)))
        };
        let (wv, yv, s) = (get(&w)?, get(&y)?, get(&z)?);
        let coeff = self.div_(&self.one(), &self.pow_(&wv, &s));
        let q = self.add_(vec![self.div_(&yv, &wv), a.clone()]);
        let zeta = self.func_(Func::Zeta, vec![s.clone(), q.clone()]);
        let n0 = self.set_singleton(Compound::Naturals0);
        let contains = self.contains_new(&self.neg_(&q), &n0, true)?;
        let re_s = self.func_(Func::Re, vec![s.clone()]);
        let mut conditions = vec![
            self.not(&contains)?,
            self.relational(Compound::StrictGreaterThan, &re_s, &self.one())?,
        ];
        // `(w*t)**(-s) = w**(-s)*t**(-s)` for every `t = k + q`: if `w` is
        // positive, if every `t` is, or for an integer `s`.
        if facts(&s).integer() != Some(true)
            && facts(&wv).positive() != Some(true)
            && facts(&q).positive() != Some(true)
        {
            let mut positive = vec![];
            for factor in [&wv, &q] {
                if facts(factor).positive().is_none() {
                    positive.push(self.relational(
                        Compound::StrictGreaterThan,
                        factor,
                        &self.zero(),
                    )?);
                }
            }
            if positive.is_empty() {
                return Ok(None);
            }
            conditions.push(self.and_or(false, positive)?);
        }
        let cond = self.and_or(true, conditions)?;
        let r = self.piecewise_new(
            vec![
                (self.mul_(vec![coeff, zeta]), cond),
                (e.clone(), self.boolean(true)),
            ],
            true,
        )?;
        Ok(Some(r))
    }
    fn eval_sum(&self, f: &Expr, i: &Expr, a: &Expr, b: &Expr) -> Result<Option<Expr>> {
        use crate::build::compare::is_comparable;
        let one = self.one();
        if facts(f).zero() == Some(true) {
            return Ok(Some(self.zero()));
        }
        if !self.free_symbols(f).contains(i) {
            let n = self.add_(vec![self.sub_(b, a), one]);
            return Ok(Some(self.mul_(vec![f.clone(), n])));
        }
        if a == b {
            return Ok(Some(self.subs_(f, i, a)?));
        }
        if is_comparable(a) && is_comparable(b) && self.is_gt(a, b) == Some(true) {
            // `b + 1 > a - 1` again when `b = a - 1`: SymPy recurses until
            // its RecursionError, so this goes through the guard.
            return crate::recursion::nested(|| {
                self.eval_sum(
                    f,
                    i,
                    &self.add_(vec![b.clone(), one.clone()]),
                    &self.sub_(a, &one),
                )
            })?;
        }
        let is_pw = matches!(f.node(), Node::Func(Func::Piecewise, _));
        if is_pw {
            let pairs: Vec<(Expr, Expr)> = f
                .args()
                .iter()
                .map(|p| (p.args()[0].clone(), p.args()[1].clone()))
                .collect();
            if !pairs.iter().any(|(_, c)| self.free_symbols(c).contains(i)) {
                let mut newargs = Vec::new();
                for (ex, c) in pairs {
                    match self.eval_sum(&ex, i, a, b)? {
                        None => return Ok(None),
                        Some(n) => newargs.push((n, c)),
                    }
                }
                return Ok(Some(self.piecewise_new(newargs, true)?));
            }
        }
        let (f, delta_sum) = self.eval_sum_delta(f, i, a, b)?;
        if delta_sum.is_some() {
            return Ok(delta_sum);
        }
        let f = &f;
        let dif = self.sub_(b, a);
        let definite = matches!(dif.as_number(), Some(Number::Integer(_)));
        if definite && self.is_lt(&dif, &self.int(100)) == Some(true) {
            return Ok(Some(self.eval_sum_direct(f, i, a, b)?));
        }
        if is_pw {
            return Ok(None);
        }
        // The closed forms below don't notice an infinite term.
        let poles = crate::convergence::poles_among_terms(self, f, i, a, b)?;
        if !poles.is_empty() {
            if !definite {
                return Ok(None);
            }
            let terms = poles.iter().map(|r| self.subs_(f, i, r));
            return Ok(Some(self.add_(terms.collect::<Result<_>>()?)));
        }
        if *b == self.oo() {
            let (numerator, denominator) = self.as_numer_denom(f);
            let factors = self.make_mul_args(&denominator);
            if !has(&numerator, i)
                && factors.len() == 2
                && factors.contains(i)
                && let Some(parts) = factors.iter().filter(|t| *t != i).find_map(|t| {
                    self.linear_coeffs(t, std::slice::from_ref(i))
                        .filter(|p| p[0].is_one() && !self.free_symbols(&p[1]).is_empty())
                })
            {
                if !a.is_one() || crate::assume::ask(&numerator, Fact::Commutative) != Some(true) {
                    return Ok(None);
                }
                // Partial fractions give a difference of harmonic tails.
                // The shift-zero value is the Basel sum; negative integer
                // shifts have a pole on the lattice and must remain held.
                let zero = self.zero();
                let one = self.one();
                let t = &parts[1];
                let real = self.re_(t);
                let floor = self.func_r(Func::Floor, vec![real.clone()])?;
                let eq = |x: &Expr, y: &Expr| self.relational(Compound::Equality, x, y);
                let pole = self.and_or(
                    true,
                    vec![
                        eq(&self.im_(t), &zero)?,
                        eq(&real, &floor)?,
                        self.relational(Compound::StrictLessThan, &real, &zero)?,
                    ],
                )?;
                let held = self.sum1(f, i, a, b)?;
                let pg = self.func_r(
                    Func::Polygamma,
                    vec![zero.clone(), self.add_r(vec![one, t.clone()])?],
                )?;
                let fraction =
                    self.div_r(&self.add_r(vec![pg, self.special(Special::EulerGamma)])?, t)?;
                let basel = self.div_r(&self.pow_r(&self.pi(), &self.int(2))?, &self.int(6))?;
                return Ok(Some(self.piecewise(
                    vec![
                        (zero.clone(), eq(&numerator, &zero)?),
                        (self.mul_r(vec![numerator.clone(), basel])?, eq(t, &zero)?),
                        (held, pole),
                        (self.mul_r(vec![numerator, fraction])?, self.boolean(true)),
                    ],
                    true,
                )));
            }
        }
        if let Some(value) = self.try_rational_gosper_sum(f, i, a, b) {
            return Ok(Some(value));
        }
        if let Some(value) = self.harmonic_sum(f, i, a, b)? {
            return Ok(Some(value));
        }
        let value = match held(self.definite_sum(f, i, a, b).map(Some))? {
            Some(definite::Definite::Value(value)) => Some(value),
            Some(definite::Definite::Open) => return Ok(None),
            Some(definite::Definite::Other) | None => {
                let expanded = self.expand_(f);
                // Expanding powers can pull out a parameter that also occurs
                // in the ratio. E.g. splitting c**(2*i + 1) introduces an
                // artificial pole at c = 0 into the inner closed form
                // atan(c)/c. Try the whole term before factoring its sum.
                let whole = if is_special(b, Special::Infinity)
                    && matches!(expanded.node(), Node::Mul(_))
                    && expanded != *f
                    && self.as_independent_sym(&expanded, i).0 != self.as_independent_sym(f, i).0
                {
                    held(self.eval_sum_hyper(f, i, a, b))?
                } else {
                    None
                };
                match whole {
                    Some(value) => Some(value),
                    None => held(self.eval_sum_symbolic(&expanded, i, a, b))?,
                }
            }
        };
        if value.is_some() {
            return Ok(value);
        }
        // Last, and for the whole term only: the sum of a telescoping one is a
        // rational function, but its parts have digamma values.
        if let Some(value) = held(self.digamma_sum(&self.expand_(f), i, a, b))? {
            return Ok(Some(value));
        }
        if definite {
            return Ok(Some(self.eval_sum_direct(f, i, a, b)?));
        }
        Ok(None)
    }
}

/// A method that meets something without an implementation has no answer; the
/// sum itself is still one.
fn held<T>(found: Result<Option<T>>) -> Result<Option<T>> {
    match found {
        Err(Error::Unsupported(_)) => {
            let _ = crate::build::take_pending_error();
            Ok(None)
        }
        found => found,
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait SummationsContextInternal {
    /// `_dummy_with_inherited_properties_concrete(limits)`.
    fn dummy_with_inherited(&self, xab: &Expr, finite_index: bool) -> Result<Option<Expr>>;
    /// `Sum.doit`, registered with the kernel (`build::concrete_doit`).
    fn concrete_sum_doit(&self, e: &Expr, deep: bool) -> Result<Expr>;
    /// `apart(e, i)`, keeping `e` on a `PolynomialError`.
    fn apart_or_keep(&self, e: &Expr, i: &Expr) -> Result<Expr>;
    /// `_eval_matrix_sum(expression)`: the terms added directly, for the
    /// first limit with an integer number of terms.
    fn eval_matrix_sum(&self, e: &Expr) -> Result<Option<Expr>>;
    /// Sum a certified pole-free rational tail before partial fractions.
    /// Splitting a telescoper first repeats apart/hypergeometric work on
    /// every suffix. Gosper instead finds one antidifference for the whole
    /// term. Only exact numerical results bypass the existing form policy.
    fn try_rational_gosper_sum(&self, f: &Expr, i: &Expr, a: &Expr, b: &Expr) -> Option<Expr>;
}

impl SummationsContextInternal for crate::Context {
    fn dummy_with_inherited(&self, xab: &Expr, finite_index: bool) -> Result<Option<Expr>> {
        let (x, a, b) = iab(xab);
        // `x._assumptions`: a symbol's own, else (a `_diff_wrt` variable
        // such as a random symbol) the facts known of it.
        let has = |f: Fact| match x.node() {
            Node::Symbol(sym) => sym.assumptions().contains(&(f, true)),
            _ => crate::assume::ask(&x, f) == Some(true),
        };
        const CONSIDER: [Fact; 14] = [
            Fact::ExtendedNonnegative,
            Fact::Nonnegative,
            Fact::ExtendedNonpositive,
            Fact::Nonpositive,
            Fact::ExtendedPositive,
            Fact::Positive,
            Fact::ExtendedNegative,
            Fact::Negative,
            Fact::Integer,
            Fact::Rational,
            Fact::Finite,
            Fact::Zero,
            Fact::Real,
            Fact::ExtendedReal,
        ];
        let mut keep = Vec::new();
        let mut add = Vec::new();
        for f in CONSIDER {
            if has(f) {
                keep.push((f, true));
            } else if crate::assume::ask(&a, f) == Some(true)
                && crate::assume::ask(&b, f) == Some(true)
            {
                add.push((f, true));
            }
        }
        // An infinite endpoint is not a summation index. An actual term
        // in an unbounded lattice is finitely many unit steps from a finite
        // point, even for a bilateral sum. Do not give the working dummy
        // the endpoints' ability to specialize to infinity: e.g. 1**i is
        // one at each term, and holding it can derail hypergeometric summation.
        let infinite_endpoint =
            |e: &Expr| is_special(e, Special::Infinity) || is_special(e, Special::NegativeInfinity);
        let finite = |e: &Expr| crate::assume::ask(e, Fact::Finite);
        if finite_index
            && a != b
            && finite(&x).is_none()
            && ((infinite_endpoint(&a) && (infinite_endpoint(&b) || finite(&b) == Some(true)))
                || (infinite_endpoint(&b) && finite(&a) == Some(true)))
        {
            add.push((Fact::Finite, true));
        }
        if add.is_empty() {
            return Ok(None);
        }
        keep.extend(add);
        Ok(Some(self.dummy(Some("d"), &keep, None)?))
    }
    fn concrete_sum_doit(&self, e: &Expr, deep: bool) -> Result<Expr> {
        let args = e.args();
        let mut f = if deep {
            self.doit(&args[0])?
        } else {
            args[0].clone()
        };
        let limits = &args[1..];
        let mut reps: ExprMap<Expr> = ExprMap::default();
        for xab in limits {
            if let Some(d) = self.dummy_with_inherited(xab, true)? {
                reps.insert(xab.args()[0].clone(), d);
            }
        }
        if !reps.is_empty() {
            let undo: ExprMap<Expr> = reps.iter().map(|(k, v)| (v.clone(), k.clone())).collect();
            let replaced = self.xreplace_one(e, &reps);
            let did = if crate::build::concrete::is_limits(&replaced) {
                self.limits_doit(&replaced, deep)?
            } else if deep {
                self.doit(&replaced)?
            } else {
                replaced
            };
            return Ok(self.xreplace_one(&did, &undo));
        }
        if crate::matrix_node::is_matrix(&args[0]) {
            let expanded = self.expand(e)?;
            if expanded != *e {
                return self.doit(&expanded);
            }
            // SymPy returns None when `_eval_matrix_sum` can't sum (a
            // symbolic number of terms); the Sum stays unevaluated here
            return Ok(self.eval_matrix_sum(e)?.unwrap_or_else(|| e.clone()));
        }
        // Before any limit is evaluated: another one may have no closed form.
        if self.has_empty_sequence(e) == Some(true) {
            return Ok(self.zero());
        }
        for (n, limit) in limits.iter().enumerate() {
            let (i, mut a, mut b) = iab(limit);
            let dif = self.sub_(&b, &a);
            if dif == self.int(-1) {
                return Ok(self.zero());
            }
            if facts(&dif).integer() == Some(true) && facts(&dif).negative() == Some(true) {
                let one = self.one();
                (a, b) = (self.add_(vec![b, one.clone()]), self.sub_(&a, &one));
                f = self.neg_(&f);
            }
            match self.eval_sum(&f, &i, &a, &b)? {
                None => {
                    if f == args[0] {
                        if let Some(z) = self.eval_zeta_function(e, &f, &i, &a, &b)? {
                            return Ok(z);
                        }
                        return Ok(e.clone());
                    }
                    return self.limits_new_(Compound::Sum, &f, limits[n..].to_vec(), 1);
                }
                Some(newf) => f = gaps::closed(self, &f, &[i, a, b], newf)?,
            }
        }
        if deep && !matches!(f.node(), Node::Func(Func::Piecewise, _)) {
            return self.doit(&f);
        }
        Ok(f)
    }
    fn apart_or_keep(&self, e: &Expr, i: &Expr) -> Result<Expr> {
        match self.apart(e, Some(i), false) {
            Ok(r) => Ok(r),
            Err(err) if is_polynomial_error(&err) => Ok(e.clone()),
            Err(err) => Err(err),
        }
    }
    fn eval_matrix_sum(&self, e: &Expr) -> Result<Option<Expr>> {
        let args = e.args();
        let mut f = args[0].clone();
        // Any empty index range annihilates the whole iterated sum. Check
        // before evaluating a nonempty inner limit and returning early.
        if self.has_empty_sequence(e) == Some(true) {
            return bela_matrices::expressions::special::zero_like(&f).map(Some);
        }
        for limit in &args[1..] {
            let (i, mut a, mut b) = iab(limit);
            let dif = self.sub_(&b, &a);
            if let Some(Number::Integer(d)) = dif.as_number() {
                if d.is_negative() {
                    let one = self.one();
                    (a, b) = (self.add_(vec![b, one.clone()]), self.sub_(&a, &one));
                    f = self.neg_(&f);
                }
                let newf = self.eval_sum_direct(&f, &i, &a, &b)?;
                return self.doit(&newf).map(Some);
            }
        }
        Ok(None)
    }
    fn try_rational_gosper_sum(&self, f: &Expr, i: &Expr, a: &Expr, b: &Expr) -> Option<Expr> {
        if !is_special(b, Special::Infinity)
            || !matches!(
                a.as_number(),
                Some(Number::Integer(_) | Number::Rational(_))
            )
            || self.is_expr_kind(
                f,
                std::slice::from_ref(i),
                crate::build::predicates::ExprKind::RationalFunction,
            ) != Some(true)
        {
            return None;
        }
        let (num, den) = self.as_numer_denom(f);
        let opts = bela_polytools::options::PolyOpts {
            domain: Some(bela_polys::domain::Dom::QQ),
            ..bela_polytools::options::PolyOpts::with_gens(std::slice::from_ref(i))
        };
        let polys = self
            .parallel_poly_from_expr_opts(&[num, den], &opts)
            .ok()?
            .ok()?;
        let (p, q) = (&polys[0], &polys[1]);
        // Quadratic denominators already have a cheap telescopic path.
        // A convergent rational tail must decay at least as k**-2.
        if q.rep.leaf().len() < 4
            || p.rep.leaf().is_empty()
            || q.rep.leaf().len() < p.rep.leaf().len() + 2
        {
            return None;
        }
        let shifted = self.poly_shift(q, a).ok()?;
        let coefficients = shifted.rep.leaf();
        // q(a+t) has nonnegative coefficients and a positive constant:
        // q cannot vanish anywhere on [a, infinity), including interior
        // lattice points. Never telescope across a hidden pole.
        if !coefficients.iter().all(|c| q.dom.is_nonnegative(c))
            || !coefficients.last().is_some_and(|c| q.dom.is_positive(c))
        {
            return None;
        }
        let result = self.gosper_sum(f, i, a, b).ok()??;
        matches!(
            result.as_number(),
            Some(Number::Integer(_) | Number::Rational(_))
        )
        .then_some(result)
    }
}
