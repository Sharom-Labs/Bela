//! `solveset(f, symbol, domain)`: the solutions of `f = 0` (or of a
//! relational `f`) as a set, and `_solveset`, its dispatch over the kinds
//! of equations.
//!
//! Copyright (c) SymPy Development Team, BSD-3-Clause (ported code).
#[allow(unused_imports)]
use crate::prelude::*;
use bela_sets::prelude::ConditionContext as _;
#[allow(unused_imports)]
use bela_sets::prelude::*;
#[allow(unused_imports)]
use bela_simplify::prelude::*;

pub mod check;
pub mod decomposition;
pub mod invert;
pub(crate) mod invert_range;
pub mod invert_trig;
pub mod modular;
pub mod multi;
mod parameters;
pub mod poly;
pub mod radical;
pub mod solvify;
pub mod transolve;
pub mod trig;
mod undefined;
pub(crate) mod verify;

use super::util::{has, is_add, is_func, is_kind, is_mul, is_symbol, without_hidden_zeros};
use crate::assume::Fact;
use crate::error::{Error, Result};
use crate::expr::{Compound, Context, Expr, Func, Node, Special};
use crate::set_node::is_finiteset;
use crate::set_node::is_set;
use crate::set_node::set_kind;

pub use crate::build::freeargs::has_bound_symbols;
pub use check::is_function_class_equation;

/// Which `TrigonometricFunction`/`HyperbolicFunction` class test.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FuncClass {
    Trig,
    Hyp,
}

fn is_infinite_special(e: &Expr) -> bool {
    matches!(
        e.node(),
        Node::Special(Special::ComplexInfinity | Special::Infinity | Special::NegativeInfinity)
    )
}

/// Only exposed additive/multiplicative nonfinite literals are sticky.
/// Do not descend through powers, functions or Piecewise branches: infinity
/// may be inverted, mapped to a finite value, or in an unselected branch.
fn has_nonfinite_addend(e: &Expr) -> bool {
    let term = |value: &Expr| {
        is_infinite_special(value)
            || matches!(value.node(), Node::Special(Special::NaN))
            || (is_mul(value)
                && value.args().iter().any(|factor| {
                    is_infinite_special(factor)
                        || matches!(factor.node(), Node::Special(Special::NaN))
                }))
    };
    term(e) || (is_add(e) && e.args().iter().any(term))
}

/// Restore the poles erased when a real relation was rebuilt: those of a
/// rational one, and all known ones where nothing is left of the relation.
fn preserve_inequality_poles(
    c: &Context,
    original: &Expr,
    rebuilt: &Expr,
    from: &Expr,
    to: &Expr,
    result: Expr,
) -> Result<Expr> {
    use bela_sets::inequalities::rel_parts;
    let Some((k, l, r)) = rel_parts(original) else {
        return Ok(result);
    };
    if k == Compound::Equality || !is_symbol(from) {
        return Ok(result);
    }
    let retained =
        rel_parts(rebuilt).map_or_else(Vec::new, |(_, l, r)| c.strict_rational_poles(&[l, r], to));
    let mut result = result;
    let poles = if crate::set_node::is_true(rebuilt) {
        bela_sets::inequalities::poles_of(c, &[l, r], from)?
    } else {
        c.strict_rational_poles(&[l, r], from)
    };
    for pole in poles {
        if !retained.contains(&c.xreplace1(&pole, from, to)) {
            let excluded = c.solveset_full(&pole, Some(from), &c.reals())?;
            result = c.set_complement(&result, &excluded, true)?;
        }
    }
    bela_sets::inequalities::univariate::without_outer_points(c, result)
}

#[cfg(test)]
mod lost_points_tests;
#[cfg(test)]
mod nonfinite_tests;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait SolvesetContext {
    /// `solveset(f, symbol, domain)`; `symbol` `None` when it isn't given.
    fn solveset_full(&self, f: &Expr, symbol: Option<&Expr>, domain: &Expr) -> Result<Expr>;
    /// Public single-equation entry point; preserve unresolved parameter
    /// fibers instead of returning candidates for a generic stratum.
    fn solveset_parametric(&self, f: &Expr, symbol: Option<&Expr>, domain: &Expr) -> Result<Expr>;
    /// `solveset(f, symbol, domain)`.
    fn solveset(&self, f: &Expr, symbol: &Expr, domain: &Expr) -> Result<Expr>;
    /// `solveset_real(f, symbol)`.
    fn solveset_reals(&self, f: &Expr, symbol: &Expr) -> Result<Expr>;
    /// `solveset_complex(f, symbol)`.
    fn solveset_complex(&self, f: &Expr, symbol: &Expr) -> Result<Expr>;
    /// `a.dummy_eq(b)`: equal up to the bound symbols and a single dummy.
    fn dummy_eq(&self, a: &Expr, b: &Expr) -> Result<bool>;
}

impl SolvesetContext for crate::Context {
    fn solveset_full(&self, f: &Expr, symbol: Option<&Expr>, domain: &Expr) -> Result<Expr> {
        // The sets reach the solvers again through `ext::solve`.
        crate::install();
        self.check(f)?;
        self.check(domain)?;
        if bela_sets::primes::is_prime_set(domain) {
            return Err(Error::NotImplemented(
                "solving over Primes is not supported".into(),
            ));
        }
        if let Some(s) = symbol {
            self.check(s)?;
        }
        if crate::set_node::is_true(f) {
            return Ok(domain.clone());
        }
        if crate::set_node::is_false(f) {
            return Ok(self.empty_set());
        }
        let is_rel = matches!(f.node(), Node::Compound(k, _) if k.is_relational());
        if !crate::build::logic::is_expr(f) && !is_rel {
            return Err(Error::InvalidArgument(format!(
                "{} is not a valid SymPy expression",
                crate::display::to_str(f)
            )));
        }
        if let Some(s) = symbol {
            let srel = matches!(s.node(), Node::Compound(k, _) if k.is_relational());
            if !crate::build::logic::is_expr(s) && !srel {
                return Err(Error::InvalidArgument(format!(
                    "{} is not a valid SymPy symbol",
                    crate::display::to_str(s)
                )));
            }
        }
        if !is_set(domain) {
            return Err(Error::InvalidArgument(format!(
                "{} is not a valid domain",
                crate::display::to_str(domain)
            )));
        }
        let free = self.free_symbols(f);
        let mut f = f.clone();
        if crate::build::piecewise_fold::has_piecewise(&f) {
            f = self.piecewise_fold(&f, Some(true))?;
        }
        let symbol = match symbol {
            Some(s) => s.clone(),
            None => {
                if free.is_empty() {
                    let b = self.relational(Compound::Equality, &f, &self.zero())?;
                    if crate::set_node::is_true(&b) {
                        return Ok(domain.clone());
                    }
                    if crate::set_node::is_false(&b) {
                        return Ok(self.empty_set());
                    }
                    return Err(Error::NotImplemented(format!(
                        "relationship between value and 0 is unknown: {}",
                        crate::display::to_str(&b)
                    )));
                }
                if free.len() == 1 {
                    free.iter().next().unwrap().clone()
                } else {
                    return Err(Error::InvalidArgument(crate::error_text::filldedent(
                        "The independent variable must be specified for a multivariate equation.",
                    )));
                }
            }
        };
        if !is_symbol(&symbol) {
            // recast_to_symbols
            let d = self.dummy(Some("X0"), &[], None)?;
            let fs = self.subs(&f, &symbol, &d)?;
            let r = self.solveset_full(&fs, Some(&d), domain)?;
            return Ok(self.xreplace1(&r, &d, &symbol));
        }
        // solveset ignores the assumptions on the symbol.
        let given = match symbol.node() {
            Node::Symbol(s) => s.given().to_vec(),
            _ => unreachable!(),
        };
        let newsym = if self.is_real_domain(domain)? {
            (given != [(Fact::Real, true)])
                .then(|| self.dummy(Some("R"), &[(Fact::Real, true)], None))
        } else if self.set_is_subset(domain, &self.complexes())? == Some(true) {
            (given != [(Fact::Complex, true)])
                .then(|| self.dummy(Some("C"), &[(Fact::Complex, true)], None))
        } else {
            None
        };
        if let Some(newsym) = newsym {
            let newsym = newsym?;
            let fx = self.xreplace1(&f, &symbol, &newsym);
            let rv = self.solveset_full(&fx, Some(&newsym), domain)?;
            let back = crate::subs::xreplace(
                std::slice::from_ref(&rv),
                &[(newsym.clone(), symbol.clone())].into_iter().collect(),
            );
            let restored = match back {
                Ok(mut v) => {
                    let r2 = v.pop().unwrap();
                    if self.dummy_eq(&rv, &r2)? { r2 } else { rv }
                }
                Err(Error::Type(_) | Error::RelationalTruth(_)) => rv,
                Err(e) => return Err(e),
            };
            return if self.is_real_domain(domain)? {
                preserve_inequality_poles(self, &f, &fx, &symbol, &newsym, restored)
            } else {
                Ok(restored)
            };
        }
        let original = f;
        let f = self.solveset_prepare(&without_hidden_zeros(self, &original)?)?;
        let result = self.solveset_inner(&f, &symbol, domain, true)?;
        let result = undefined::without_undefined(self, &original, &symbol, result, domain)?;
        if is_finiteset(&result) {
            // Polynomial/rational fast paths may return a nonfinite root
            // without intersecting the requested domain. A definite domain
            // exclusion is not a solution (in particular NaN is not complex).
            // Preserve undecidable memberships rather than claiming more.
            // Real-power inversion and forced logarithm combination can lose
            // the principal branch. For finite explicit candidates, a provably
            // non-real residual cannot be zero, in either solution domain.
            // This correction is limited to the documented affine-log family
            // and translated integer-target principal-power witnesses. Other principal-branch incompatibilities retain
            // the upstream dialect until reviewed individually.
            let branch_sensitive = if let [a, b] = original.args() {
                if is_add(&original) && (*domain == self.reals() || self.is_complexes(domain)) {
                    if is_func(a, Func::Log)
                        && is_func(b, Func::Log)
                        && a.args().len() == 1
                        && b.args().len() == 1
                    {
                        let u = self.sub(&a.args()[0], &symbol)?;
                        let v = self.sub(&b.args()[0], &symbol)?;
                        // Translation of the pinned affine-log examples does
                        // not change their branch condition. A negative pair
                        // contributes +2*pi*i, never a zero residual.
                        crate::assume::facts(&u).integer() == Some(true)
                            && crate::assume::facts(&v).integer() == Some(true)
                            && self.free_symbols(&u).is_empty()
                            && self.free_symbols(&v).is_empty()
                    } else if *domain == self.reals() {
                        let mut sensitive = false;
                        for (term, constant) in [(a, b), (b, a)] {
                            if let Node::Pow([base, exponent]) = term.node() {
                                let shift = self.sub(base, &symbol)?;
                                sensitive |= self.free_symbols(&shift).is_empty()
                                    && crate::assume::facts(&shift).integer() == Some(true)
                                    && self.free_symbols(constant).is_empty()
                                    && crate::assume::facts(constant).integer() == Some(true)
                                    && (*exponent == self.rational(1, 3)?
                                        || *exponent == self.rational(2, 3)?);
                            }
                        }
                        sensitive
                    } else {
                        false
                    }
                } else {
                    false
                }
            } else {
                false
            };
            let mut members = Vec::with_capacity(result.args().len());
            for candidate in result.args() {
                if crate::set_node::is_false(&self.set_contains(domain, candidate)?) {
                    continue;
                }
                if branch_sensitive
                    && self.free_symbols(candidate).is_empty()
                    && !self.is_rootof(candidate)
                {
                    let residual = if is_kind(&original, Compound::Equality) {
                        let a = original.args();
                        self.sub(
                            &self.subs(&a[0], &symbol, candidate)?,
                            &self.subs(&a[1], &symbol, candidate)?,
                        )?
                    } else {
                        self.subs(&original, &symbol, candidate)?
                    };
                    if crate::build::logic::is_expr(&residual)
                        && self.free_symbols(&residual).is_empty()
                        && crate::assume::facts(&residual).real() == Some(false)
                    {
                        continue;
                    }
                }
                members.push(candidate.clone());
            }
            if members.len() != result.args().len() {
                let filtered = self.finite_set(members, true)?;
                return if self.is_real_domain(domain)? {
                    preserve_inequality_poles(self, &original, &f, &symbol, &symbol, filtered)
                } else {
                    Ok(filtered)
                };
            }
        }
        if self.is_real_domain(domain)? {
            preserve_inequality_poles(self, &original, &f, &symbol, &symbol, result)
        } else {
            Ok(result)
        }
    }
    fn solveset_parametric(&self, f: &Expr, symbol: Option<&Expr>, domain: &Expr) -> Result<Expr> {
        if let Some(x) = symbol
            && is_symbol(x)
            && is_set(domain)
        {
            crate::install();
            if let Some(answer) = transolve::solve_power_fibers(self, f, x, domain)? {
                return Ok(answer);
            }
        }
        if let Some(x) = symbol
            && is_symbol(x)
            && is_set(domain)
            && crate::solve::has_vanishing_affine_coefficient(self, f, x)
        {
            crate::install();
            let zero = self.zero();
            let predicate = self.relational(Compound::Equality, f, &zero)?;
            if self.is_complexes(domain)
                && let Some(parts) = self.linear_coeffs(f, std::slice::from_ref(x))
                && let Some(rhs_parameter) = self.free_symbols(&parts[1]).into_iter().next()
                && matches!(rhs_parameter.node(), Node::Symbol(s) if s.given().is_empty())
                && self
                    .linear_coeffs(&parts[1], std::slice::from_ref(&rhs_parameter))
                    .is_some_and(|p| {
                        p.iter()
                            .all(|t| t.as_number().is_some_and(|n| n.is_exact()))
                    })
            {
                let eq = |a: &Expr| self.relational(Compound::Equality, a, &zero);
                let degenerate = self.and_or(true, vec![eq(&parts[0])?, eq(&parts[1])?])?;
                let all = self.condition_set(x, &degenerate, domain)?;
                let regular = self.relational(Compound::Unequality, &parts[0], &zero)?;
                let root = self.div_r(&self.neg_(&parts[1]), &parts[0])?;
                let point = self.finite_set(vec![root], true)?;
                let singleton = self.condition_set(x, &regular, &point)?;
                return self.union2(&all, &singleton);
            }
            return self.condition_set(x, &predicate, domain);
        }
        if let Some(x) = symbol
            && is_symbol(x)
            && is_set(domain)
            && let Some(solution) = self.solveset_coefficient_fibers(f, x, domain)?
        {
            return parameters::complete_for_parameters(self, f, x, domain, solution);
        }
        let solution = self.solveset_full(f, symbol, domain)?;
        match symbol {
            Some(x) if is_symbol(x) && is_set(domain) => {
                parameters::complete_for_parameters(self, f, x, domain, solution)
            }
            _ => Ok(solution),
        }
    }
    fn solveset(&self, f: &Expr, symbol: &Expr, domain: &Expr) -> Result<Expr> {
        self.solveset_full(f, Some(symbol), domain)
    }
    fn solveset_reals(&self, f: &Expr, symbol: &Expr) -> Result<Expr> {
        self.solveset(f, symbol, &self.reals())
    }
    fn solveset_complex(&self, f: &Expr, symbol: &Expr) -> Result<Expr> {
        self.solveset(f, symbol, &self.complexes())
    }
    fn dummy_eq(&self, a: &Expr, b: &Expr) -> Result<bool> {
        let s = self.as_dummy(a)?;
        let o = self.as_dummy(b)?;
        let dummies: Vec<Expr> = self
            .free_symbols(&s)
            .into_iter()
            .filter(|d| matches!(d.node(), Node::Symbol(sym) if sym.dummy_index().is_some()))
            .collect();
        if dummies.len() != 1 {
            return Ok(s == o);
        }
        let ofree: Vec<Expr> = self.free_symbols(&o).into_iter().collect();
        if ofree.len() != 1 {
            return Ok(s == o);
        }
        let tmp = self.dummy(None, &[], None)?;
        let s2 = self.xreplace1(&s, &dummies[0], &tmp);
        let o2 = self.xreplace1(&o, &ofree[0], &tmp);
        Ok(s2 == o2)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait SolvesetContextInternal {
    /// `solveset(f, x, domain)` split on the zeros of a parameter that
    /// multiplies the unknown, or `None` when no such split applies.
    /// Solving divides by that parameter, or drops it as a factor, which is
    /// wrong where it vanishes: `a*x**2 - 1` has no root at `a = 0`, and
    /// `a*sin(x)` is zero everywhere there.
    fn solveset_coefficient_fibers(
        &self,
        f: &Expr,
        x: &Expr,
        domain: &Expr,
    ) -> Result<Option<Expr>>;
    /// `domain is S.Complexes`.
    fn is_complexes(&self, d: &Expr) -> bool;
    /// `domain.is_subset(S.Reals)`.
    fn is_real_domain(&self, d: &Expr) -> Result<bool>;
    /// The `Abs`-masked rewrite as `Piecewise` that `solveset` applies
    /// before `_solveset`.
    fn solveset_prepare(&self, f: &Expr) -> Result<Expr>;
    /// `_masked(f, Abs)`: each `Abs` replaced by a real dummy, with the
    /// list `(dummy, Abs)` to restore them, innermost last.
    fn masked_abs(&self, f: &Expr) -> Result<(Expr, Vec<(Expr, Expr)>)>;
    /// `_solveset(f, symbol, domain, _check)`. SymPy's recursion through
    /// it (`solveset(x**n + 1, x)` for a negative `n`) ends in
    /// `RecursionError`; a level weighs as the Python frames it takes.
    fn solveset_inner(&self, f0: &Expr, symbol: &Expr, domain: &Expr, check: bool) -> Result<Expr>;
    fn solveset_level(&self, f0: &Expr, symbol: &Expr, domain: &Expr, check: bool) -> Result<Expr>;
    /// A product can have isolated zeros even when a factor has poles.
    /// Only split when EVERY factor has a finite explicit solution set, then
    /// check each candidate in the original product, including its other
    /// factors. Unknown/implicit solution sets retain the existing fallback.
    fn solveset_finite_product_roots(
        &self,
        f: &Expr,
        symbol: &Expr,
        domain: &Expr,
    ) -> Result<Option<Expr>>;
    /// The branch of `_solveset` for an equation the inverter left as it
    /// was: radicals, `Abs`, rational functions, then `_transolve` and
    /// factoring.
    fn solveset_unsolved_form(
        &self,
        f: &Expr,
        equation: &Expr,
        symbol: &Expr,
        domain: &Expr,
    ) -> Result<Expr>;
    /// Whether `e` is a `CRootOf`.
    fn is_rootof(&self, e: &Expr) -> bool;
}

impl SolvesetContextInternal for crate::Context {
    fn solveset_coefficient_fibers(
        &self,
        f: &Expr,
        x: &Expr,
        domain: &Expr,
    ) -> Result<Option<Expr>> {
        crate::install();
        let difference = match f.node() {
            Node::Compound(Compound::Equality, sides) => self.sub(&sides[0], &sides[1])?,
            _ => f.clone(),
        };
        let difference = without_hidden_zeros(self, &difference)?;
        let may_vanish = |e: &Expr| may_vanish(self, e);
        let zero = self.zero();
        let vanishes = |e: &Expr| self.relational(Compound::Equality, e, &zero);
        if is_mul(&difference) {
            let (coeff, rest) = self.indep_mul(&difference, x);
            // Every factor is finite at every point, so the product vanishes
            // exactly where one of them does.
            if !has(&rest, x) || !entire_expr(&rest) {
                return Ok(None);
            }
            let factors = self.make_mul_args(&rest);
            let splits = factors.len() > 1
                && factors
                    .iter()
                    .any(|p| crate::solve::has_vanishing_affine_coefficient(self, p, x));
            let coefficient = may_vanish(&coeff);
            if !coefficient && !splits {
                return Ok(None);
            }
            let mut parts = vec![];
            if coefficient {
                parts.push(self.condition_set(x, &vanishes(&coeff)?, domain)?);
            }
            if splits {
                for factor in &factors {
                    parts.push(self.solveset_parametric(factor, Some(x), domain)?);
                }
            } else {
                parts.push(self.solveset_parametric(&rest, Some(x), domain)?);
            }
            return self.set_union(parts, true).map(Some);
        }
        if !is_add(&difference) {
            return Ok(None);
        }
        let (constant, dependent) = self.indep_add(&difference, x);
        let (coeff, rest) = self.indep_mul(&dependent, x);
        if !has(&rest, x) || !may_vanish(&coeff) || !entire_expr(&rest) {
            return Ok(None);
        }
        // Where the coefficient vanishes the equation is `constant = 0`:
        // true everywhere or nowhere.
        let generic = self.solveset_full(f, Some(x), domain)?;
        let regular = self.relational(Compound::Unequality, &coeff, &zero)?;
        let generic = self.condition_set(x, &regular, &generic)?;
        let both = self.and_or(true, vec![vanishes(&coeff)?, vanishes(&constant)?])?;
        let degenerate = self.condition_set(x, &both, domain)?;
        self.union2(&degenerate, &generic).map(Some)
    }
    fn is_complexes(&self, d: &Expr) -> bool {
        set_kind(d) == Some(Compound::Complexes)
    }
    fn is_real_domain(&self, d: &Expr) -> Result<bool> {
        Ok(self.set_is_subset(d, &self.reals())? == Some(true))
    }
    fn solveset_prepare(&self, f: &Expr) -> Result<Expr> {
        let (f, mask) = self.masked_abs(f)?;
        let mut f = self.rewrite(&f, crate::rewrite::Target::Piecewise)?;
        for (d, e) in mask {
            let inner = self.rewrite(&e.args()[0], crate::rewrite::Target::Piecewise)?;
            let e = self.func(Func::Abs, &[inner])?;
            f = self.xreplace1(&f, &d, &e);
        }
        self.piecewise_fold(&f, Some(true))
    }
    fn masked_abs(&self, f: &Expr) -> Result<(Expr, Vec<(Expr, Expr)>)> {
        let mut atoms = super::util::atoms_where(f, |e| is_func(e, Func::Abs));
        crate::order::ordered(&mut atoms);
        let mut mask: Vec<(Expr, Expr)> = vec![];
        for (k, a) in atoms.into_iter().enumerate() {
            let mut a = a;
            for (o, n) in &mask {
                a = self.xreplace1(&a, o, n);
            }
            let d = self.dummy(Some(&format!("a{k}")), &[(Fact::Real, true)], None)?;
            mask.push((a, d));
        }
        let mut f = f.clone();
        for (o, n) in mask.iter_mut() {
            f = self.xreplace1(&f, o, n);
            std::mem::swap(o, n);
        }
        mask.reverse();
        Ok((f, mask))
    }
    fn solveset_inner(&self, f0: &Expr, symbol: &Expr, domain: &Expr, check: bool) -> Result<Expr> {
        crate::recursion::nested_n(10, || self.solveset_level(f0, symbol, domain, check))?
    }
    fn solveset_level(&self, f0: &Expr, symbol: &Expr, domain: &Expr, check: bool) -> Result<Expr> {
        if crate::set_node::is_true(f0) {
            return Ok(domain.clone());
        }
        // A scalar infinite summand cannot become a finite zero. At a
        // vanishing multiplier it is undefined, not zero. Inverting first
        // can instead invent a formal root with an infinite coefficient.
        if !f0.has_accum()
            && !f0.needs_host()
            && crate::assume::ask(f0, Fact::Commutative) == Some(true)
            && has_nonfinite_addend(f0)
            && self.set_is_subset(domain, &self.complexes())? == Some(true)
        {
            return Ok(self.empty_set());
        }
        if let Some(roots) = crate::power_products::roots(self, f0, symbol, domain)? {
            return self.finite_set(roots, true);
        }
        if let Some(result) = transolve::solve_power_fibers(self, f0, symbol, domain)? {
            return Ok(result);
        }
        let mut f = f0.clone();
        if is_mul(f0) {
            let (coeff, rest) = self.indep_mul(f0, symbol);
            if has(&rest, symbol) && self.is_complexes(domain) {
                for factor in self.make_mul_args(&coeff) {
                    if !is_add(&factor) || crate::assume::ask(&factor, Fact::Zero).is_some() {
                        continue;
                    }
                    for parameter in self.free_symbols(&factor) {
                        if !matches!(parameter.node(), Node::Symbol(s) if s.given() == [(Fact::Real, true)])
                        {
                            continue;
                        }
                        if let Some(parts) =
                            self.linear_coeffs(&factor, std::slice::from_ref(&parameter))
                            && matches!(parts[0].node(), Node::Pow([base, power])
                                if is_symbol(base) && *power == self.int(2))
                            && self.free_symbols(&parts[1]).is_empty()
                            && crate::assume::ask(&parts[1], Fact::Real) == Some(true)
                        {
                            // The square can be one and the real parameter can
                            // cancel the constant. Dropping this factor loses
                            // every solution on that fiber. Keep the original
                            // predicate, including its domain exclusions.
                            let eq = self.relational(Compound::Equality, f0, &self.zero())?;
                            return self.condition_set(symbol, &eq, domain);
                        }
                    }
                }
            }
            // A number that is zero in another form is no factor to drop.
            match hidden_zero(self, &coeff)? {
                Some(false) => {}
                Some(true) if entire_expr(&rest) => return Ok(domain.clone()),
                _ => {
                    let eq = self.relational(Compound::Equality, f0, &self.zero())?;
                    return self.condition_set(symbol, &eq, domain);
                }
            }
            f = rest;
            if is_infinite_special(&coeff) {
                f = self.together_(f0);
            }
        } else if is_add(f0) {
            let (a, h) = self.indep_add(f0, symbol);
            let (m, h) = self.indep_mul(&h, symbol);
            if !(m.is_zero() || is_infinite_special(&m)) {
                // `a/m + h` with Python's operators (bounds absorb `h`)
                f = self.py_add(&self.py_div(&a, &m)?, &h)?;
            }
        }
        let solver = |e: &Expr| self.solveset_inner(e, symbol, domain, false);
        let mut result = self.empty_set();
        // `f.expand().is_zero` (a Float zero too)
        let expanded = self.expand(&f)?;
        if let Some(e) = crate::build::take_deferred_error() {
            return Err(e);
        }
        if crate::assume::ask(&expanded, crate::assume::Fact::Zero) == Some(true) {
            return Ok(domain.clone());
        }
        if !has(&f, symbol) {
            return match hidden_zero(self, &f)? {
                Some(false) => Ok(self.empty_set()),
                Some(true) => Ok(domain.clone()),
                None => {
                    let eq = self.relational(Compound::Equality, f0, &self.zero())?;
                    self.condition_set(symbol, &eq, domain)
                }
            };
        }
        let mul_finite = is_mul(&f) && {
            let mut all = true;
            for m in f.args() {
                if self.is_finite_with_finite_vars(m, domain)? != Some(true) {
                    all = false;
                    break;
                }
            }
            all
        };
        if mul_finite {
            let mut parts = vec![];
            for m in crate::order::sympy_args(&f) {
                parts.push(solver(&m)?);
            }
            result = self.set_union(parts, true)?;
        } else if let Ok(Some(roots)) = self.solveset_finite_product_roots(&f, symbol, domain) {
            // Unsupported speculative factor solves/validations must retain
            // the original unsplit solver path rather than add a new error.
            result = roots;
        } else if is_function_class_equation(self, FuncClass::Trig, &f, symbol)
            || is_function_class_equation(self, FuncClass::Hyp, &f, symbol)
        {
            result = self.solve_trig(&f, symbol, domain)?;
        } else if is_func(&f, Func::Arg) {
            let a = &f.args()[0];
            let re = self.func(Func::Re, std::slice::from_ref(a))?;
            let im = self.func(Func::Im, std::slice::from_ref(a))?;
            let gt = self.relational(Compound::StrictGreaterThan, &re, &self.zero())?;
            let s1 = self.solveset_inner(&gt, symbol, domain, false)?;
            let s2 = self.solveset_inner(&im, symbol, domain, false)?;
            result = self.intersect2(&s1, &s2)?;
        } else if is_func(&f, Func::Piecewise) {
            let pairs = self.piecewise_as_expr_set_pairs(&f, Some(domain))?;
            for (expr, in_set) in pairs {
                let in_set = if matches!(in_set.node(), Node::Compound(k, _) if k.is_relational()) {
                    self.as_set(&in_set)?
                } else {
                    in_set
                };
                let solns = self.solveset_inner(&expr, symbol, &in_set, false)?;
                result = self.union2(&result, &solns)?;
            }
        } else if is_kind(&f, Compound::Equality) {
            let a = f.args();
            let e = self.add_unevaluated(vec![a[0].clone(), self.neg(&a[1])?])?;
            result = solver(&e)?;
        } else if matches!(f.node(), Node::Compound(k, _) if k.is_relational()) {
            return match self.solve_univariate_inequality_full(&f, symbol, false, domain, false) {
                Ok(r) => Ok(r),
                Err(Error::NotImplemented(_)) => self.condition_set(symbol, &f, domain),
                Err(e) => Err(e),
            };
        } else if self.is_modular(&f, symbol) {
            result = self.solve_modular(&f, symbol, domain)?;
        } else {
            let zero = self.zero();
            let (lhs, rhs_s) = self.invert_dom(&f, &zero, symbol, domain)?;
            if lhs == *symbol {
                result = if is_finiteset(&rhs_s) {
                    let mut v = vec![];
                    for i in self.elements(&rhs_s).to_vec() {
                        let (c, p) = self.as_content_primitive(&self.signsimp(&i, true), true);
                        v.push(self.mul([c, p])?);
                    }
                    self.finite_set(v, true)?
                } else {
                    rhs_s
                };
            } else if is_finiteset(&rhs_s) {
                for rhs in self.elements(&rhs_s).to_vec() {
                    let equation = self.sub(&lhs, &rhs)?;
                    let r = if equation == f {
                        self.solveset_unsolved_form(&f, &equation, symbol, domain)?
                    } else {
                        solver(&equation)?
                    };
                    result = self.union2(&result, &r)?;
                }
            } else if let Some((condition, targets)) = guarded_targets(&rhs_s) {
                // The parameters must meet `condition`; then `lhs` takes one
                // of the values `targets`.
                let mut parts = vec![];
                for rhs in self.elements(&targets).to_vec() {
                    parts.push(solver(&self.sub(&lhs, &rhs)?)?);
                }
                let solutions = self.set_union(parts, true)?;
                result = self.condition_set(symbol, &condition, &solutions)?;
            } else if set_kind(&rhs_s) != Some(Compound::EmptySet) {
                let eq = self.relational(Compound::Equality, &f, &zero)?;
                result = self.condition_set(symbol, &eq, domain)?;
            }
        }
        if set_kind(&result) == Some(Compound::ConditionSet) && crate::build::logic::is_expr(&f) {
            let (num, den) = self.as_numer_denom(&f);
            if has(&den, symbol) {
                let r = self.solveset_inner(&num, symbol, domain, false)?;
                if set_kind(&r) != Some(Compound::ConditionSet) {
                    let sing = self.solveset_inner(&den, symbol, domain, false)?;
                    result = self.set_complement(&r, &sing, true)?;
                }
            }
        }
        if check {
            if set_kind(&result) == Some(Compound::ConditionSet) {
                return Ok(result);
            }
            let fx = if crate::build::logic::is_expr(f0) {
                let fx = self.indep_add(f0, symbol).1;
                self.indep_mul(&fx, symbol).1
            } else {
                f0.clone()
            };
            if is_finiteset(&result) {
                let mut keep = vec![];
                for s in self.elements(&result).to_vec() {
                    if self.is_rootof(&s) || self.domain_check(&fx, symbol, &s)? {
                        keep.push(s);
                    }
                }
                result = self.finite_set(keep, true)?;
            }
        }
        if self.is_complexes(domain)
            && is_add(f0)
            && set_kind(&result) == Some(Compound::Complement)
        {
            let (offset, varying) = self.indep_add(f0, symbol);
            if let Node::Pow(power) = varying.node()
                && power[0] == *symbol
                && matches!(
                    power[1].as_number(),
                    Some(crate::number::Number::Integer(_))
                )
                && crate::assume::ask(&power[1], Fact::Negative) == Some(true)
                && !self.free_symbols(&offset).is_empty()
                && crate::assume::ask(&offset, Fact::Zero).is_none()
            {
                // Inverting x**(-n) divides by the offset. At offset=0
                // there are no finite roots, not a set containing zoo/nan.
                let nonzero = self.relational(Compound::Unequality, &offset, &self.zero())?;
                return self.condition_set(symbol, &nonzero, &result);
            }
        }
        Ok(result)
    }
    fn solveset_finite_product_roots(
        &self,
        f: &Expr,
        symbol: &Expr,
        domain: &Expr,
    ) -> Result<Option<Expr>> {
        if !is_mul(f)
            || crate::assume::ask(f, Fact::Commutative) != Some(true)
            || super::util::has_where(f, |e| {
                is_infinite_special(e) || matches!(e.node(), Node::Special(Special::NaN))
            })
        {
            return Ok(None);
        }
        let mut candidates = vec![];
        for factor in crate::order::sympy_args(f) {
            let roots = self.solveset_inner(&factor, symbol, domain, false)?;
            if set_kind(&roots) == Some(Compound::EmptySet) {
                continue;
            }
            if !is_finiteset(&roots) {
                return Ok(None);
            }
            candidates.extend(self.elements(&roots).iter().cloned());
        }
        let mut keep = vec![];
        for candidate in candidates {
            let in_domain = self.set_contains(domain, &candidate)?;
            if crate::set_node::is_false(&in_domain) || !self.domain_check(f, symbol, &candidate)? {
                continue;
            }
            if !crate::set_node::is_true(&in_domain) {
                return Ok(None);
            }
            for factor in f.args() {
                let value = self.subs(factor, symbol, &candidate)?;
                if crate::assume::facts(&value).finite() != Some(true) {
                    // Unknown pole membership must retain the unsplit path's
                    // conditions, not silently admit a conditional candidate.
                    return Ok(None);
                }
            }
            keep.push(candidate);
        }
        Ok(Some(self.finite_set(keep, true)?))
    }
    fn solveset_unsolved_form(
        &self,
        f: &Expr,
        equation: &Expr,
        symbol: &Expr,
        domain: &Expr,
    ) -> Result<Expr> {
        let u = self.unrad(f, std::slice::from_ref(symbol))?;
        if let Some(u) = u {
            return self.solve_radical(equation, &u, symbol, domain);
        }
        if super::util::has_where(equation, |e| is_func(e, Func::Abs)) {
            return self.solve_abs(f, symbol, domain);
        }
        let rr = self.solve_as_rational(equation, symbol, domain)?;
        if set_kind(&rr) != Some(Compound::ConditionSet) {
            return Ok(rr);
        }
        let mut t = self.transolve(equation, symbol, domain)?;
        if set_kind(&t) == Some(Compound::ConditionSet) {
            let factored = self.factor(equation, &[])?;
            if is_mul(&factored) && *equation != factored {
                let (_, dep) = self.indep_mul(&factored, symbol);
                if !is_add(&dep) {
                    let mut parts = vec![];
                    for fac in self.make_mul_args(&factored) {
                        if has(&fac, symbol) {
                            parts.push(self.solveset_inner(&fac, symbol, domain, false)?);
                        }
                    }
                    t = self.set_union(parts, true)?;
                }
            }
        }
        Ok(t)
    }
    fn is_rootof(&self, e: &Expr) -> bool {
        bela_polytools::rootof::is_rootof(e)
    }
}

/// `(condition, targets)` of a `ConditionSet` of finitely many values whose
/// condition does not involve the values.
fn guarded_targets(set: &Expr) -> Option<(Expr, Expr)> {
    let [variable, condition, base] = set.args() else {
        return None;
    };
    (set_kind(set) == Some(Compound::ConditionSet)
        && is_finiteset(base)
        && !has(condition, variable))
    .then(|| (condition.clone(), base.clone()))
}

/// Whether the number `e`, which isn't written as zero, is zero; `None` if it
/// can't be told. An expression with parameters counts as not zero.
fn hidden_zero(c: &Context, e: &Expr) -> Result<Option<bool>> {
    if !crate::build::logic::is_expr(e)
        || !crate::assume::is_number(e)
        || crate::assume::ask(e, Fact::Zero).is_some()
        || crate::assume::ask(e, Fact::Finite) == Some(false)
        || crate::traverse::has_float(e)
    {
        return Ok(Some(false));
    }
    c.vanishes(e)
}

/// Whether a coefficient can be zero at some value of its parameters. A
/// negative power of a finite expression cannot.
fn may_vanish(c: &Context, coeff: &Expr) -> bool {
    let factors = match coeff.node() {
        Node::Mul(factors) => &factors[..],
        _ => std::slice::from_ref(coeff),
    };
    factors.iter().any(|factor| {
        let reciprocal = matches!(factor.node(), Node::Pow([_, e])
            if crate::assume::ask(e, Fact::Negative) == Some(true));
        !reciprocal
            && factor.as_number().is_none()
            && !is_infinite_special(factor)
            && crate::assume::ask(factor, Fact::Zero).is_none()
            && !matches!(hidden_zero(c, factor), Ok(Some(false)) if crate::assume::is_number(factor))
    })
}

/// Whether `e` is finite at every finite value of its symbols: sums and
/// products of numbers, symbols, nonnegative integer powers and
/// sin/cos/exp/sinh/cosh.
fn entire_expr(e: &Expr) -> bool {
    crate::traverse::post_order(std::slice::from_ref(e))
        .iter()
        .all(|part| match part.node() {
            Node::Number(_) | Node::Symbol(_) | Node::Add(_) | Node::Mul(_) => true,
            Node::Special(Special::Pi | Special::E | Special::ImaginaryUnit) => true,
            Node::Func(Func::Sin | Func::Cos | Func::Exp | Func::Sinh | Func::Cosh, _) => true,
            // `exp` held as a power of E; the exponent is checked by itself.
            Node::Pow([base, _]) if matches!(base.node(), Node::Special(Special::E)) => true,
            Node::Pow([_, exp]) => {
                matches!(exp.as_number(), Some(crate::number::Number::Integer(_)))
                    && crate::assume::ask(exp, Fact::Nonnegative) == Some(true)
            }
            _ => false,
        })
}
