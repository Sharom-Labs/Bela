//! `sympy/assumptions/facts.py` and the tables of `ask_generated.py`: the
//! known facts between the unary predicates, their clauses over the bare
//! predicates, and the single-fact lookup (what each predicate implies and
//! rejects).
//!
//! SymPy generates `ask_generated.py` from the facts; bela also generates
//! these fixed tables ahead of time. Tests independently derive them using
//! the definitions and SAT solver below, rather than charging every fresh
//! process thousands of SAT queries on its first assumptions call.
//!
//! Copyright (c) SymPy Development Team, BSD-3-Clause (ported code).
#[allow(unused_imports)]
use crate::prelude::*;

use std::collections::BTreeSet;
use std::sync::OnceLock;

use super::generated_facts;
use crate::Result;
use crate::expr::Expr;
use crate::predicate::Pred;
use bela_logic::sat::dpll2::SatSolver;

/// A clause over the bare predicates: `(predicate, negated)`.
pub type PredClause = BTreeSet<(Pred, bool)>;

/// Which group of facts.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Facts {
    /// `get_known_facts`: numbers and matrices.
    All,
    Number,
    Matrix,
}

thread_local! {
    static PUBLIC_FORMULAS: crate::build::memo::Memo<Facts, Result<Expr>> = Default::default();
}

pub(crate) fn clear_public_formulas() {
    crate::build::memo::clear(&PUBLIC_FORMULAS);
}

/// The unary predicates, the keys of `get_known_facts_dict`
/// (`get_known_facts_keys`).
pub fn unary_preds() -> impl Iterator<Item = Pred> {
    Pred::ALL.iter().copied().filter(|p| !p.is_binary())
}

struct Tables {
    all: Vec<PredClause>,
    number: Vec<PredClause>,
    matrix: Vec<PredClause>,
    lookup: Vec<(Pred, Vec<Pred>, Vec<Pred>)>,
}

fn tables() -> &'static Tables {
    static T: OnceLock<Tables> = OnceLock::new();
    T.get_or_init(|| {
        let clauses = |rows: &[&[(Pred, bool)]]| {
            rows.iter()
                .map(|row| row.iter().copied().collect())
                .collect()
        };
        Tables {
            all: clauses(generated_facts::ALL),
            number: clauses(generated_facts::NUMBER),
            matrix: clauses(generated_facts::MATRIX),
            lookup: generated_facts::LOOKUP
                .iter()
                .map(|&(p, implied, rejected)| (p, implied.to_vec(), rejected.to_vec()))
                .collect(),
        }
    })
}

/// `get_all_known_facts()`, `get_all_known_number_facts()` and
/// `get_all_known_matrix_facts()`: the clauses of the facts over the bare
/// predicates.
pub fn known_clauses(which: Facts) -> &'static [PredClause] {
    let t = tables();
    match which {
        Facts::All => &t.all,
        Facts::Number => &t.number,
        Facts::Matrix => &t.matrix,
    }
}

/// The generated clauses of `get_known_facts()` exactly as the engine runs
/// them, each a disjunction of `(predicate, negated)` literals.
pub fn ask_fact_clauses() -> &'static [&'static [(Pred, bool)]] {
    generated_facts::ALL
}

/// `get_known_facts_dict()`: for each unary predicate, the predicates it
/// implies (itself included) and those it rejects.
pub fn known_facts_dict() -> &'static [(Pred, Vec<Pred>, Vec<Pred>)] {
    &tables().lookup
}

/// The implied and rejected predicates of `p`, from `known_facts_dict`.
pub fn lookup(p: Pred) -> Option<(&'static [Pred], &'static [Pred])> {
    known_facts_dict()
        .iter()
        .find(|(k, _, _)| *k == p)
        .map(|(_, i, r)| (i.as_slice(), r.as_slice()))
}

/// Whether `clauses` plus the unit clauses `units` have a model.
fn satisfiable(clauses: &[Vec<i64>], nvars: usize, units: &[i64]) -> bool {
    let mut cs: Vec<Vec<i64>> = clauses.to_vec();
    cs.extend(units.iter().map(|&u| vec![u]));
    SatSolver::new(cs, nvars, None).next_model().is_some()
}

/// `ask_full_inference(proposition, assumptions, known_facts_cnf)` for a
/// literal proposition and assumption: `Some(false)` when they are
/// inconsistent with the facts, `Some(true)` when the facts and the
/// assumption imply the proposition, else `None`.
pub fn ask_full_inference(
    clauses: &[Vec<i64>],
    nvars: usize,
    proposition: i64,
    assumption: i64,
) -> Option<bool> {
    if !satisfiable(clauses, nvars, &[assumption, proposition]) {
        return Some(false);
    }
    if !satisfiable(clauses, nvars, &[assumption, -proposition]) {
        return Some(true);
    }
    None
}

/// `single_fact_lookup(keys, known_facts_cnf)` on encoded clauses: for
/// each key (a variable of the clauses), the indices into `keys` of the
/// keys it implies (itself included) and of those it rejects.
pub fn single_fact_lookup(
    clauses: &[Vec<i64>],
    nvars: usize,
    keys: &[i64],
) -> Vec<(Vec<usize>, Vec<usize>)> {
    keys.iter()
        .enumerate()
        .map(|(i, &key)| {
            let mut implied = vec![i];
            let mut rejected = vec![];
            for (j, &other) in keys.iter().enumerate() {
                if other == key {
                    continue;
                }
                if ask_full_inference(clauses, nvars, other, key) == Some(true) {
                    implied.push(j);
                }
                if ask_full_inference(clauses, nvars, -other, key) == Some(true) {
                    rejected.push(j);
                }
            }
            (implied, rejected)
        })
        .collect()
}

#[cfg(test)]
#[path = "facts/tests.rs"]
mod tests;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait FactsContext {
    /// `Exclusive(*args)`: at most one of them holds.
    fn exclusive(&self, args: &[Expr]) -> Result<Expr>;
    /// Number theory used by SAT, including composite-predicate definitions.
    fn number_facts(&self, x: &Expr) -> Result<Expr>;
    /// The public SymPy formula does not include the SAT-only definitions.
    fn public_number_facts(&self, x: &Expr) -> Result<Expr>;
    /// The composite-predicate definitions alone (`Q.integer(x) <=>
    /// Q.even(x) | Q.odd(x)`, ...): what SymPy's `CNF.to_CNF` substitutes
    /// eagerly, also when no known facts are used.
    fn composite_definitions(&self, x: &Expr) -> Result<Expr>;
    /// `get_matrix_facts(x)`.
    fn matrix_facts(&self, x: &Expr) -> Result<Expr>;
    /// Cached public formulas for the adopted atomic-CNF representation.
    /// Include the explicit composite equivalences, as before table migration:
    /// without them the atomic formulas and generated tables disagree.
    fn public_known_facts(&self, which: Facts, x: &Expr) -> Result<Expr>;
    /// `get_known_facts(x)` and the number and matrix parts.
    fn known_facts(&self, which: Facts, x: &Expr) -> Result<Expr>;
    /// `single_fact_lookup(keys, fact)`: for each key, the indices of the
    /// keys it implies and of those it rejects. As SymPy's
    /// `ask_full_inference` goes through `satisfiable`, the fact and the
    /// keys are CNFs. Composite predicate definitions are in the fact theory.
    fn single_fact_lookup_exprs(
        &self,
        keys: &[Expr],
        fact: &Expr,
    ) -> Result<Vec<(Vec<usize>, Vec<usize>)>>;
}

impl FactsContext for crate::Context {
    fn exclusive(&self, args: &[Expr]) -> Result<Expr> {
        let mut parts = vec![];
        for i in 0..args.len() {
            for j in i + 1..args.len() {
                parts.push(self.not(&self.and_(vec![args[i].clone(), args[j].clone()])?)?);
            }
        }
        self.and_(parts)
    }
    fn number_facts(&self, x: &Expr) -> Result<Expr> {
        self.number_facts_with_definitions(x, true)
    }
    fn public_number_facts(&self, x: &Expr) -> Result<Expr> {
        self.number_facts_with_definitions(x, false)
    }
    fn composite_definitions(&self, x: &Expr) -> Result<Expr> {
        let mut facts = vec![];
        for p in super::cnf::COMPOSITES {
            let parts = super::cnf::composite(p).expect("composite predicate");
            facts.push(self.equivalent(vec![
                self.q(p, std::slice::from_ref(x)),
                self.pred_or(parts, Some(std::slice::from_ref(x))),
            ])?);
        }
        self.and_(facts)
    }
    fn matrix_facts(&self, x: &Expr) -> Result<Expr> {
        use Pred::*;
        let q = |p: Pred| self.q(p, std::slice::from_ref(x));
        let imp = |a: Expr, b: Expr| self.implies(&a, &b);
        let facts = vec![
            imp(q(Orthogonal), q(PositiveDefinite))?,
            imp(q(Orthogonal), q(Unitary))?,
            imp(self.and_(vec![q(Unitary), q(RealElements)])?, q(Orthogonal))?,
            imp(q(Unitary), q(Normal))?,
            imp(q(Unitary), q(Invertible))?,
            imp(q(Normal), q(Square))?,
            imp(q(Diagonal), q(Normal))?,
            imp(q(PositiveDefinite), q(Invertible))?,
            imp(q(Diagonal), q(UpperTriangular))?,
            imp(q(Diagonal), q(LowerTriangular))?,
            imp(q(LowerTriangular), q(Triangular))?,
            imp(q(UpperTriangular), q(Triangular))?,
            imp(
                q(Triangular),
                self.or_(vec![q(UpperTriangular), q(LowerTriangular)])?,
            )?,
            imp(
                self.and_(vec![q(UpperTriangular), q(LowerTriangular)])?,
                q(Diagonal),
            )?,
            imp(q(Diagonal), q(Symmetric))?,
            imp(q(UnitTriangular), q(Triangular))?,
            imp(q(Invertible), q(FullRank))?,
            imp(q(Invertible), q(Square))?,
            imp(q(Symmetric), q(Square))?,
            imp(self.and_(vec![q(FullRank), q(Square)])?, q(Invertible))?,
            self.equivalent(vec![q(Invertible), self.not(&q(Singular))?])?,
            imp(q(IntegerElements), q(RealElements))?,
            imp(q(RealElements), q(ComplexElements))?,
        ];
        self.and_(facts)
    }
    fn public_known_facts(&self, which: Facts, x: &Expr) -> Result<Expr> {
        super::install();
        crate::build::memo::memoized_if(
            &PUBLIC_FORMULAS,
            1000,
            self,
            x,
            which,
            || self.known_facts(which, x),
            Result::is_ok,
        )
    }
    fn known_facts(&self, which: Facts, x: &Expr) -> Result<Expr> {
        match which {
            Facts::All => self.and_(vec![self.number_facts(x)?, self.matrix_facts(x)?]),
            Facts::Number => self.number_facts(x),
            Facts::Matrix => self.matrix_facts(x),
        }
    }
    fn single_fact_lookup_exprs(
        &self,
        keys: &[Expr],
        fact: &Expr,
    ) -> Result<Vec<(Vec<usize>, Vec<usize>)>> {
        use super::cnf::{Cnf, Encoded};
        let base = Encoded::from_cnf(&self.assume_cnf(fact)?);
        let mut pos: Vec<Cnf> = vec![];
        let mut neg: Vec<Cnf> = vec![];
        for k in keys {
            pos.push(self.assume_cnf(k)?);
            neg.push(self.assume_cnf(&self.not(k)?)?);
        }
        let sat = |a: &Cnf, b: &Cnf| -> bool {
            let mut e = base.clone();
            e.add_cnf(a);
            e.add_cnf(b);
            e.satisfiable()
        };
        // ask_full_inference(prop, assumption) is True
        let implies = |p: &Cnf, np: &Cnf, a: &Cnf| sat(a, p) && !sat(a, np);
        let mut out = vec![];
        for (i, key) in keys.iter().enumerate() {
            let mut implied = vec![i];
            let mut rejected = vec![];
            for (j, other) in keys.iter().enumerate() {
                if other == key {
                    continue;
                }
                if implies(&pos[j], &neg[j], &pos[i]) {
                    implied.push(j);
                }
                if implies(&neg[j], &pos[j], &pos[i]) {
                    rejected.push(j);
                }
            }
            out.push((implied, rejected));
        }
        Ok(out)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait FactsContextInternal {
    fn and_(&self, a: Vec<Expr>) -> Result<Expr>;
    fn or_(&self, a: Vec<Expr>) -> Result<Expr>;
    fn number_facts_with_definitions(&self, x: &Expr, definitions: bool) -> Result<Expr>;
}

impl FactsContextInternal for crate::Context {
    fn and_(&self, a: Vec<Expr>) -> Result<Expr> {
        self.and_or(true, a)
    }
    fn or_(&self, a: Vec<Expr>) -> Result<Expr> {
        self.and_or(false, a)
    }
    fn number_facts_with_definitions(&self, x: &Expr, definitions: bool) -> Result<Expr> {
        use Pred::*;
        let q = |p: Pred| self.q(p, std::slice::from_ref(x));
        let not = |e: Expr| self.not(&e);
        let mut facts = vec![];
        // #27492: definitions are theory clauses, not eager substitutions in
        // every query/class fact. This preserves all their logical meanings.
        if definitions {
            for p in super::cnf::COMPOSITES {
                let parts = super::cnf::composite(p).expect("composite predicate");
                facts.push(self.equivalent(vec![
                    q(p),
                    self.pred_or(parts, Some(std::slice::from_ref(x))),
                ])?);
            }
        }
        facts.extend([
            // primitive predicates for extended real exclude each other.
            self.exclusive(&[
                q(NegativeInfinite),
                q(Negative),
                q(Zero),
                q(Positive),
                q(PositiveInfinite),
            ])?,
            // build complex plane
            self.exclusive(&[q(Real), q(Imaginary)])?,
            self.implies(&self.or_(vec![q(Real), q(Imaginary)])?, &q(Complex))?,
            // other subsets of complex
            self.exclusive(&[q(Transcendental), q(Algebraic)])?,
            self.equivalent(vec![q(Real), self.or_(vec![q(Rational), q(Irrational)])?])?,
            self.exclusive(&[q(Irrational), q(Rational)])?,
            self.implies(&q(Rational), &q(Algebraic))?,
            // integers
            self.exclusive(&[q(Even), q(Odd)])?,
            self.implies(&q(Integer), &q(Rational))?,
            self.implies(&q(Zero), &q(Even))?,
            self.exclusive(&[q(Composite), q(Prime)])?,
            self.implies(
                &self.or_(vec![q(Composite), q(Prime)])?,
                &self.and_(vec![q(Integer), q(Positive)])?,
            )?,
            self.implies(
                &self.and_(vec![q(Even), q(Positive), not(q(Prime))?])?,
                &q(Composite),
            )?,
            // hermitian and antihermitian
            self.implies(&q(Real), &q(Hermitian))?,
            self.implies(&q(Imaginary), &q(Antihermitian))?,
            self.implies(&q(Zero), &self.or_(vec![q(Hermitian), q(Antihermitian)])?)?,
            // define finity and infinity, and build extended real line
            self.exclusive(&[q(Infinite), q(Finite)])?,
            self.implies(&q(Complex), &q(Finite))?,
            self.implies(
                &self.or_(vec![q(NegativeInfinite), q(PositiveInfinite)])?,
                &q(Infinite),
            )?,
            // commutativity
            self.implies(&self.or_(vec![q(Finite), q(Infinite)])?, &q(Commutative))?,
        ]);
        self.and_(facts)
    }
}
