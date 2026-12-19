//! `sympy/logic/algorithms/dpll2.py`: DPLL with watched literals and the
//! VSIDS heuristic, on clauses of integer literals.
//!
//! [`SatSolver::next_model`] replays SymPy's `_find_model` generator one
//! model at a time, so the models come in SymPy's order. An optional
//! [`Theory`] (the LRA solver) vets each propositional model.
//!
//! Copyright (c) SymPy Development Team, BSD-3-Clause (ported code).
#[allow(unused_imports)]
use crate::prelude::*;

use std::cmp::{Ordering, Reverse};
use std::collections::{BinaryHeap, HashMap};

use bela_sets::pyset::PySet;
use bela_sets::pyset::int_hash;

/// A theory checked against each propositional model (SymPy's
/// `lra_theory` argument).
pub trait Theory {
    /// `assert_lit(enc_var)`: `Some((false, conflict))` on a conflict.
    fn assert_lit(&mut self, lit: i64) -> Option<(bool, Vec<i64>)>;
    /// `check()`: `(true, _)` when the asserted bounds are consistent, else
    /// `(false, conflict clause)`.
    fn check(&mut self) -> (bool, Vec<i64>);
    /// `reset_bounds()`.
    fn reset_bounds(&mut self);
}

/// A VSIDS score: a float ordered totally.
#[derive(Clone, Copy, PartialEq)]
struct Score(f64);

impl Eq for Score {}

impl PartialOrd for Score {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Score {
    fn cmp(&self, other: &Self) -> Ordering {
        self.0.total_cmp(&other.0)
    }
}

/// A Python `set` of ints (`var_settings`): its iteration order, after
/// the adds and removes of the search, gives the model's key order.
#[derive(Default, Clone)]
struct LitSet(PySet<i64>);

impl LitSet {
    fn contains(&self, l: i64) -> bool {
        self.0.contains(&l, int_hash(l))
    }

    fn add(&mut self, l: i64) {
        self.0.add(l, int_hash(l));
    }

    fn remove(&mut self, l: i64) {
        self.0.discard(&l, int_hash(l));
    }

    fn items(&self) -> Vec<i64> {
        self.0.iter().copied().collect()
    }
}

/// A Python `set` of clause indices (a literal's sentinels).
type IndexSet = PySet<usize>;

/// One decision level: its decision literal and the literals it set.
struct Level {
    decision: i64,
    var_settings: Vec<i64>,
    flipped: bool,
}

impl Level {
    fn new(decision: i64, flipped: bool) -> Self {
        Level {
            decision,
            var_settings: Vec::new(),
            flipped,
        }
    }
}

/// SymPy's `SATSolver`, with VSIDS and no clause learning.
pub struct SatSolver {
    clauses: Vec<Vec<i64>>,
    sentinels: HashMap<i64, IndexSet>,
    occurrence_count: HashMap<i64, i64>,
    variable_set: Vec<bool>,
    var_settings: LitSet,
    unit_prop_queue: Vec<i64>,
    is_unsatisfied: bool,
    levels: Vec<Level>,
    lit_heap: BinaryHeap<Reverse<(Score, i64)>>,
    lit_scores: HashMap<i64, f64>,
    num_decisions: usize,
    num_learned_clauses: usize,
    flip_var: bool,
    started: bool,
    after_yield: bool,
    done: bool,
    theory: Option<Box<dyn Theory + Send + Sync>>,
}

impl SatSolver {
    /// `SATSolver(clauses, variables, set())` for `variables` `1..=nvars`;
    /// each clause lists its literals in Python's iteration order.
    pub fn new(
        clauses: Vec<Vec<i64>>,
        nvars: usize,
        theory: Option<Box<dyn Theory + Send + Sync>>,
    ) -> Self {
        Self::build(clauses, nvars, theory, true)
    }

    fn build(
        clauses: Vec<Vec<i64>>,
        nvars: usize,
        theory: Option<Box<dyn Theory + Send + Sync>>,
        strip_false: bool,
    ) -> Self {
        let mut s = SatSolver {
            clauses: Vec::new(),
            sentinels: HashMap::new(),
            occurrence_count: HashMap::new(),
            variable_set: vec![false; nvars + 1],
            var_settings: LitSet::default(),
            unit_prop_queue: Vec::new(),
            is_unsatisfied: false,
            levels: vec![Level::new(0, false)],
            lit_heap: BinaryHeap::new(),
            lit_scores: HashMap::new(),
            num_decisions: 0,
            num_learned_clauses: 0,
            flip_var: false,
            started: false,
            after_yield: false,
            done: false,
            theory,
        };
        s.initialize_clauses(clauses, strip_false);
        s.vsids_init();
        s
    }

    fn initialize_clauses(&mut self, mut clauses: Vec<Vec<i64>>, strip_false: bool) {
        // Legacy EncodedCNF uses 0 for false, not a propositional variable.
        if strip_false {
            for clause in &mut clauses {
                clause.retain(|&lit| lit != 0);
            }
        }
        self.clauses = clauses;
        for (i, clause) in self.clauses.iter().enumerate() {
            if clause.is_empty() {
                // An empty disjunction is false, even with no variables.
                self.is_unsatisfied = true;
                continue;
            }
            if clause.len() == 1 {
                self.unit_prop_queue.push(clause[0]);
                continue;
            }
            let (Some(&first), Some(&last)) = (clause.first(), clause.last()) else {
                continue;
            };
            self.sentinels.entry(first).or_default().add(i, i as u64);
            self.sentinels.entry(last).or_default().add(i, i as u64);
            for &lit in clause {
                *self.occurrence_count.entry(lit).or_default() += 1;
            }
        }
    }

    fn current(&self) -> &Level {
        self.levels.last().expect("the base level")
    }

    fn current_mut(&mut self) -> &mut Level {
        self.levels.last_mut().expect("the base level")
    }

    fn set(&self, lit: i64) -> bool {
        self.variable_set
            .get(lit.unsigned_abs() as usize)
            .copied()
            .unwrap_or(false)
    }

    fn set_var(&mut self, lit: i64, value: bool) {
        let v = lit.unsigned_abs() as usize;
        if v >= self.variable_set.len() {
            self.variable_set.resize(v + 1, false);
        }
        self.variable_set[v] = value;
    }

    /// The current model's literals, in the order Python iterates
    /// `var_settings`.
    fn model(&self) -> Vec<i64> {
        self.var_settings.items()
    }

    /// The next model of `_find_model`, or `None` when there are no more.
    pub fn next_model(&mut self) -> Option<Vec<i64>> {
        if self.done {
            return None;
        }
        if !self.started {
            self.started = true;
            self.simplify();
            if self.is_unsatisfied {
                self.done = true;
                return None;
            }
        } else if self.after_yield {
            self.after_yield = false;
            if !self.backtrack_to_flip() {
                self.done = true;
                return None;
            }
        }
        loop {
            let lit = if self.flip_var {
                self.flip_var = false;
                self.current().decision
            } else {
                let lit = self.vsids_calculate();
                self.num_decisions += 1;
                if lit == 0 {
                    let conflict = self.theory_conflict();
                    match conflict {
                        None => {
                            self.after_yield = true;
                            return Some(self.model());
                        }
                        Some(cls) => {
                            self.simple_add_learned_clause(cls.clone());
                            while self.levels.len() > 1
                                && !self
                                    .current()
                                    .var_settings
                                    .iter()
                                    .any(|l| cls.contains(&-l))
                            {
                                self.undo();
                            }
                            if !self.backtrack_to_flip() {
                                self.done = true;
                                return None;
                            }
                            continue;
                        }
                    }
                }
                self.levels.push(Level::new(lit, false));
                lit
            };
            self.assign_literal(lit);
            self.simplify();
            if self.is_unsatisfied {
                self.is_unsatisfied = false;
                while self.current().flipped {
                    self.undo();
                    if self.levels.len() == 1 {
                        self.done = true;
                        return None;
                    }
                }
                let flip = -self.current().decision;
                self.undo();
                self.levels.push(Level::new(flip, true));
                self.flip_var = true;
            }
        }
    }

    /// After a model: unroll the flipped levels and flip the latest
    /// decision. `false` when the search is over.
    fn backtrack_to_flip(&mut self) -> bool {
        while self.current().flipped {
            self.undo();
        }
        if self.levels.len() == 1 {
            return false;
        }
        let flip = -self.current().decision;
        self.undo();
        self.levels.push(Level::new(flip, true));
        self.flip_var = true;
        true
    }

    /// Check the model against the theory: `None` when it holds (or there
    /// is no theory), else the conflict clause.
    fn theory_conflict(&mut self) -> Option<Vec<i64>> {
        let lits = self.var_settings.items();
        let theory = self.theory.as_mut()?;
        let mut res = None;
        for lit in lits {
            res = theory.assert_lit(lit);
            if res.is_some() {
                break;
            }
        }
        let (sat, cls) = theory.check();
        // SymPy overwrites the assert_lit result with check()'s.
        let _ = res;
        theory.reset_bounds();
        if sat { None } else { Some(cls) }
    }

    fn clause_sat(&self, cls: usize) -> bool {
        self.clauses[cls]
            .iter()
            .any(|&l| self.var_settings.contains(l))
    }

    fn is_sentinel(&self, lit: i64, cls: usize) -> bool {
        self.sentinels
            .get(&lit)
            .is_some_and(|s| s.contains(&cls, cls as u64))
    }

    fn assign_literal(&mut self, lit: i64) {
        self.var_settings.add(lit);
        let level = &mut self.current_mut().var_settings;
        if !level.contains(&lit) {
            level.push(lit);
        }
        self.set_var(lit, true);
        let watching: Vec<usize> = self
            .sentinels
            .entry(-lit)
            .or_default()
            .iter()
            .copied()
            .collect();
        for cls in watching {
            if self.clause_sat(cls) {
                continue;
            }
            let mut other_sentinel = None;
            for idx in 0..self.clauses[cls].len() {
                let newlit = self.clauses[cls][idx];
                if newlit == -lit {
                    continue;
                }
                if self.is_sentinel(newlit, cls) {
                    other_sentinel = Some(newlit);
                } else if !self.set(newlit) {
                    if let Some(s) = self.sentinels.get_mut(&-lit) {
                        s.discard(&cls, cls as u64);
                    }
                    self.sentinels
                        .entry(newlit)
                        .or_default()
                        .add(cls, cls as u64);
                    other_sentinel = None;
                    break;
                }
            }
            // `if other_sentinel:` (a literal 0 is falsy).
            if let Some(o) = other_sentinel.filter(|&o| o != 0) {
                self.unit_prop_queue.push(o);
            }
        }
    }

    fn undo(&mut self) {
        let level = self.levels.pop().expect("a level to undo");
        for &lit in &level.var_settings {
            self.var_settings.remove(lit);
            self.vsids_lit_unset(lit);
            self.set_var(lit, false);
        }
    }

    fn simplify(&mut self) {
        while self.unit_prop() {}
    }

    fn unit_prop(&mut self) -> bool {
        let result = !self.unit_prop_queue.is_empty();
        while let Some(next) = self.unit_prop_queue.pop() {
            if self.var_settings.contains(-next) {
                self.is_unsatisfied = true;
                self.unit_prop_queue.clear();
                return false;
            }
            self.assign_literal(next);
        }
        result
    }

    fn score(&self, lit: i64) -> f64 {
        self.lit_scores.get(&lit).copied().unwrap_or(0.0)
    }

    fn vsids_init(&mut self) {
        for var in 1..self.variable_set.len() as i64 {
            for lit in [var, -var] {
                let s = -(self.occurrence_count.get(&lit).copied().unwrap_or(0) as f64);
                self.lit_scores.insert(lit, s);
                self.lit_heap.push(Reverse((Score(s), lit)));
            }
        }
    }

    fn vsids_calculate(&mut self) -> i64 {
        loop {
            let Some(Reverse((_, lit))) = self.lit_heap.peek().copied() else {
                return 0;
            };
            if !self.set(lit) {
                break;
            }
            self.lit_heap.pop();
        }
        self.lit_heap.pop().map_or(0, |Reverse((_, l))| l)
    }

    fn vsids_lit_unset(&mut self, lit: i64) {
        let var = lit.abs();
        for l in [var, -var] {
            let s = self.score(l);
            self.lit_heap.push(Reverse((Score(s), l)));
        }
    }

    fn simple_add_learned_clause(&mut self, cls: Vec<i64>) {
        let n = self.clauses.len();
        for &lit in &cls {
            *self.occurrence_count.entry(lit).or_default() += 1;
        }
        if let (Some(&first), Some(&last)) = (cls.first(), cls.last()) {
            self.sentinels.entry(first).or_default().add(n, n as u64);
            self.sentinels.entry(last).or_default().add(n, n as u64);
        }
        // _vsids_clause_added
        self.num_learned_clauses += 1;
        for &lit in &cls {
            *self.lit_scores.entry(lit).or_default() += 1.0;
        }
        self.clauses.push(cls);
    }
}

#[cfg(test)]
mod tests {
    use super::SatSolver;

    fn all(clauses: Vec<Vec<i64>>, n: usize) -> Vec<Vec<i64>> {
        let mut s = SatSolver::new(clauses, n, None);
        std::iter::from_fn(|| s.next_model()).collect()
    }

    #[test]
    fn unsat() {
        crate::test_support::install_subsystems();
        assert!(all(vec![vec![1], vec![-1]], 1).is_empty());
    }
}
