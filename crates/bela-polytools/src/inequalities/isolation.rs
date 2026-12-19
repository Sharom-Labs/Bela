use super::*;
#[allow(unused_imports)]
use crate::prelude::*;
#[allow(unused_imports)]
use bela_sets::prelude::*;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait InequalitiesIsolationContext {
    /// `_solve_inequality(ie, s, linear)`.
    fn polytools_solve_inequality_(&self, ie: &Expr, s: &Expr, linear: bool) -> Result<Expr>;
}

impl InequalitiesIsolationContext for crate::Context {
    fn polytools_solve_inequality_(&self, ie: &Expr, s: &Expr, linear: bool) -> Result<Expr> {
        if !self.free_symbols(ie).contains(s) {
            return Ok(ie.clone());
        }
        let Some((mut k, mut lhs, mut rhs)) = rel_parts(ie) else {
            return Err(Error::Attribute(format!(
                "'{}' object has no attribute 'rhs'",
                crate::order::class_name(ie)
            )));
        };
        let mut ie = ie.clone();
        if rhs == *s {
            ie = self.rel_reversed(&ie).expect("relational");
            (k, lhs, rhs) = rel_parts(&ie).expect("relational");
        }
        if lhs == *s && !self.free_symbols(&rhs).contains(s) {
            return Ok(ie);
        }
        let oo = self.oo();
        let noo = self.neg_oo();
        let expr = self.py_sub(&lhs, &rhs)?;
        let mut rv: Option<Expr> = None;
        let mut p: Option<Poly> = None;
        let mut fallback = false;
        // Only degrees in s matter here. Its coefficient ring may safely
        // keep an independent parameter power as one generator, even when
        // that parameter's exponent exceeds the monomial storage width.
        let poly = crate::poly::with_kept_powers(crate::poly::KeptPowers::Independent, || {
            self.poly_new(&expr, std::slice::from_ref(s), None)
        });
        match poly {
            Ok(pp) => {
                let d = self.poly_degree(&pp, 0).unwrap_or(-1);
                if d == 0 {
                    rv = Some(self.relational(k, &self.poly_as_expr(&pp), &self.zero())?);
                } else if !linear && d > 1 {
                    fallback = true;
                }
                p = Some(pp);
            }
            Err(Error::Polynomial(_)) => fallback = true,
            Err(e) => return Err(e),
        }
        if fallback {
            if !linear {
                let mut r = match self.reduce_rational_inequalities(
                    &[vec![RatItem::Expr(ie.clone())]],
                    s,
                    true,
                ) {
                    Err(Error::Polynomial(_)) => {
                        self.solve_univariate_inequality_full(&ie, s, true, &self.reals(), false)?
                    }
                    r => r?,
                };
                let okoo = self.ineq_classify(&ie, s, &oo)?;
                if okoo == Cls::True && self.ineq_classify(&r, s, &oo)? == Cls::False {
                    let lt = self.py_rel(Compound::StrictLessThan, s, &oo)?;
                    r = self.subs(&r, &lt, &self.boolean(true))?;
                }
                let oknoo = self.ineq_classify(&ie, s, &noo)?;
                if oknoo == Cls::True && self.ineq_classify(&r, s, &noo)? == Cls::False {
                    let lt = self.relational(Compound::StrictLessThan, &noo, s)?;
                    r = self.subs(&r, &lt, &self.boolean(true))?;
                    let gt = self.py_rel(Compound::StrictGreaterThan, s, &noo)?;
                    r = self.subs(&r, &gt, &self.boolean(true))?;
                }
                if is_true(&r) {
                    r = if okoo == Cls::True {
                        self.py_rel(Compound::LessThan, s, &oo)?
                    } else {
                        self.py_rel(Compound::StrictLessThan, s, &oo)?
                    };
                    if oknoo != Cls::True {
                        let l = self.relational(Compound::StrictLessThan, &noo, s)?;
                        r = self.and_or(true, vec![l, r])?;
                    }
                }
                rv = Some(r);
            } else {
                p = Some(self.poly_new(&expr, &[], None)?);
            }
        }
        let mut conds = vec![];
        let rv = match rv {
            Some(rv) => rv,
            None => {
                let p = p.expect("a poly");
                let mut e = self.poly_as_expr(&p);
                let mut rhs = self.zero();
                let (b, _) = self.indep_add(&e, s);
                e = self.sub(&e, &b)?;
                rhs = self.sub(&rhs, &b)?;
                let ef = self.factor_terms(&e, false, false, true);
                let (mut a, e2) = self.indep_mul(&ef, s);
                let mut e = e2;
                let fa = facts(&a);
                let eq_ne = matches!(k, Compound::Equality | Compound::Unequality);
                if fa.zero() != Some(false)
                    || (fa.negative() == fa.positive() && fa.positive().is_none() && !eq_ne)
                {
                    e = ef;
                    a = self.one();
                }
                let rhs = self.div(&rhs, &a)?;
                let rv = if facts(&a).positive() == Some(true) {
                    self.relational(k, &e, &rhs)?
                } else {
                    self.relational(reversed_kind(k), &e, &rhs)?
                };
                let mut beginning = self.denoms_all(&lhs);
                for d in self.denoms_all(&rhs_of(&ie)) {
                    if !beginning.contains(&d) {
                        beginning.push(d);
                    }
                }
                let current = self.denoms_all(&rv);
                for d in beginning.iter().filter(|d| !current.contains(d)) {
                    let eq = self.relational(Compound::Equality, d, &self.zero())?;
                    let c = self.polytools_solve_inequality_(&eq, s, linear)?;
                    if let Some((Compound::Equality, cl, cr)) = rel_parts(&c)
                        && cl == *s
                        && self.ineq_classify(&rv, s, &cr)? == Cls::True
                    {
                        conds.push(self.not(&c)?);
                    }
                }
                for i in [&noo, &oo] {
                    if self.ineq_classify(&rv, s, i)? == Cls::True
                        && self.ineq_classify(&ie, s, i)? != Cls::True
                    {
                        conds.push(if i == &oo {
                            self.py_rel(Compound::StrictLessThan, s, i)?
                        } else {
                            self.relational(Compound::StrictLessThan, i, s)?
                        });
                    }
                }
                rv
            }
        };
        conds.push(rv);
        self.and_or(true, conds)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait InequalitiesIsolationContextInternal {
    /// `classify(ie, s, i)`.
    fn ineq_classify(&self, ie: &Expr, s: &Expr, i: &Expr) -> Result<Cls>;
    /// `denoms(eq)` with no symbols: every denominator.
    fn denoms_all(&self, eq: &Expr) -> Vec<Expr>;
}

impl InequalitiesIsolationContextInternal for crate::Context {
    fn ineq_classify(&self, ie: &Expr, s: &Expr, i: &Expr) -> Result<Cls> {
        let v = match self.subs(ie, s, i) {
            Ok(v) => v,
            Err(Error::Type(_) | Error::RelationalTruth(_)) => return Ok(Cls::NaN),
            Err(e) => return Err(e),
        };
        if let Some(err) = crate::build::take_deferred_error() {
            if matches!(err, Error::Type(_) | Error::RelationalTruth(_)) {
                return Ok(Cls::NaN);
            }
            return Err(err);
        }
        if matches!(v.node(), Node::Special(Special::NaN)) {
            return Ok(Cls::NaN);
        }
        // `v not in (True, False)` compares with ==, so 1 and 0 count
        if is_true(&v) || v.is_one() {
            return Ok(if is_true(&v) { Cls::True } else { Cls::Unknown });
        }
        if is_false(&v) {
            return Ok(Cls::False);
        }
        Ok(Cls::Unknown)
    }
    fn denoms_all(&self, eq: &Expr) -> Vec<Expr> {
        let mut out: Vec<Expr> = vec![];
        for p in post_order(std::slice::from_ref(eq)) {
            if !crate::build::logic::is_expr(&p) {
                continue;
            }
            let den = self.fraction(&p, false).1;
            if den.is_one() {
                continue;
            }
            for d in self.make_mul_args(&den) {
                if !out.contains(&d) {
                    out.push(d);
                }
            }
        }
        out
    }
}
