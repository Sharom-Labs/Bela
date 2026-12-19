//! `sympy/logic/algorithms/lra_theory.py`: the linear real arithmetic
//! theory solver that dpll2 consults (`use_lra_theory=True`), the simplex
//! method of "A Fast Linear-Arithmetic Solver for DPLL(T)" (Dutertre and
//! de Moura) over rationals with an infinitesimal delta for strict
//! inequalities.
//!
//! - [`preprocess`]: `LRASolver.from_encoded_cnf`, which turns the binary
//!   predicates of an encoded CNF into a tableau and bounds.
//!
//! Copyright (c) SymPy Development Team, BSD-3-Clause (ported code).
#[allow(unused_imports)]
use crate::prelude::*;

pub mod preprocess;
#[cfg(test)]
mod tests;

pub use num_rational::BigRational;
use num_traits::{One, Zero};

use crate::sat::dpll2::Theory;

/// SymPy's `UnhandledInput`, or another error of the preprocessing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LraError {
    /// Input the solver can't handle (`UnhandledInput`).
    Unhandled(String),
    /// An error SymPy raises as is (`ValueError`, `TypeError`).
    Other(crate::Error),
}

impl From<crate::Error> for LraError {
    fn from(e: crate::Error) -> Self {
        LraError::Other(e)
    }
}

/// The rational part of an `LRARational`: a rational or an infinity.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Val {
    NegInf,
    Fin(BigRational),
    PosInf,
}

/// `LRARational(rational, delta)`: `rational + delta * eps` for an
/// infinitesimal `eps`, compared lexicographically.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Lr {
    pub v: Val,
    pub d: BigRational,
}

fn int(n: i64) -> BigRational {
    BigRational::from_integer(n.into())
}

impl Lr {
    pub fn fin(v: BigRational, d: BigRational) -> Lr {
        Lr { v: Val::Fin(v), d }
    }

    fn zero() -> Lr {
        Lr::fin(BigRational::zero(), BigRational::zero())
    }

    fn rat(&self) -> &BigRational {
        match &self.v {
            Val::Fin(r) => r,
            _ => panic!("an infinite LRA value in arithmetic"),
        }
    }

    fn add(&self, o: &Lr) -> Lr {
        Lr::fin(self.rat() + o.rat(), &self.d + &o.d)
    }

    fn sub(&self, o: &Lr) -> Lr {
        Lr::fin(self.rat() - o.rat(), &self.d - &o.d)
    }

    fn scale(&self, k: &BigRational) -> Lr {
        Lr::fin(self.rat() * k, &self.d * k)
    }
}

/// `LRAVariable`: a column of the tableau with its bounds and assignment.
#[derive(Clone, Debug)]
pub struct Var {
    /// `str(var)`, which one of the pivot rules sorts by.
    pub name: String,
    pub upper: Lr,
    pub upper_from_eq: bool,
    pub upper_from_neg: bool,
    pub lower: Lr,
    pub lower_from_eq: bool,
    pub lower_from_neg: bool,
    pub assign: Lr,
}

impl Var {
    pub fn new(name: String) -> Var {
        Var {
            name,
            upper: Lr {
                v: Val::PosInf,
                d: BigRational::zero(),
            },
            upper_from_eq: false,
            upper_from_neg: false,
            lower: Lr {
                v: Val::NegInf,
                d: BigRational::zero(),
            },
            lower_from_eq: false,
            lower_from_neg: false,
            assign: Lr::zero(),
        }
    }
}

/// `Boundary`: a bound on one variable, `var <= bound` (`upper`),
/// `var >= bound`, or `var == bound` (`equality`, `upper` None).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Boundary {
    /// The column (`col_idx`) of the variable.
    pub var: usize,
    pub bound: BigRational,
    pub strict: bool,
    pub upper: Option<bool>,
    pub equality: bool,
}

impl Boundary {
    pub fn new(var: usize, bound: BigRational, upper: bool, equality: bool, strict: bool) -> Self {
        Boundary {
            var,
            bound,
            strict,
            upper: if equality { None } else { Some(upper) },
            equality,
        }
    }
}

/// `LRASolver`.
#[derive(Clone, Debug)]
pub struct LraSolver {
    /// The tableau: one row per slack variable, one column per variable
    /// (the nonslack ones first).
    pub a: Vec<Vec<BigRational>>,
    /// The number of nonslack (original) variables; the slack ones follow.
    pub n_nonslack: usize,
    pub vars: Vec<Var>,
    pub enc_to_boundary: Vec<(i64, Boundary)>,
    /// For each variable, the signed literal whose assertion set its
    /// current upper (lower) bound, 0 when the bound is infinite.
    ///
    /// Conflict explanations name these literals. (SymPy looks the
    /// literal up by its boundary, which is unsound when two atoms such as
    /// `x > 1` and `x - 1 > 0` share a boundary: the explanation can name
    /// an atom that was never asserted, and DPLL then learns a clause that
    /// is not a theory lemma.)
    upper_lit: Vec<i64>,
    lower_lit: Vec<i64>,
    is_sat: bool,
    result: Option<(bool, Vec<i64>)>,
}

type Res = Option<(bool, Vec<i64>)>;

impl LraSolver {
    /// A solver for the tableau `a` over `vars` (nonslack first) and the
    /// boundaries of the encoded literals.
    pub fn new(
        a: Vec<Vec<BigRational>>,
        n_nonslack: usize,
        vars: Vec<Var>,
        enc_to_boundary: Vec<(i64, Boundary)>,
    ) -> LraSolver {
        let n = vars.len();
        LraSolver {
            a,
            n_nonslack,
            vars,
            enc_to_boundary,
            upper_lit: vec![0; n],
            lower_lit: vec![0; n],
            is_sat: true,
            result: None,
        }
    }

    fn slack(&self) -> std::ops::Range<usize> {
        self.n_nonslack..self.vars.len()
    }

    fn boundary(&self, enc: i64) -> Option<&Boundary> {
        self.enc_to_boundary
            .iter()
            .find(|(e, _)| *e == enc)
            .map(|(_, b)| b)
    }

    /// The literal that set the finite upper bound of `x`.
    fn upper_reason(&self, x: usize) -> i64 {
        let l = self.upper_lit[x];
        assert!(l != 0, "a conflict bound comes from an asserted literal");
        l
    }

    /// The literal that set the finite lower bound of `x`.
    fn lower_reason(&self, x: usize) -> i64 {
        let l = self.lower_lit[x];
        assert!(l != 0, "a conflict bound comes from an asserted literal");
        l
    }

    /// `assert_lit(enc_constraint)`.
    pub fn assert_lit(&mut self, enc: i64) -> Res {
        let b = self.boundary(enc.abs())?.clone();
        let negated = enc < 0;
        if b.equality && negated {
            // negated equality is not handled and should only appear in
            // conflict clauses
            return None;
        }
        let upper = b.upper.unwrap_or(false) != negated;
        let c = if b.strict != negated {
            Lr::fin(b.bound.clone(), int(if upper { -1 } else { 1 }))
        } else {
            Lr::fin(b.bound.clone(), BigRational::zero())
        };
        let sym = b.var;
        let res = if b.equality {
            let r1 = self.assert_lower(sym, c.clone(), true, negated, enc);
            if matches!(&r1, Some((false, _))) {
                r1
            } else {
                self.assert_upper(sym, c, true, negated, enc)
            }
        } else if upper {
            self.assert_upper(sym, c, false, negated, enc)
        } else {
            self.assert_lower(sym, c, false, negated, enc)
        };
        if self.is_sat && sym < self.n_nonslack {
            self.is_sat = res.is_none();
        } else {
            self.is_sat = false;
        }
        res
    }

    /// Assert `x_xi <= ci`, implied by the asserted literal `lit`.
    fn assert_upper(&mut self, xi: usize, ci: Lr, from_eq: bool, from_neg: bool, lit: i64) -> Res {
        self.result = None;
        if ci >= self.vars[xi].upper {
            return None;
        }
        if ci < self.vars[xi].lower {
            let conflict = self.conflict(vec![self.lower_reason(xi), lit]);
            self.result = Some((false, conflict));
            return self.result.clone();
        }
        self.upper_lit[xi] = lit;
        let v = &mut self.vars[xi];
        v.upper = ci.clone();
        v.upper_from_eq = from_eq;
        v.upper_from_neg = from_neg;
        if xi < self.n_nonslack && self.vars[xi].assign > ci {
            self.update(xi, ci);
        }
        None
    }

    /// Assert `x_xi >= ci`, implied by the asserted literal `lit`.
    fn assert_lower(&mut self, xi: usize, ci: Lr, from_eq: bool, from_neg: bool, lit: i64) -> Res {
        self.result = None;
        if ci <= self.vars[xi].lower {
            return None;
        }
        if ci > self.vars[xi].upper {
            let conflict = self.conflict(vec![self.upper_reason(xi), lit]);
            self.result = Some((false, conflict));
            return self.result.clone();
        }
        self.lower_lit[xi] = lit;
        let v = &mut self.vars[xi];
        v.lower = ci.clone();
        v.lower_from_eq = from_eq;
        v.lower_from_neg = from_neg;
        if xi < self.n_nonslack && self.vars[xi].assign < ci {
            self.update(xi, ci);
        }
        None
    }

    /// `_update(xi, v)`: move a nonbasic variable, and the slack variables
    /// with it.
    fn update(&mut self, xi: usize, v: Lr) {
        let delta = v.sub(&self.vars[xi].assign);
        for (j, b) in self.slack().enumerate() {
            let aji = self.a[j][xi].clone();
            let new = self.vars[b].assign.add(&delta.scale(&aji));
            self.vars[b].assign = new;
        }
        self.vars[xi].assign = v;
    }

    /// The conflict clause for the asserted literals `reasons`, which
    /// together are inconsistent: their negations, each once.
    fn conflict(&self, reasons: Vec<i64>) -> Vec<i64> {
        let mut clause: Vec<i64> = Vec::with_capacity(reasons.len());
        for l in reasons {
            if !clause.contains(&-l) {
                clause.push(-l);
            }
        }
        clause
    }

    /// `check()`: whether the asserted bounds are consistent (`(true, _)`),
    /// else `(false, conflict clause)`.
    pub fn check(&mut self) -> (bool, Vec<i64>) {
        if self.is_sat {
            return (true, vec![]);
        }
        if let Some(r) = &self.result {
            return r.clone();
        }
        let mut m = self.a.clone();
        // the row of each basic variable, in insertion order
        let mut basic: Vec<(usize, usize)> =
            self.slack().enumerate().map(|(i, s)| (s, i)).collect();
        let mut nonbasic: Vec<usize> = (0..self.n_nonslack).collect();
        loop {
            let viol = |v: &Var| v.assign < v.lower || v.assign > v.upper;
            // Bland's rule: the violated basic variable of smallest column
            let Some(&(xi, i)) = basic
                .iter()
                .filter(|(b, _)| viol(&self.vars[*b]))
                .min_by_key(|(b, _)| *b)
            else {
                return (true, vec![]);
            };
            let zero = BigRational::zero();
            if self.vars[xi].assign < self.vars[xi].lower {
                let cand: Vec<usize> = nonbasic
                    .iter()
                    .copied()
                    .filter(|&nb| {
                        let v = &self.vars[nb];
                        (m[i][nb] > zero && v.assign < v.upper)
                            || (m[i][nb] < zero && v.assign > v.lower)
                    })
                    .collect();
                if cand.is_empty() {
                    let mut c = vec![];
                    for &nb in &nonbasic {
                        if m[i][nb] > zero {
                            c.push(self.upper_reason(nb));
                        }
                    }
                    for &nb in &nonbasic {
                        if m[i][nb] < zero {
                            c.push(self.lower_reason(nb));
                        }
                    }
                    c.push(self.lower_reason(xi));
                    return (false, self.conflict(c));
                }
                // Bland's rule: the smallest column, as for the leaving
                // variable and in the other branch. (SymPy picks the
                // smallest by `str` here; mixing two orders loses Bland's
                // guarantee that the simplex never cycles.)
                let xj = *cand.iter().min().expect("a candidate");
                let v = self.vars[xi].lower.clone();
                m = self.pivot_and_update(m, &mut basic, &mut nonbasic, xi, xj, v);
            }
            let (xi, i) = (xi, basic.iter().find(|(b, _)| *b == xi).map_or(i, |p| p.1));
            if basic.iter().any(|(b, _)| *b == xi) && self.vars[xi].assign > self.vars[xi].upper {
                let cand: Vec<usize> = nonbasic
                    .iter()
                    .copied()
                    .filter(|&nb| {
                        let v = &self.vars[nb];
                        (m[i][nb] < zero && v.assign < v.upper)
                            || (m[i][nb] > zero && v.assign > v.lower)
                    })
                    .collect();
                if cand.is_empty() {
                    let mut c = vec![];
                    for &nb in &nonbasic {
                        if m[i][nb] < zero {
                            c.push(self.upper_reason(nb));
                        }
                    }
                    for &nb in &nonbasic {
                        if m[i][nb] > zero {
                            c.push(self.lower_reason(nb));
                        }
                    }
                    c.push(self.upper_reason(xi));
                    return (false, self.conflict(c));
                }
                let xj = *cand.iter().min().expect("a candidate");
                let v = self.vars[xi].upper.clone();
                m = self.pivot_and_update(m, &mut basic, &mut nonbasic, xi, xj, v);
            }
        }
    }

    fn pivot_and_update(
        &mut self,
        m: Vec<Vec<BigRational>>,
        basic: &mut Vec<(usize, usize)>,
        nonbasic: &mut Vec<usize>,
        xi: usize,
        xj: usize,
        v: Lr,
    ) -> Vec<Vec<BigRational>> {
        let pos = basic.iter().position(|(b, _)| *b == xi).expect("basic");
        let i = basic[pos].1;
        let j = xj;
        let theta = v
            .sub(&self.vars[xi].assign)
            .scale(&(BigRational::one() / &m[i][j]));
        self.vars[xi].assign = v;
        self.vars[xj].assign = self.vars[xj].assign.add(&theta);
        for &(xk, k) in basic.iter() {
            if xk != xi {
                let akj = m[k][j].clone();
                self.vars[xk].assign = self.vars[xk].assign.add(&theta.scale(&akj));
            }
        }
        // pivot: xj takes xi's row (keeping its place in the dict order
        // would differ; SymPy deletes xi and appends xj)
        basic.remove(pos);
        basic.push((xj, i));
        nonbasic.retain(|&x| x != xj);
        nonbasic.push(xi);
        nonbasic.sort_unstable();
        pivot(&m, i, j)
    }

    /// `reset_bounds()`.
    pub fn reset_bounds(&mut self) {
        self.result = None;
        for v in &mut self.vars {
            v.lower = Lr {
                v: Val::NegInf,
                d: BigRational::zero(),
            };
            v.lower_from_eq = false;
            v.lower_from_neg = false;
            v.upper = Lr {
                v: Val::PosInf,
                d: BigRational::zero(),
            };
            v.upper_from_eq = false;
            v.upper_from_neg = false;
            v.assign = Lr::zero();
        }
        self.upper_lit.iter_mut().for_each(|l| *l = 0);
        self.lower_lit.iter_mut().for_each(|l| *l = 0);
    }
}

/// `LRASolver._pivot(M, i, j)`.
pub fn pivot(m: &[Vec<BigRational>], i: usize, j: usize) -> Vec<Vec<BigRational>> {
    let mij = m[i][j].clone();
    let mut a = m.to_vec();
    a[i] = a[i].iter().map(|x| -x / &mij).collect();
    for row in 0..m.len() {
        if row != i {
            let arj = a[row][j].clone();
            let ri = a[i].clone();
            for (c, x) in a[row].iter_mut().enumerate() {
                *x = &*x + &arj * &ri[c];
            }
        }
    }
    a
}

impl Theory for LraSolver {
    fn assert_lit(&mut self, lit: i64) -> Option<(bool, Vec<i64>)> {
        LraSolver::assert_lit(self, lit)
    }

    fn check(&mut self) -> (bool, Vec<i64>) {
        LraSolver::check(self)
    }

    fn reset_bounds(&mut self) {
        LraSolver::reset_bounds(self)
    }
}
