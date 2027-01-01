use super::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait InequalitiesUnivariateContext {
    /// `_pt(start, end)`: a point between two critical points.
    fn ineq_pt(&self, start: &Expr, end: &Expr) -> Result<Expr>;
    /// `solve_univariate_inequality(expr, gv, relational, domain,
    /// continuous)`.
    fn sets_solve_univariate_inequality_full(
        &self,
        expr: &Expr,
        gv: &Expr,
        relational: bool,
        domain: &Expr,
        continuous: bool,
    ) -> Result<Expr>;
}

/// `set`, a bounded interval without the points of a periodic family, with only
/// those points taken out that are in the interval.
pub fn without_outer_points(c: &crate::Context, set: Expr) -> Result<Expr> {
    if set_kind(&set) != Some(Compound::Complement) {
        return Ok(set);
    }
    let (from, points) = (&set.args()[0], &set.args()[1]);
    if set_kind(points) == Some(Compound::FiniteSet) || !c.is_bounded_interval(from)? {
        return Ok(set);
    }
    let inner = c.intersect2(from, points)?;
    match set_kind(&inner) {
        Some(Compound::EmptySet | Compound::FiniteSet) => c.set_complement(from, &inner, true),
        _ => Ok(set),
    }
}

impl InequalitiesUnivariateContext for crate::Context {
    fn ineq_pt(&self, start: &Expr, end: &Expr) -> Result<Expr> {
        crate::install();
        let inf = |e: &Expr| facts(e).infinite() == Some(true);
        let half = self.rational(1, 2)?;
        if !inf(start) && !inf(end) {
            return self.mul([self.add([start.clone(), end.clone()])?, half]);
        }
        if inf(start) && inf(end) {
            return Ok(self.zero());
        }
        if (inf(start) && facts(start).extended_positive().is_none())
            || (inf(end) && facts(end).extended_positive().is_none())
        {
            return Err(Error::InvalidArgument(
                "cannot proceed with unsigned infinite values".into(),
            ));
        }
        let (mut s, mut e) = (start.clone(), end.clone());
        if (inf(&e) && facts(&e).extended_negative() == Some(true))
            || (inf(&s) && facts(&s).extended_positive() == Some(true))
        {
            std::mem::swap(&mut s, &mut e);
        }
        if inf(&e) {
            let fs = facts(&s);
            return if fs.extended_positive() == Some(true) {
                self.mul([s, self.int(2)])
            } else if fs.extended_negative() == Some(true) {
                self.mul([s, half])
            } else {
                self.add([s, self.one()])
            };
        }
        // start is infinite
        let fe = facts(&e);
        if fe.extended_positive() == Some(true) {
            self.mul([e, half])
        } else if fe.extended_negative() == Some(true) {
            self.mul([e, self.int(2)])
        } else {
            self.sub(&e, &self.one())
        }
    }
    fn sets_solve_univariate_inequality_full(
        &self,
        expr: &Expr,
        gv: &Expr,
        relational: bool,
        domain: &Expr,
        continuous: bool,
    ) -> Result<Expr> {
        let reals = self.reals();
        if self.set_is_subset(domain, &reals)? == Some(false) {
            return Err(Error::NotImplemented(filldedent(
                "Inequalities in the complex domain are not supported. Try the real domain by setting domain=S.Reals",
            )));
        }
        // A periodic inequality on a bounded interval is solved on that
        // interval: solving over the reals first would cut the answer to one
        // period, which a bounded domain need not lie in.
        let bounded_periodic = set_kind(domain) == Some(Compound::Interval)
            && facts(&self.set_inf(domain)?).finite() == Some(true)
            && facts(&self.set_sup(domain)?).finite() == Some(true)
            && match rel_parts(expr) {
                Some((_, l, r)) => matches!(
                    self.periodicity(&self.py_sub(&l, &r)?, gv, false)?,
                    Some(p) if !p.is_zero()
                ),
                None => false,
            };
        if set_kind(domain) != Some(Compound::Reals) && !bounded_periodic {
            let rv = self.solve_univariate_inequality_full(expr, gv, false, &reals, continuous)?;
            let rv = without_outer_points(self, self.intersect2(&rv, domain)?)?;
            return if relational {
                self.set_as_relational(&rv, gv)
            } else {
                Ok(rv)
            };
        }
        let gen0 = gv.clone();
        let fg = facts(gv);
        let poles = rel_parts(expr).map_or_else(Vec::new, |(_, l, r)| {
            self.strict_rational_poles(&[l, r], gv)
        });
        // All of them, for a relation of which nothing is left.
        let all_poles = || match rel_parts(expr) {
            Some((_, l, r)) => poles_of(self, &[l, r], gv),
            None => Ok(vec![]),
        };
        let finish = |rv: Expr| -> Result<Expr> {
            let rv = without_outer_points(self, rv)?;
            if relational
                && set_kind(&rv) == Some(Compound::Complement)
                && set_kind(&rv.args()[1]) != Some(Compound::FiniteSet)
            {
                self.contains_new(&gen0, &rv, false)
            } else if relational {
                self.set_as_relational(&rv, &gen0)
            } else {
                Ok(rv)
            }
        };
        if fg.extended_real() == Some(false) {
            return finish(self.empty_set());
        }
        let (gv, expr) = if fg.extended_real().is_none() {
            let d = self.dummy(Some("gen"), &[(Fact::ExtendedReal, true)], None)?;
            let mut map = ExprMap::default();
            map.insert(gen0.clone(), d.clone());
            let e = match self.xreplace_r(expr, &map) {
                Err(Error::Type(_) | Error::RelationalTruth(_)) => {
                    return Err(Error::Type(filldedent(
                        "When gen is real, the relational has a complex part which leads to an invalid comparison like I < 0.",
                    )));
                }
                r => r?,
            };
            (d, e)
        } else {
            (gen0.clone(), expr.clone())
        };
        let exclude = |mut rv: Expr, lost: &[Expr]| -> Result<Expr> {
            for pole in lost {
                let roots = self.solveset_real(pole, &gen0)?;
                rv = self.set_complement(&rv, &roots, true)?;
            }
            Ok(rv)
        };
        if is_true(&expr) {
            return finish(exclude(domain.clone(), &all_poles()?)?);
        }
        if is_false(&expr) {
            return finish(self.empty_set());
        }
        let Some((k, lhs, rhs)) = rel_parts(&expr) else {
            return Err(Error::Attribute(format!(
                "'{}' object has no attribute 'lhs'",
                crate::order::class_name(&expr)
            )));
        };
        let retained = if poles.is_empty() {
            vec![]
        } else {
            self.strict_rational_poles(&[lhs.clone(), rhs.clone()], &gv)
        };
        let lost: Vec<_> = poles
            .iter()
            .filter(|pole| {
                !retained.contains(&if gv == gen0 {
                    (*pole).clone()
                } else {
                    self.xreplace1(pole, &gen0, &gv)
                })
            })
            .cloned()
            .collect();
        let e = self.py_sub(&lhs, &rhs)?;
        let mut domain = domain.clone();
        let mut full_period = None;
        match self.periodicity(&e, &gv, false)? {
            Some(p) if p.is_zero() => {
                let e2 = self.expand_mul_deep(&e);
                let c = self.relational(k, &e2, &self.zero())?;
                if is_true(&c) {
                    return finish(exclude(domain, &all_poles()?)?);
                }
                if is_false(&c) {
                    return finish(self.empty_set());
                }
            }
            Some(period) => {
                let frange = self.function_range(&e, &gv, &domain)?;
                let truth = |v: &Expr| -> Result<bool> {
                    let r = self.relational(k, v, &self.zero())?;
                    if is_true(&r) {
                        Ok(true)
                    } else if is_false(&r) {
                        Ok(false)
                    } else {
                        Err(Error::Type(
                            "cannot determine truth value of Relational".into(),
                        ))
                    }
                };
                use Compound::{
                    GreaterThan as Ge, LessThan as Le, StrictGreaterThan as Gt,
                    StrictLessThan as Lt,
                };
                let (inf, sup) = (self.set_inf(&frange)?, self.set_sup(&frange)?);
                // The range is that of the points where there is a value: a pole
                // solves no inequality.
                let everywhere = || -> Result<Expr> {
                    let poles = !self.denoms(&expr, &gv).is_empty()
                        || crate::traverse::has_where(&e, |n| {
                            matches!(
                                n.node(),
                                Node::Func(Func::Tan | Func::Cot | Func::Sec | Func::Csc, _)
                            )
                        });
                    if !poles {
                        return finish(domain.clone());
                    }
                    let mut defined = self.continuous_domain(&e, &gv, &domain)?;
                    if gv != gen0 {
                        defined = self.subs(&defined, &gv, &gen0)?;
                    }
                    finish(defined)
                };
                match k {
                    Lt | Le => {
                        if truth(&sup)? {
                            return everywhere();
                        } else if !truth(&inf)? {
                            return finish(self.empty_set());
                        }
                    }
                    Gt | Ge => {
                        if truth(&inf)? {
                            return everywhere();
                        } else if !truth(&sup)? {
                            return finish(self.empty_set());
                        }
                    }
                    _ => {}
                }
                let w = self.sub(&self.set_sup(&domain)?, &self.set_inf(&domain)?)?;
                if matches!(w.node(), Node::Special(Special::Infinity)) {
                    let iv = self.interval(&self.zero(), &period, false, true)?;
                    domain = self.intersect2(&iv, &domain)?;
                    full_period = Some(period.clone());
                }
            }
            None => {}
        }
        let rv = self.sui_solve(&expr, k, &e, &gv, &gen0, &domain, continuous)?;
        let rv = exclude(rv, &lost)?;
        let Some(period) = full_period else {
            return finish(rv);
        };
        // Solved on one period [0, period); the solution set over the reals
        // is its union of translates by every multiple of the period, never
        // the one-period piece alone.
        if set_kind(&rv) == Some(Compound::EmptySet) {
            return finish(rv);
        }
        let t = self.dummy(Some("t"), &[(Fact::Real, true)], None)?;
        let n = self.dummy(Some("n"), &[(Fact::Integer, true)], None)?;
        let body = self.add([t.clone(), self.mul([n.clone(), period])?])?;
        let sig = self.tuple_(vec![self.tuple_(vec![t, n])]);
        let lam = self.lambda_new(&sig, &body)?;
        let base = self.product_set(vec![rv, self.set_singleton(Compound::Integers)])?;
        let full = self.imageset_new(&lam, vec![base])?;
        if relational {
            self.contains_new(&gen0, &full, false)
        } else {
            Ok(full)
        }
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait InequalitiesUnivariateContextInternal {
    /// `_nsort(roots, separated=True)[0]`: the real ones, sorted.
    fn nsort_reals(&self, roots: &[Expr]) -> Result<Vec<Expr>>;
    /// The solving part of `solve_univariate_inequality`.
    #[allow(clippy::too_many_arguments)]
    fn sui_solve(
        &self,
        expr: &Expr,
        k: Compound,
        e: &Expr,
        gv: &Expr,
        gen0: &Expr,
        domain0: &Expr,
        continuous: bool,
    ) -> Result<Expr>;
}

impl InequalitiesUnivariateContextInternal for crate::Context {
    fn nsort_reals(&self, roots: &[Expr]) -> Result<Vec<Expr>> {
        let mut reals = vec![];
        for r in roots {
            let (_, im) = self.as_real_imag_pub(r)?;
            if im.is_zero() {
                reals.push(r.clone());
                continue;
            }
            let v = self
                .evalf(&im, 15, &EvalfOptions::default())
                .ok()
                .and_then(|v| v.as_number().map(|n| n.to_f64()));
            match v {
                Some(v) if v.abs() > 1e-10 => {}
                _ => {
                    return Err(Error::Unsupported(
                        "sorting roots with a numerically zero imaginary part".into(),
                    ));
                }
            }
        }
        self.sort_numbers(&mut reals)
            .map_err(|_| Error::NotImplemented("sorting of these roots is not supported".into()))?;
        Ok(reals)
    }
    #[allow(clippy::too_many_arguments)]
    fn sui_solve(
        &self,
        expr: &Expr,
        k: Compound,
        e: &Expr,
        gv: &Expr,
        gen0: &Expr,
        domain0: &Expr,
        continuous: bool,
    ) -> Result<Expr> {
        let cannot = || -> Result<Error> {
            let x = self.symbol("x");
            let shown = self.subs(expr, gv, &x)?;
            Ok(Error::NotImplemented(filldedent(&format!(
                "The inequality, {shown}, cannot be solved using solve_univariate_inequality."
            ))))
        };
        let (n, _) = self.as_numer_denom(e);
        if !self.free_symbols(&n).contains(gv) && self.free_symbols(e).len() > 1 {
            return Err(cannot()?);
        }
        let solns = match crate::ext::solve::solvify_full(self, e, gv, domain0) {
            Err(Error::NotImplemented(_)) | Err(Error::InvalidArgument(_)) | Ok(None) => {
                return Err(cannot()?);
            }
            r => r?.unwrap_or_default(),
        };
        let expanded_e = self.expand_mul_deep(e);
        let valid = |x: &Expr| -> Result<bool> {
            let v = self.subs(&expanded_e, gv, &self.expand_mul_deep(x))?;
            let r = match self.relational(k, &v, &self.zero()) {
                Ok(r) => r,
                Err(Error::Type(_) | Error::RelationalTruth(_)) => return Ok(false),
                Err(e) => return Err(e),
            };
            if is_true(&r) {
                return Ok(true);
            }
            if is_false(&r) {
                return Ok(false);
            }
            if facts(&v).extended_real() == Some(false) {
                return Ok(false);
            }
            let vn = self
                .evalf(&v, 2, &EvalfOptions::default())
                .map_err(|_| Error::Unsupported("evalf in valid()".into()))?;
            if crate::build::compare::is_comparable(&vn) {
                let r2 = self.relational(k, &vn, &self.zero())?;
                if is_true(&r2) {
                    return Ok(true);
                }
                if is_false(&r2) {
                    return Ok(false);
                }
                return Err(Error::Type(
                    "cannot determine truth value of Relational".into(),
                ));
            }
            Err(Error::NotImplemented(format!(
                "relationship did not evaluate: {r}"
            )))
        };
        let mut singularities: Vec<Expr> = vec![];
        for d in self.denoms(expr, gv) {
            match crate::ext::solve::solvify_full(self, &d, gv, domain0)? {
                Some(v) => singularities.extend(v),
                None => {
                    return Err(Error::Type("'NoneType' object is not iterable".into()));
                }
            }
        }
        let domain = if continuous {
            domain0.clone()
        } else {
            self.continuous_domain(&expanded_e, gv, domain0)?
        };
        let include_x = matches!(
            k,
            Compound::Equality | Compound::LessThan | Compound::GreaterThan
        );
        let dinf = self.set_inf(&domain)?;
        let dsup = self.set_sup(&domain)?;
        let boundary = self.set_boundary(&domain)?;
        let ends = self.finite_set(vec![dinf.clone(), dsup.clone()], true)?;
        let disc = self.set_complement(&boundary, &ends, true)?;
        // `set(domain.boundary - FiniteSet(inf, sup))` iterates the set.
        let mut discontinuities = self.set_elements(&disc)?;
        let mut cands = solns.clone();
        cands.extend(singularities.iter().cloned());
        cands.extend(discontinuities.iter().cloned());
        let cfs = self.finite_set(cands, true)?;
        let inf_in = self.set_in(&domain, &dinf)?;
        let sup_in = self.set_in(&domain, &dsup)?;
        let span = self.interval(&dinf, &dsup, !inf_in, !sup_in)?;
        let cp = self.intersect2(&cfs, &span)?;
        // `all(r.is_number for r in critical_points)` iterates the set
        // (an Intersection with an undecidable member raises TypeError).
        let critical: Vec<Expr> = self.set_elements(&cp)?;
        let sorting = || Error::NotImplemented("sorting of these roots is not supported".into());
        let reals_pts: Vec<Expr> = if critical.iter().all(crate::assume::is_number) {
            self.nsort_reals(&critical)?
        } else {
            let mut t = vec![];
            for r in &critical {
                match facts(r).extended_real() {
                    None => return Err(sorting()),
                    Some(true) => t.push(r.clone()),
                    Some(false) => {}
                }
            }
            if t.len() > 1 {
                self.sort_numbers(&mut t).map_err(|_| sorting())?;
            }
            t
        };
        // imaginary coefficients
        let mut make_real = self.reals();
        let coeff_i = self.expr_coeff(&expanded_e, &self.imaginary_unit());
        let mut check = true;
        if !coeff_i.is_zero() {
            let mut im_sol = self.empty_set();
            let a = self.solveset_real(&coeff_i, gv)?;
            if is_interval(&a) {
                return Err(Error::Unsupported(
                    "imaginary parts that vanish on an interval".into(),
                ));
            }
            match set_kind(&a) {
                Some(Compound::EmptySet) => {}
                Some(Compound::FiniteSet) => {
                    for z in self.elements(&a).to_vec() {
                        if !singularities.contains(&z)
                            && valid(&z)?
                            && facts(&z).extended_real() == Some(true)
                        {
                            let fz = self.finite_set(vec![z.clone()], true)?;
                            im_sol = self.union2(&im_sol, &fz)?;
                        }
                    }
                }
                _ => {
                    // iterating a ConditionSet: TypeError
                    im_sol = self.reals();
                    check = false;
                }
            }
            if set_kind(&im_sol) == Some(Compound::EmptySet) {
                let shown = self.subs(expr, gv, gen0)?;
                return Err(Error::InvalidArgument(filldedent(&format!(
                    "{shown} contains imaginary parts which cannot be made 0 for any value of {gen0} satisfying the inequality, leading to relations like I < 0."
                ))));
            }
            make_real = self.intersect2(&make_real, &im_sol)?;
        }
        let mut sol_sets = vec![self.empty_set()];
        let mut start = dinf.clone();
        let finite = |e: &Expr| facts(e).finite() == Some(true);
        if self.set_in(&domain, &start)? && valid(&start)? && finite(&start) {
            sol_sets.push(self.finite_set(vec![start.clone()], true)?);
        }
        for x in &reals_pts {
            let end = x.clone();
            if valid(&self.ineq_pt(&start, &end)?)? {
                sol_sets.push(self.interval(&start, &end, true, true)?);
            }
            if let Some(i) = singularities.iter().position(|s| s == x) {
                singularities.remove(i);
            } else {
                let ok = if let Some(i) = discontinuities.iter().position(|s| s == x) {
                    discontinuities.remove(i);
                    valid(x)?
                } else {
                    include_x
                };
                if ok {
                    sol_sets.push(self.finite_set(vec![x.clone()], true)?);
                }
            }
            start = end;
        }
        let end = dsup.clone();
        if self.set_in(&domain, &end)? && valid(&end)? && finite(&end) {
            sol_sets.push(self.finite_set(vec![end.clone()], true)?);
        }
        if valid(&self.ineq_pt(&start, &end)?)? {
            sol_sets.push(self.interval(&start, &end, true, true)?);
        }
        // Outside the domain a root is imaginary. It still has a real value where
        // its radicand is 0, and a term with it where another factor is 0.
        let radicands = crate::traverse::atoms_where(&expanded_e, |n| {
            matches!(n.node(), Node::Pow([b, p])
                if crate::traverse::has(b, gv)
                    && matches!(p.as_number(), Some(crate::number::Number::Rational(_)))
                    && facts(p).positive() == Some(true))
        });
        if !continuous && !radicands.is_empty() {
            let mut factors: Vec<Expr> = vec![];
            factors.extend(radicands.iter().map(|root| root.args()[0].clone()));
            for term in crate::traverse::atoms_where(&expanded_e, |n| {
                matches!(n.node(), Node::Mul(_))
                    && radicands.iter().any(|root| crate::traverse::has(n, root))
            }) {
                for factor in term.args() {
                    if crate::traverse::has(factor, gv) && !factors.contains(factor) {
                        factors.push(factor.clone());
                    }
                }
            }
            let mut zeros = solns;
            for factor in &factors {
                match crate::ext::solve::solvify_full(self, factor, gv, domain0) {
                    Ok(more) => zeros.extend(more.unwrap_or_default()),
                    Err(Error::NotImplemented(_) | Error::InvalidArgument(_) | Error::Type(_)) => {}
                    Err(e) => return Err(e),
                }
            }
            for zero in zeros {
                if facts(&zero).real() == Some(true)
                    && !self.set_in(&domain, &zero)?
                    && valid(&zero)?
                {
                    sol_sets.push(self.finite_set(vec![zero], true)?);
                }
            }
        }
        if !coeff_i.is_zero() && check {
            return self.intersect2(&make_real, domain0);
        }
        let u = self.set_union(sol_sets, true)?;
        let rv = self.set_intersection(vec![u, make_real, domain0.clone()], true)?;
        if gv != gen0 {
            return self.subs(&rv, gv, gen0);
        }
        Ok(rv)
    }
}
