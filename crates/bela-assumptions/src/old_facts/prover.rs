//! SymPy's `Prover`: the rules a set of premises implies, in alpha form
//! (`a -> b`) or beta form (`&(a, b, ...) -> c`).
//!
//! Ported from SymPy 1.14 `sympy/core/facts.py`, Copyright (c) SymPy
//! Development Team, BSD-3-Clause.

use std::collections::HashSet;

use super::logic::{Logic, sort_by_str};

/// `(antecedent, consequent)` implications.
type Implications = Vec<(Logic, Logic)>;

/// `Prover`: given premises, proves all the rules that follow, each
/// either an alpha rule (`a -> b`, a literal implying a literal) or a beta
/// rule (`&(a, b, ...) -> c`, a join of conditions).
#[derive(Clone, Debug, Default)]
pub struct Prover {
    /// The proved rules `(premise, conclusion)`, in the order proved.
    pub proved_rules: Vec<(Logic, Logic)>,
    rules_seen: HashSet<(Logic, Logic)>,
}

impl Prover {
    /// An empty prover.
    pub fn new() -> Prover {
        Prover::default()
    }

    /// `split_alpha_beta`: the proved rules split into alpha and beta
    /// chains.
    pub fn split_alpha_beta(&self) -> (Implications, Implications) {
        let mut alpha = vec![];
        let mut beta = vec![];
        for (a, b) in &self.proved_rules {
            if matches!(a, Logic::And(_)) {
                beta.push((a.clone(), b.clone()));
            } else {
                alpha.push((a.clone(), b.clone()));
            }
        }
        (alpha, beta)
    }

    /// `process_rule(a, b)`: process the rule `a -> b`.
    pub fn process_rule(&mut self, a: Logic, b: Logic) {
        // `not a`: False, or the empty string
        let falsy = match &a {
            Logic::Bool(false) => true,
            Logic::Atom(s) => s.is_empty(),
            _ => false,
        };
        if falsy || matches!(b, Logic::Bool(_)) || matches!(a, Logic::Bool(_)) {
            return;
        }
        if !self.rules_seen.insert((a.clone(), b.clone())) {
            return;
        }
        // A detected tautology ends the processing of this rule only.
        self.process(a, b);
    }

    fn process(&mut self, a: Logic, b: Logic) {
        match &b {
            // a -> b & c    -->  a -> b  ;  a -> c
            Logic::And(bargs) => {
                let mut sorted = bargs.clone();
                sort_by_str(&mut sorted);
                for barg in sorted {
                    self.process_rule(a.clone(), barg);
                }
                return;
            }
            // a -> b | c    -->  !b & !c -> !a
            //               -->   a & !b -> c
            //               -->   a & !c -> b
            Logic::Or(bargs) => {
                let mut sorted = bargs.clone();
                sort_by_str(&mut sorted);
                // tautology:  a -> a|c|...
                if matches!(a, Logic::Atom(_)) && sorted.contains(&a) {
                    return;
                }
                self.process_rule(Logic::and(bargs.iter().map(Logic::not).collect()), a.not());
                for i in 0..sorted.len() {
                    let barg = &sorted[i];
                    let brest: Vec<Logic> = sorted[..i]
                        .iter()
                        .chain(&sorted[i + 1..])
                        .cloned()
                        .collect();
                    self.process_rule(Logic::and(vec![a.clone(), barg.not()]), Logic::or(brest));
                }
                return;
            }
            _ => {}
        }
        match &a {
            // a & b -> c    -->  irreducible: the basis of the beta network
            Logic::And(aargs) => {
                if aargs.contains(&b) {
                    return; // a & b -> a
                }
                self.proved_rules.push((a, b));
            }
            Logic::Or(aargs) => {
                if aargs.contains(&b) {
                    return; // a | b -> a
                }
                let mut sorted = aargs.clone();
                sort_by_str(&mut sorted);
                for aarg in sorted {
                    self.process_rule(aarg, b.clone());
                }
            }
            _ => {
                // both a and b are atoms
                let (nb, na) = (b.not(), a.not());
                self.proved_rules.push((a, b)); // a  -> b
                self.proved_rules.push((nb, na)); // !b -> !a
            }
        }
    }
}
