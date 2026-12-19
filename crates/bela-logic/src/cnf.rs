//! `sympy/assumptions/cnf.py`: the negation normal form of a Boolean
//! expression over `AND`/`OR`/`Literal` (`to_NNF`) and its clauses
//! (`distribute_AND_over_OR`, `CNF.to_CNF`).
//!
//! The clauses come out as signed indices into the atoms, sorted with
//! `ordered`, so the result does not depend on hashing; SymPy's `CNF` is a
//! set of frozensets, which iterates in hash order.
//!
//! Copyright (c) SymPy Development Team, BSD-3-Clause (ported code).
#[allow(unused_imports)]
use crate::prelude::*;

use std::collections::BTreeSet;

use crate::Result;
use crate::boolalg::combinations;
use crate::expr::{Compound, Expr, Node, Special};
use crate::hash::ExprMap;
use crate::order::{ordered, sympy_args};

/// Classify the syntactically trivial CNF constants before solver/theory
/// dispatch. An empty conjunction is true; an empty (or legacy all-zero)
/// clause is false. Nontrivial formulas still require the solver.
pub fn trivial_value(clauses: &[Vec<i64>]) -> Option<bool> {
    if clauses.iter().any(|c| c.iter().all(|&lit| lit == 0)) {
        Some(false)
    } else if clauses.is_empty() {
        Some(true)
    } else {
        None
    }
}

/// A negation normal form: SymPy's `AND`, `OR` and `Literal(lit, is_Not)`.
#[derive(Clone, Debug)]
pub enum Nnf {
    Lit(Expr, bool),
    And(Vec<Nnf>),
    Or(Vec<Nnf>),
}

impl Nnf {
    /// `~nnf`.
    pub fn negate(self) -> Nnf {
        match self {
            Nnf::Lit(e, n) => Nnf::Lit(e, !n),
            Nnf::And(a) => Nnf::Or(a.into_iter().map(Nnf::negate).collect()),
            Nnf::Or(a) => Nnf::And(a.into_iter().map(Nnf::negate).collect()),
        }
    }
}

fn kind(e: &Expr) -> Option<Compound> {
    match e.node() {
        Node::Compound(k, _) => Some(*k),
        _ => None,
    }
}

fn collect_atoms(n: &Nnf, atoms: &mut Vec<Expr>, index: &mut ExprMap<usize>) {
    match n {
        Nnf::Lit(e, _) => {
            if !index.contains_key(e) {
                index.insert(e.clone(), atoms.len());
                atoms.push(e.clone());
            }
        }
        Nnf::And(a) | Nnf::Or(a) => a.iter().for_each(|x| collect_atoms(x, atoms, index)),
    }
}

type Clauses = BTreeSet<BTreeSet<i64>>;

/// `distribute_AND_over_OR(nnf).clauses`.
fn distribute(n: &Nnf, index: &ExprMap<usize>, ids: &[i64]) -> Clauses {
    match n {
        Nnf::Lit(e, neg) => {
            let id = ids[index[e]];
            BTreeSet::from([BTreeSet::from([if *neg { -id } else { id }])])
        }
        Nnf::Or(a) => {
            let mut parts = a.iter().map(|x| distribute(x, index, ids));
            let Some(mut acc) = parts.next() else {
                // The empty disjunction is false: one empty clause.
                return BTreeSet::from([BTreeSet::new()]);
            };
            for p in parts {
                let mut next = Clauses::new();
                for x in &acc {
                    for y in &p {
                        next.insert(x.union(y).copied().collect());
                    }
                }
                acc = next;
            }
            acc
        }
        Nnf::And(a) => a.iter().flat_map(|x| distribute(x, index, ids)).collect(),
    }
}

#[cfg(test)]
mod tests {
    use crate::boolalg::combinations;
    #[allow(unused_imports)]
    use crate::prelude::*;

    #[test]
    fn truth_constants_and_empty_clause_identities() {
        crate::test_support::install_subsystems();
        use crate::Context;
        let c = Context::new();
        let (atoms, clauses) = c.cnf_clauses(&c.boolean(true)).unwrap();
        assert!(atoms.is_empty());
        assert!(clauses.is_empty());
        let (atoms, clauses) = c.cnf_clauses(&c.boolean(false)).unwrap();
        assert!(atoms.is_empty());
        assert_eq!(clauses, vec![Vec::<i64>::new()]);
        use crate::sat::dpll2::SatSolver;
        for nvars in [0, 3] {
            assert!(
                SatSolver::new(clauses.clone(), nvars, None)
                    .next_model()
                    .is_none()
            );
        }
        let mut solver = SatSolver::new(vec![], 0, None);
        assert_eq!(solver.next_model(), Some(vec![]));
        assert_eq!(solver.next_model(), None);
        assert_eq!(super::trivial_value(&[]), Some(true));
        assert_eq!(super::trivial_value(&[vec![]]), Some(false));
        assert_eq!(super::trivial_value(&[vec![0]]), Some(false));
        assert_eq!(super::trivial_value(&[vec![0, 1]]), None);
        assert_eq!(
            SatSolver::new(vec![vec![0, 1]], 1, None).next_model(),
            Some(vec![1])
        );
    }

    #[test]
    fn combos() {
        crate::test_support::install_subsystems();
        assert_eq!(combinations(3, 2), vec![vec![0, 1], vec![0, 2], vec![1, 2]]);
        assert_eq!(combinations(2, 0), vec![Vec::<usize>::new()]);
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait CnfContext {
    /// `to_NNF(expr)` (with no composite predicates).
    fn cnf_nnf(&self, e: &Expr) -> Result<Nnf>;
    /// `CNF.to_CNF(expr)`: the atoms, sorted with `ordered`, and the clauses
    /// as sets of signed 1-based indices into them (a negative index is a
    /// negated atom).
    fn cnf_clauses(&self, e: &Expr) -> Result<(Vec<Expr>, Vec<Vec<i64>>)>;
}

impl CnfContext for crate::Context {
    fn cnf_nnf(&self, e: &Expr) -> Result<Nnf> {
        // Constants are identities of the Boolean operations, not variables
        // that a SAT model can assign the opposite truth value.
        match e.node() {
            Node::Special(Special::True) => return Ok(Nnf::And(vec![])),
            Node::Special(Special::False) => return Ok(Nnf::Or(vec![])),
            _ => {}
        }
        let args = sympy_args(e);
        let nnfs =
            |xs: &[Expr]| -> Result<Vec<Nnf>> { xs.iter().map(|x| self.cnf_nnf(x)).collect() };
        let parity = |args: &[Expr]| -> Result<Nnf> {
            // Xor: one clause per even-sized set of negated arguments.
            let base = nnfs(args)?;
            let mut cnfs = vec![];
            for i in (0..=args.len()).step_by(2) {
                for neg in combinations(args.len(), i) {
                    let clause = base
                        .iter()
                        .enumerate()
                        .map(|(j, s)| {
                            if neg.contains(&j) {
                                s.clone().negate()
                            } else {
                                s.clone()
                            }
                        })
                        .collect();
                    cnfs.push(Nnf::Or(clause));
                }
            }
            Ok(Nnf::And(cnfs))
        };
        Ok(match kind(e) {
            Some(Compound::Not) => self.cnf_nnf(&args[0])?.negate(),
            Some(Compound::Or) => Nnf::Or(nnfs(&args)?),
            Some(Compound::And) => Nnf::And(nnfs(&args)?),
            Some(Compound::Nand) => Nnf::And(nnfs(&args)?).negate(),
            Some(Compound::Nor) => Nnf::Or(nnfs(&args)?).negate(),
            Some(Compound::Xor) => parity(&args)?,
            Some(Compound::Xnor) => parity(&args)?.negate(),
            Some(Compound::Implies) => {
                let l = self.cnf_nnf(&args[0])?;
                let r = self.cnf_nnf(&args[1])?;
                Nnf::Or(vec![l.negate(), r])
            }
            Some(Compound::Equivalent) => {
                let mut cnfs = vec![];
                for (i, a) in args.iter().enumerate() {
                    let b = args.get(i + 1).unwrap_or(&args[0]);
                    let a = self.cnf_nnf(a)?;
                    let b = self.cnf_nnf(b)?;
                    cnfs.push(Nnf::Or(vec![a.negate(), b]));
                }
                Nnf::And(cnfs)
            }
            Some(Compound::ITE) => {
                let l = self.cnf_nnf(&args[0])?;
                let m = self.cnf_nnf(&args[1])?;
                let r = self.cnf_nnf(&args[2])?;
                Nnf::And(vec![
                    Nnf::Or(vec![l.clone().negate(), m]),
                    Nnf::Or(vec![l, r]),
                ])
            }
            _ => Nnf::Lit(e.clone(), false),
        })
    }
    fn cnf_clauses(&self, e: &Expr) -> Result<(Vec<Expr>, Vec<Vec<i64>>)> {
        let nnf = self.cnf_nnf(e)?;
        let mut atoms: Vec<Expr> = vec![];
        let mut index: ExprMap<usize> = ExprMap::default();
        collect_atoms(&nnf, &mut atoms, &mut index);
        let mut sorted = atoms.clone();
        ordered(&mut sorted);
        let rank: ExprMap<i64> = sorted
            .iter()
            .enumerate()
            .map(|(i, a)| (a.clone(), i as i64 + 1))
            .collect();
        let ids: Vec<i64> = atoms.iter().map(|a| rank[a]).collect();
        let cnf = distribute(&nnf, &index, &ids);
        Ok((
            sorted,
            cnf.into_iter().map(|c| c.into_iter().collect()).collect(),
        ))
    }
}
