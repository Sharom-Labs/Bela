//! `_solve_radical` (equations `unrad` can free of radicals) and
//! `_solve_abs` (`p*Abs(q) + r = 0` over the reals).
#[allow(unused_imports)]
use crate::prelude::*;
use bela_sets::prelude::ConditionContext as _;
#[allow(unused_imports)]
use bela_sets::prelude::*;

use super::verify::vanishes;
use crate::assume::Fact;
use crate::checksol::CheckOpts;
use crate::error::{Error, Result};
use crate::expr::{Compound, Expr, Func};
use crate::set_node::set_kind;
use crate::unrad::Unrad;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait SolvesetRadicalContextInternal {
    /// `_solve_radical(f, unradf, symbol, solveset_solver)`.
    fn solve_radical(&self, f: &Expr, u: &Unrad, symbol: &Expr, domain: &Expr) -> Result<Expr>;
    fn radical_check_set(&self, f: &Expr, symbol: &Expr, s: &Expr) -> Result<Expr>;
    /// `_solve_abs(f, symbol, domain)`.
    fn solve_abs(&self, f: &Expr, symbol: &Expr, domain: &Expr) -> Result<Expr>;
}

impl SolvesetRadicalContextInternal for crate::Context {
    fn solve_radical(&self, f: &Expr, u: &Unrad, symbol: &Expr, domain: &Expr) -> Result<Expr> {
        let solver = |e: &Expr, x: &Expr| self.solveset_inner(e, x, domain, false);
        let result = match &u.cov {
            None => {
                let a = solver(&u.eq, symbol)?;
                let mut parts = vec![];
                for g in self.denoms_of(f, std::slice::from_ref(symbol)) {
                    parts.push(solver(&g, symbol)?);
                }
                let b = self.set_union(parts, true)?;
                self.set_complement(&a, &b, true)?
            }
            Some((y, yeq)) => {
                let (mut y, mut yeq, mut eq) = (y.clone(), yeq.clone(), u.eq.clone());
                let yi = solver(&self.sub(&y, &self.imaginary_unit())?, &y)?;
                if self.set_is_falsy(&yi) {
                    let yreal = self.dummy(Some("yreal"), &[(Fact::Real, true)], None)?;
                    yeq = self.xreplace1(&yeq, &y, &yreal);
                    eq = self.xreplace1(&eq, &y, &yreal);
                    y = yreal;
                }
                let g_y_s = solver(&yeq, symbol)?;
                let f_y_sols = solver(&eq, &y)?;
                // Source iterates g_y_s: finite intersections can be iterable
                // too, and undecidable membership must retain its TypeError.
                let candidates = self.set_elements(&g_y_s)?;
                let mut parts = vec![];
                for g_y in candidates {
                    parts.push(self.img(&y, &g_y, &f_y_sols)?);
                }
                self.set_union(parts, true)?
            }
        };
        self.radical_check_set(f, symbol, &result)
    }
    fn radical_check_set(&self, f: &Expr, symbol: &Expr, s: &Expr) -> Result<Expr> {
        match set_kind(s) {
            Some(Compound::EmptySet | Compound::ConditionSet) => Ok(s.clone()),
            Some(Compound::FiniteSet) => {
                let (mut good, mut bad) = (vec![], vec![]);
                for x in self.elements(s).to_vec() {
                    // With parameters, `checksol` can accept a root that
                    // solves the equation only for some of their values:
                    // sqrt(a**2) = a fails at a = -1.
                    let solves = if self.free_symbols(&x).is_empty() {
                        let sol = [(symbol.clone(), x.clone())];
                        self.checksol(f, &sol, CheckOpts::default())?
                    } else {
                        vanishes(self, &self.subs(f, symbol, &x)?)?
                    };
                    if solves == Some(true) {
                        good.push(x);
                    } else {
                        bad.push(x);
                    }
                }
                let a = self.finite_set(good, true)?;
                let eq = self.relational(Compound::Equality, f, &self.zero())?;
                let b = self.condition_set(symbol, &eq, &self.finite_set(bad, true)?)?;
                self.union2(&a, &b)
            }
            Some(Compound::Complement) => {
                let a = self.radical_check_set(f, symbol, &s.args()[0])?;
                self.set_complement(&a, &s.args()[1], true)
            }
            Some(Compound::Union) => {
                let mut parts = vec![];
                for a in s.args() {
                    parts.push(self.radical_check_set(f, symbol, a)?);
                }
                self.set_union(parts, true)
            }
            _ => Ok(s.clone()),
        }
    }
    fn solve_abs(&self, f: &Expr, symbol: &Expr, domain: &Expr) -> Result<Expr> {
        if !self.is_real_domain(domain)? {
            return Err(Error::InvalidArgument(
                "Absolute values cannot be inverted in the complex domain.".into(),
            ));
        }
        let p = self.wild("p", &[], vec![], vec![])?;
        let q = self.wild("q", &[], vec![], vec![])?;
        let r = self.wild("r", &[], vec![], vec![])?;
        let absq = self.func(Func::Abs, std::slice::from_ref(&q))?;
        let pat = self.add([self.mul([p.clone(), absq])?, r.clone()])?;
        let m = self.pattern_match(f, &pat, false)?.unwrap_or_default();
        let get = |w: &Expr| {
            m.0.iter()
                .find(|(k, _)| k == w)
                .map(|(_, v)| v.clone())
                .unwrap_or_else(|| self.zero())
        };
        let (fp, fq, fr) = (get(&p), get(&q), get(&r));
        let zero = |e: &Expr| crate::assume::facts(e).zero() == Some(true);
        if zero(&fp) || zero(&fq) {
            let eq = self.relational(Compound::Equality, f, &self.zero())?;
            return self.condition_set(symbol, &eq, domain);
        }
        let mut domain = self.continuous_domain(&fq, symbol, domain)?;
        // Multiplying `p*Abs(q)` through by the sign of `q` can cancel a pole
        // of `p` (Abs(x)/x: p = 1/x); poles of `p` and `r` stay excluded.
        for part in [&fp, &fr] {
            let (_, den) = self.as_numer_denom(part);
            if crate::util::has(&den, symbol) {
                let poles = self.solveset_reals(&den, symbol)?;
                if crate::set_node::is_finiteset(&poles) {
                    domain = self.set_complement(&domain, &poles, true)?;
                }
            }
        }
        let ge = self.relational(Compound::GreaterThan, &fq, &self.zero())?;
        let q_pos = self.solve_univariate_inequality_full(&ge, symbol, false, &domain, true)?;
        let q_neg = self.set_complement(&domain, &q_pos, true)?;
        let pq = self.mul([fp.clone(), fq.clone()])?;
        let pos_eq = self.add([pq.clone(), fr.clone()])?;
        let neg_eq = self.add([self.neg(&pq)?, fr])?;
        let sp = self.solveset_reals(&pos_eq, symbol)?;
        let sols_pos = self.intersect2(&sp, &q_pos)?;
        let sn = self.solveset_reals(&neg_eq, symbol)?;
        let sols_neg = self.intersect2(&sn, &q_neg)?;
        self.union2(&sols_pos, &sols_neg)
    }
}
