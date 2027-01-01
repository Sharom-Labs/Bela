//! `_solve_radical` (equations `unrad` can free of radicals) and
//! `_solve_abs` (`p*Abs(q) + r = 0` over the reals).
#[allow(unused_imports)]
use crate::prelude::*;
use bela_sets::prelude::ConditionContext as _;
#[allow(unused_imports)]
use bela_sets::prelude::*;

use super::verify::solutions_among;
use crate::error::{Error, Result};
use crate::expr::{Compound, Expr, Func};
use crate::set_node::is_finiteset;
use crate::unrad::Unrad;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait SolvesetRadicalContextInternal {
    /// `_solve_radical(f, unradf, symbol, solveset_solver)`.
    fn solve_radical(&self, f: &Expr, u: &Unrad, symbol: &Expr, domain: &Expr) -> Result<Expr>;
    /// The solutions of `f = 0` by those `y` of `eq = 0`, where `y` is a root
    /// of an expression in `symbol`, as `yeq = 0` says: `(y, yeq, eq)`.
    fn solve_for_root(
        &self,
        f: &Expr,
        change: (&Expr, &Expr, &Expr),
        symbol: &Expr,
        domain: &Expr,
    ) -> Result<Expr>;
    /// `_solve_abs(f, symbol, domain)`.
    fn solve_abs(&self, f: &Expr, symbol: &Expr, domain: &Expr) -> Result<Expr>;
}

impl SolvesetRadicalContextInternal for crate::Context {
    fn solve_radical(&self, f: &Expr, u: &Unrad, symbol: &Expr, domain: &Expr) -> Result<Expr> {
        let result = match &u.cov {
            None => {
                let solver = |e: &Expr, x: &Expr| self.solveset_inner(e, x, domain, false);
                let a = solver(&u.eq, symbol)?;
                let mut parts = vec![];
                for g in self.denoms_of(f, std::slice::from_ref(symbol)) {
                    parts.push(solver(&g, symbol)?);
                }
                let b = self.set_union(parts, true)?;
                self.set_complement(&a, &b, true)?
            }
            Some((y, yeq)) => return self.solve_for_root(f, (y, yeq, &u.eq), symbol, domain),
        };
        solutions_among(self, f, symbol, &result, domain, true)
    }
    fn solve_for_root(
        &self,
        f: &Expr,
        (y, yeq, eq): (&Expr, &Expr, &Expr),
        symbol: &Expr,
        domain: &Expr,
    ) -> Result<Expr> {
        // The root of a negative number isn't real: cbrt(-8) = 1 + sqrt(3)*I.
        let over = self.complexes();
        let unsolved = || -> Result<Expr> {
            let equation = self.relational(Compound::Equality, f, &self.zero())?;
            self.condition_set(symbol, &equation, domain)
        };
        let of_root = self.solveset_inner(yeq, symbol, &over, false)?;
        let roots = self.solveset_inner(eq, y, &over, false)?;
        // Whether a formula in `y` is a member of a set can be undecided.
        let formulas = match self.set_elements(&of_root) {
            Err(Error::Type(_)) => return unsolved(),
            formulas => formulas?,
        };
        let mut parts = vec![];
        for formula in formulas {
            parts.push(self.img(y, &formula, &roots)?);
        }
        let mut candidates = self.set_union(parts, true)?;
        if *domain != over && is_finiteset(&candidates) {
            let mut members = vec![];
            for member in self.elements(&candidates) {
                let expanded = self.expand(member)?;
                let short = expanded.as_number().is_some();
                members.push(if short { expanded } else { member.clone() });
            }
            candidates = self.finite_set(members, true)?;
        }
        let solutions = solutions_among(self, f, symbol, &candidates, domain, true)?;
        if *domain == over {
            return Ok(solutions);
        }
        // What solves for the root says nothing about the domain of the symbol.
        self.set_intersection(vec![solutions, domain.clone()], true)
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
