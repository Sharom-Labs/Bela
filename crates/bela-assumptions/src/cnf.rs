//! The CNF of `sympy/assumptions/cnf.py` as the assumptions use it:
//! `CNF.to_CNF` turns relationals into the binary predicates and
//! keeps predicates atomic before distributing (#27492). Their definitions
//! belong to the fixed known-fact theory, not every expression's CNF.
//! `EncodedCNF` numbers the literals for the SAT solver.
//!
//! Copyright (c) SymPy Development Team, BSD-3-Clause (ported code).
#[allow(unused_imports)]
use crate::prelude::*;
use bela_logic::prelude::CnfContext as _;
#[allow(unused_imports)]
use bela_logic::prelude::*;

use std::collections::{BTreeSet, HashMap};

use crate::Result;
use crate::expr::{Compound, Expr, Node, Special};
pub use crate::predicate::{COMPOSITES, composite};
use crate::predicate::{Pred, PredRef, as_applied, as_predicate};

/// A literal: an atom and whether it is negated (SymPy's `Literal`).
pub type Lit = (Expr, bool);

/// A clause: a set of literals.
pub type Clause = BTreeSet<Lit>;

/// SymPy's `CNF`: a set of clauses.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Cnf {
    pub clauses: BTreeSet<Clause>,
}

impl Cnf {
    /// The false formula: the conjunction containing one empty clause.
    pub fn false_value() -> Self {
        Self {
            clauses: BTreeSet::from([BTreeSet::new()]),
        }
    }

    /// `CNF.all_and`: conjunction, including the empty (true) identity.
    pub fn all_and(cnfs: &[Self]) -> Self {
        let mut out = Self::default();
        for cnf in cnfs {
            out.extend(cnf);
        }
        out
    }

    /// `CNF.all_or`: distributed disjunction, with the empty false identity.
    pub fn all_or(cnfs: &[Self]) -> Self {
        cnfs.iter().fold(Self::false_value(), |acc, cnf| Self {
            clauses: acc
                .clauses
                .iter()
                .flat_map(|a| {
                    cnf.clauses
                        .iter()
                        .map(move |b| a.union(b).cloned().collect())
                })
                .collect(),
        })
    }

    /// `CNF._and`: the union of the clauses.
    pub fn extend(&mut self, other: &Cnf) {
        self.clauses.extend(other.clauses.iter().cloned());
    }

    /// `CNF.all_predicates()`: the atoms of the literals.
    pub fn all_predicates(&self) -> BTreeSet<Expr> {
        self.clauses
            .iter()
            .flat_map(|c| c.iter().map(|(e, _)| e.clone()))
            .collect()
    }

    /// `CNF._not()`: the negation, distributed back into a CNF.
    pub fn negate(&self) -> Cnf {
        let mut out: Option<BTreeSet<Clause>> = None;
        for clause in self.clauses.iter().rev() {
            let part: BTreeSet<Clause> = clause
                .iter()
                .map(|(e, n)| BTreeSet::from([(e.clone(), !n)]))
                .collect();
            out = Some(match out {
                None => part,
                Some(acc) => {
                    let mut next = BTreeSet::new();
                    for a in &acc {
                        for b in &part {
                            next.insert(a.union(b).cloned().collect());
                        }
                    }
                    next
                }
            });
        }
        Cnf {
            clauses: out.unwrap_or_else(|| Self::false_value().clauses),
        }
    }
}

fn is_connective(k: Compound) -> bool {
    matches!(
        k,
        Compound::And
            | Compound::Or
            | Compound::Not
            | Compound::Nand
            | Compound::Nor
            | Compound::Xor
            | Compound::Xnor
            | Compound::Implies
            | Compound::Equivalent
            | Compound::ITE
    )
}

/// SymPy's `EncodedCNF`: the literals numbered from 1, `false` as 0.
#[derive(Clone, Debug, Default)]
pub struct Encoded {
    pub symbols: Vec<Expr>,
    pub index: HashMap<Expr, i64>,
    pub data: Vec<Vec<i64>>,
}

fn is_false(e: &Expr) -> bool {
    matches!(e.node(), Node::Special(Special::False))
}

impl Encoded {
    /// `EncodedCNF.from_cnf(cnf)`.
    pub fn from_cnf(cnf: &Cnf) -> Encoded {
        let mut enc = Encoded::default();
        for p in cnf.all_predicates() {
            enc.var(&p);
        }
        enc.add_cnf(cnf);
        enc
    }

    /// The number of `atom`, numbering it if it is new.
    pub fn var(&mut self, atom: &Expr) -> i64 {
        if let Some(&v) = self.index.get(atom) {
            return v;
        }
        self.symbols.push(atom.clone());
        let v = self.symbols.len() as i64;
        self.index.insert(atom.clone(), v);
        v
    }

    /// `EncodedCNF.encode(clause)`.
    pub fn encode(&mut self, clause: &Clause) -> Vec<i64> {
        let mut out: Vec<i64> = vec![];
        for (e, neg) in clause {
            let v = if is_false(e) {
                0
            } else {
                let v = self.var(e);
                if *neg { -v } else { v }
            };
            if !out.contains(&v) {
                out.push(v);
            }
        }
        out
    }

    /// `EncodedCNF.add_from_cnf(cnf)`.
    pub fn add_cnf(&mut self, cnf: &Cnf) {
        for c in &cnf.clauses {
            let e = self.encode(c);
            self.data.push(e);
        }
    }

    /// `satisfiable(self) is not False`.
    pub fn satisfiable(&self) -> bool {
        bela_logic::sat::decide::satisfiable(&self.data)
    }
}

#[cfg(test)]
#[path = "cnf/tests.rs"]
mod tests;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait CnfContext {
    /// `Or` of the predicates `ps`, applied to `args` when given.
    fn pred_or(&self, ps: &[Pred], args: Option<&[Expr]>) -> Expr;
    /// `formula.rcall(*args)` for a formula over predicates: each predicate
    /// applied to `args`.
    fn rcall_preds(&self, formula: &Expr, args: &[Expr]) -> Expr;
    /// The Boolean leaves of `e` as `to_NNF` sees them: relationals as the
    /// binary predicates, and the predicates `map` decomposes replaced by
    /// their decomposition. The connectives are kept unevaluated.
    fn decompose_with(&self, e: &Expr, map: &dyn Fn(&Expr) -> Option<Expr>) -> Expr;
    /// `decompose_with` the composite predicates of `get_composite_predicates`.
    fn decompose(&self, e: &Expr) -> Expr;
    /// `CNF.to_CNF(e)`.
    fn assume_cnf(&self, e: &Expr) -> Result<Cnf>;
    /// `CNF.from_prop(a)` for each of `props`, together (`CNF.extend`).
    fn assume_cnf_all(&self, props: &[Expr]) -> Result<Cnf>;
}

impl CnfContext for crate::Context {
    fn pred_or(&self, ps: &[Pred], args: Option<&[Expr]>) -> Expr {
        let parts: Vec<Expr> = ps
            .iter()
            .map(|&p| match args {
                Some(a) => self.q(p, a),
                None => self.predicate(p),
            })
            .collect();
        // These are Boolean expressions, not raw NNF transport nodes. Keep
        // the same canonical operand order as ordinary Or construction.
        self.and_or(false, parts)
            .expect("disjunction of built-in predicates")
    }
    fn rcall_preds(&self, formula: &Expr, args: &[Expr]) -> Expr {
        if as_predicate(formula).is_some() {
            return self.applied(formula, args);
        }
        match formula.node() {
            Node::Compound(k, a) if is_connective(*k) => {
                let new: Vec<Expr> = a.iter().map(|x| self.rcall_preds(x, args)).collect();
                self.intern(Node::Compound(*k, new.into()))
            }
            _ => formula.clone(),
        }
    }
    fn decompose_with(&self, e: &Expr, map: &dyn Fn(&Expr) -> Option<Expr>) -> Expr {
        match e.node() {
            Node::Compound(k, a) if is_connective(*k) => {
                let new: Vec<Expr> = a.iter().map(|x| self.decompose_with(x, map)).collect();
                if new.iter().zip(a.iter()).all(|(x, y)| x == y) {
                    return e.clone();
                }
                self.intern(Node::Compound(*k, new.into()))
            }
            Node::Compound(k, a) if k.is_relational() => {
                let p = Pred::of_relational(*k).expect("relational");
                self.q(p, a)
            }
            _ => {
                if let Some((p, args)) = as_applied(e) {
                    if let Some(f) = map(p) {
                        return self.decompose_with(&self.rcall_preds(&f, args), map);
                    }
                    return e.clone();
                }
                if as_predicate(e).is_some() {
                    if let Some(f) = map(e) {
                        return self.decompose_with(&f, map);
                    }
                }
                e.clone()
            }
        }
    }
    fn decompose(&self, e: &Expr) -> Expr {
        self.decompose_with(e, &|p| match as_predicate(p) {
            Some(PredRef::Builtin(p)) => composite(p).map(|ps| self.pred_or(ps, None)),
            _ => None,
        })
    }
    fn assume_cnf(&self, e: &Expr) -> Result<Cnf> {
        Ok((*super::memo::cnf(self, e, || self.assume_cnf_unmemoized(e))?).clone())
    }
    fn assume_cnf_all(&self, props: &[Expr]) -> Result<Cnf> {
        let mut cnf = Cnf::default();
        for p in props {
            cnf.extend(&self.assume_cnf(p)?);
        }
        Ok(cnf)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait CnfContextInternal {
    fn assume_cnf_unmemoized(&self, e: &Expr) -> Result<Cnf>;
}

impl CnfContextInternal for crate::Context {
    fn assume_cnf_unmemoized(&self, e: &Expr) -> Result<Cnf> {
        // Expand relationals, but NOT composite predicates. Expanding e.g.
        // integer into even|odd in an n-argument antecedent makes 2^n clauses.
        // number_facts supplies the equivalent definitions once per expression.
        let d = self.decompose_with(e, &|_| None);
        let (atoms, clauses) = self.cnf_clauses(&d)?;
        Ok(Cnf {
            clauses: clauses
                .into_iter()
                .map(|c| {
                    c.into_iter()
                        .map(|i| (atoms[i.unsigned_abs() as usize - 1].clone(), i < 0))
                        .collect()
                })
                .collect(),
        })
    }
}
