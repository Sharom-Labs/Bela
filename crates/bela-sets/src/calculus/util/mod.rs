//! `sympy/calculus/util.py`: `continuous_domain`, `function_range`,
//! `not_empty_in`, `periodicity` and `lcim` ([`periodicity`]),
//! `is_convex`, `stationary_points`, `maximum` and `minimum`.
//!
//! Range computation reduces unary compositions to successive images before
//! solving for stationary points. Unresolved infinite critical-point sets
//! remain unsupported.
//!
//! Copyright (c) SymPy Development Team, BSD-3-Clause (ported code).
#[allow(unused_imports)]
use crate::prelude::*;

pub mod periodicity;

use crate::error::{Error, Result};
use crate::expr::{Compound, Expr, Node};
use crate::set_node::set_kind;

fn kind(e: &Expr) -> Option<Compound> {
    set_kind(e)
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait CalculusUtilContext {
    /// `function_range(f, symbol, domain)`.
    fn function_range(&self, f: &Expr, symbol: &Expr, domain: &Expr) -> Result<Expr>;
    /// `not_empty_in(finset_intersection, symbol)`: where the elements of
    /// the `FiniteSet` lie in the set it is intersected with.
    fn not_empty_in(&self, fi: &Expr, symb: &Expr) -> Result<Expr>;
    /// `is_convex(f, var, domain)` for one variable.
    fn is_convex(&self, f: &Expr, var: &Expr, domain: &Expr) -> Result<bool>;
    /// `stationary_points(f, symbol, domain)`.
    fn stationary_points(&self, f: &Expr, symbol: &Expr, domain: &Expr) -> Result<Expr>;
    /// `maximum(f, symbol, domain)` (`max`) or `minimum`.
    fn extremum(&self, f: &Expr, symbol: &Expr, domain: &Expr, max: bool) -> Result<Expr>;
}

impl CalculusUtilContext for crate::Context {
    fn function_range(&self, f: &Expr, symbol: &Expr, domain: &Expr) -> Result<Expr> {
        if kind(domain) == Some(Compound::EmptySet) {
            return Ok(self.empty_set());
        }
        // The image of a composition is the successive image of its domain.
        // Reduce inner functions first: solving the derivative of sin(exp(x))
        // directly otherwise leaves an infinite, non-iterable critical set.
        let unary_composition = match f.node() {
            Node::Func(_, args) | Node::Apply(_, args) => args.len() == 1 && args[0] != *symbol,
            Node::Pow([base, exponent]) => {
                matches!(base.node(), Node::Special(crate::expr::Special::E)) && exponent != symbol
            }
            _ => false,
        };
        if unary_composition {
            let decomposition = self.decompogen(f, symbol)?;
            if decomposition.len() > 1 {
                let mut image = domain.clone();
                for component in decomposition.iter().rev() {
                    image = self.function_range(component, symbol, &image)?;
                }
                return Ok(image);
            }
        }
        let period = self.periodicity(f, symbol, false)?;
        if period.as_ref().is_some_and(Expr::is_zero) {
            return self.finite_set(vec![self.expand_(f)], true);
        }
        let mut domain = domain.clone();
        if let Some(p) = &period {
            let infinite = |i: &Expr| -> Result<bool> {
                let w = self.sub_(&self.set_inf(i)?, &self.set_sup(i)?);
                Ok(crate::assume::ask(&w, crate::assume::Fact::Infinite) == Some(true))
            };
            let reset = match kind(&domain) {
                Some(Compound::Interval | Compound::Reals) => infinite(&domain)?,
                Some(Compound::Union) => {
                    let mut any = false;
                    for d in domain.args().to_vec() {
                        if matches!(kind(&d), Some(Compound::Interval | Compound::Reals))
                            && infinite(&d)?
                        {
                            any = true;
                        }
                    }
                    any
                }
                _ => false,
            };
            if reset {
                domain = self.interval(&self.zero(), p, false, false)?;
            }
        }
        let intervals = self.continuous_domain(f, symbol, &domain)?;
        let pieces: Vec<Expr> = match kind(&intervals) {
            Some(Compound::Interval | Compound::Reals | Compound::FiniteSet) => vec![intervals],
            Some(Compound::Union) => intervals.args().to_vec(),
            Some(Compound::EmptySet) => vec![],
            _ => {
                return Err(Error::NotImplemented(
                    "Unable to find range for the given domain.".into(),
                ));
            }
        };
        let mut range = self.empty_set();
        for piece in pieces {
            match kind(&piece) {
                Some(Compound::FiniteSet) => {
                    for s in self.elements(&piece).to_vec() {
                        if self.set_in(&domain, &s)? {
                            let v = self.finite_set(vec![self.subs_(f, symbol, &s)?], true)?;
                            range = self.union2(&range, &v)?;
                        }
                    }
                }
                Some(Compound::Interval | Compound::Reals) => {
                    let r = self.range_on_interval(f, symbol, &piece)?;
                    range = self.union2(&range, &r)?;
                }
                _ => {
                    return Err(Error::NotImplemented(
                        "Unable to find range for the given domain.".into(),
                    ));
                }
            }
        }
        Ok(range)
    }
    fn not_empty_in(&self, fi: &Expr, symb: &Expr) -> Result<Expr> {
        match kind(fi) {
            Some(Compound::EmptySet) => return Ok(self.empty_set()),
            Some(Compound::Union) => {
                let a = crate::order::sympy_args(fi);
                let rest = self.not_empty_in(&a[1], symb)?;
                return self.set_union(vec![rest, a[0].clone()], true);
            }
            _ => {}
        }
        let (finite, sets) = if kind(fi) == Some(Compound::FiniteSet) {
            (fi.clone(), self.reals())
        } else {
            let a = crate::order::sympy_args(fi);
            if a.len() < 2 {
                return Err(Error::InvalidArgument(format!(
                    "A FiniteSet must be given, not {}: {fi}",
                    crate::order::class_name(fi)
                )));
            }
            (a[1].clone(), a[0].clone())
        };
        if kind(&finite) != Some(Compound::FiniteSet) {
            return Err(Error::InvalidArgument(format!(
                "A FiniteSet must be given, not <class 'sympy.sets.sets.{}'>: {finite}",
                crate::order::class_name(&finite)
            )));
        }
        let elems = self.elements(&finite).to_vec();
        let over = |intrvl: &Expr| -> Result<Expr> {
            let mut parts = vec![];
            for e in &elems {
                parts.push(self.elm_domain(e, intrvl, symb)?);
            }
            self.set_union(parts, true)
        };
        match kind(&sets) {
            Some(Compound::Interval | Compound::Reals) => over(&sets),
            Some(Compound::Union) => {
                let mut dom = self.empty_set();
                for i in sets.args().to_vec() {
                    let d = over(&i)?;
                    dom = self.set_union(vec![dom, d], true)?;
                }
                Ok(dom)
            }
            _ => Err(Error::NotImplemented(
                "not_empty_in for this set (None)".into(),
            )),
        }
    }
    fn is_convex(&self, f: &Expr, var: &Expr, domain: &Expr) -> Result<bool> {
        let sings = self.singularities(f, var, &self.reals())?;
        for s in self.elements_of(&sings)? {
            if self.set_in(domain, &s)? {
                return Ok(false);
            }
        }
        let d2 = self.derivative_(f, vec![(var.clone(), self.int(2))], true)?;
        let cond = self.relational(Compound::StrictLessThan, &d2, &self.zero())?;
        let s = self.solve_univariate_inequality_full(&cond, var, false, domain, false)?;
        // `if solve_univariate_inequality(...)`: a nonempty set is true
        Ok(kind(&s) == Some(Compound::EmptySet))
    }
    fn stationary_points(&self, f: &Expr, symbol: &Expr, domain: &Expr) -> Result<Expr> {
        if kind(domain) == Some(Compound::EmptySet) {
            return Ok(self.empty_set());
        }
        let domain = self.continuous_domain(f, symbol, domain)?;
        let d = self.diff1(f, symbol)?;
        self.solveset_real_domain(&d, symbol, &domain)
    }
    fn extremum(&self, f: &Expr, symbol: &Expr, domain: &Expr, max: bool) -> Result<Expr> {
        if !matches!(symbol.node(), Node::Symbol(_)) {
            return Err(Error::InvalidArgument(format!(
                "{symbol} is not a valid symbol."
            )));
        }
        if kind(domain) == Some(Compound::EmptySet) {
            let which = if max { "Maximum" } else { "Minimum" };
            return Err(Error::InvalidArgument(format!(
                "{which} value not defined for empty domain."
            )));
        }
        let r = self.function_range(f, symbol, domain)?;
        if max {
            self.set_sup(&r)
        } else {
            self.set_inf(&r)
        }
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait CalculusUtilContextInternal {
    /// The range of `f` on one interval of continuity.
    fn range_on_interval(&self, f: &Expr, symbol: &Expr, interval: &Expr) -> Result<Expr>;
    /// `not_empty_in`'s `elm_domain(expr, intrvl)`.
    fn elm_domain(&self, expr: &Expr, intrvl: &Expr, symb: &Expr) -> Result<Expr>;
    /// The elements of a finite set (or of the empty set).
    fn elements_of(&self, s: &Expr) -> Result<Vec<Expr>>;
}

impl CalculusUtilContextInternal for crate::Context {
    fn range_on_interval(&self, f: &Expr, symbol: &Expr, interval: &Expr) -> Result<Expr> {
        let (inf, sup) = (self.set_inf(interval)?, self.set_sup(interval)?);
        let (lo_open, ro_open) = match kind(interval) {
            Some(Compound::Reals) => (true, true),
            _ => (
                interval.args()[2] == self.boolean(true),
                interval.args()[3] == self.boolean(true),
            ),
        };
        let mut vals = self.empty_set();
        let mut critical = self.empty_set();
        for (is_open, point, dir) in [(lo_open, &inf, "+"), (ro_open, &sup, "-")] {
            if is_open {
                let l = self.limit(f, symbol, point, dir)?;
                critical = self.union2(&critical, &self.finite_set(vec![l], true)?)?;
                vals = self.union2(&vals, &critical)?;
            } else {
                let v = self.subs_(f, symbol, point)?;
                vals = self.union2(&vals, &self.finite_set(vec![v], true)?)?;
            }
        }
        // On this interval of continuity, opposite infinite endpoint limits
        // already prove surjectivity onto the reals by the intermediate value
        // theorem. Stationary points cannot enlarge that image, and solving
        // for them may otherwise leave an infinite or undecidable set.
        if crate::set_node::is_neg_oo(&self.set_inf(&vals)?)
            && crate::set_node::is_oo(&self.set_sup(&vals)?)
        {
            return Ok(self.reals());
        }
        let d = self.diff1(f, symbol)?;
        let points = self.solveset_real_domain(&d, symbol, interval)?;
        // `iterable(critical_points)`: the set classes without `__iter__`.
        if matches!(
            kind(&points),
            Some(
                Compound::Interval
                    | Compound::Reals
                    | Compound::ConditionSet
                    | Compound::CartesianComplexRegion
                    | Compound::PolarComplexRegion
                    | Compound::UniversalSet
                    | Compound::Complexes
            )
        ) {
            return Err(Error::NotImplemented(format!(
                "Unable to find critical points for {f}"
            )));
        }
        if kind(&points) == Some(Compound::ImageSet) {
            return Err(Error::NotImplemented(format!(
                "Infinite number of critical points for {f}"
            )));
        }
        // `for critical_point in critical_points`, in SymPy's iteration
        // order (an Intersection with an undecidable member: TypeError).
        for p in self.set_elements(&points)? {
            let v = self.subs_(f, symbol, &p)?;
            vals = self.union2(&vals, &self.finite_set(vec![v], true)?)?;
        }
        let (vinf, vsup) = (self.set_inf(&vals)?, self.set_sup(&vals)?);
        let (mut left_open, mut right_open) = (false, false);
        if kind(&critical) != Some(Compound::EmptySet) {
            left_open = self.set_inf(&critical)? == vinf;
            right_open = self.set_sup(&critical)? == vsup;
        }
        self.interval(&vinf, &vsup, left_open, right_open)
    }
    fn elm_domain(&self, expr: &Expr, intrvl: &Expr, symb: &Expr) -> Result<Expr> {
        use Compound::{
            GreaterThan as Ge, LessThan as Le, StrictGreaterThan as Gt, StrictLessThan as Lt,
        };
        let reals = self.reals();
        let (start, end) = (self.set_inf(intrvl)?, self.set_sup(intrvl)?);
        let (lo_open, ro_open) = match kind(intrvl) {
            Some(Compound::Reals) => (true, true),
            _ => (
                intrvl.args()[2] == self.boolean(true),
                intrvl.args()[3] == self.boolean(true),
            ),
        };
        let den = self.as_numer_denom(expr).1;
        let sings = self.solveset_real_domain(&den, symb, &reals)?;
        let solve = |k: Compound, b: &Expr| -> Result<Expr> {
            let r = self.relational(k, expr, b)?;
            self.solveset_real_domain(&r, symb, &reals)
        };
        let d1 = if ro_open {
            if crate::set_node::is_oo(&end) {
                reals.clone()
            } else {
                solve(Lt, &end)?
            }
        } else {
            solve(Le, &end)?
        };
        let d2 = if lo_open {
            if crate::set_node::is_neg_oo(&start) {
                reals.clone()
            } else {
                solve(Gt, &start)?
            }
        } else {
            solve(Ge, &start)?
        };
        let with_sing = self.set_intersection(vec![d1, d2], true)?;
        self.set_complement(&with_sing, &sings, true)
    }
    fn elements_of(&self, s: &Expr) -> Result<Vec<Expr>> {
        match kind(s) {
            Some(Compound::EmptySet) => Ok(vec![]),
            Some(Compound::FiniteSet) => Ok(self.elements(s).to_vec()),
            _ => Err(Error::Unsupported(format!("iterating over {s}"))),
        }
    }
}
