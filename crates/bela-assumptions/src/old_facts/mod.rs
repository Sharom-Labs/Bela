//! SymPy's rule-based deduction system (`sympy.core.facts`): the formulas
//! of the rules ([`Logic`]), the [`Prover`] of everything they imply, and
//! the compiler of [`FactRules`], whose tables drive forward chaining
//! (`FactKB.deduce_all_facts`).
//!
//! The engine's own assumptions use the tables pre-generated from these
//! rules (`rules.rs`); [`assumption_rules`] exposes them as a `FactRules`
//! and [`ASSUMPTION_RULES`] are the rules they come from.

mod compile;
mod logic;
mod prover;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

pub use compile::{
    FactRules, FactStore, Inconsistent, Pair, Route, apply_beta_to_alpha_route,
    deduce_alpha_implications, rules_2prereq, transitive_closure,
};
pub use logic::Logic;
pub use prover::Prover;

use crate::assume::rule_tables::{BETA_RULES, BETA_TRIGGERS, IMPLICATIONS, PREREQ};
use crate::assume::{Fact, NUM_FACTS};

/// The rules of SymPy's old-style assumptions
/// (`sympy.core.assumptions._generate_assumption_rules`).
pub const ASSUMPTION_RULES: &[&str] = &[
    "integer        ->  rational",
    "rational       ->  real",
    "rational       ->  algebraic",
    "algebraic      ->  complex",
    "transcendental ==  complex & !algebraic",
    "real           ->  hermitian",
    "imaginary      ->  complex",
    "imaginary      ->  antihermitian",
    "extended_real  ->  commutative",
    "complex        ->  commutative",
    "complex        ->  finite",
    "odd            ==  integer & !even",
    "even           ==  integer & !odd",
    "real           ->  complex",
    "extended_real  ->  real | infinite",
    "real           ==  extended_real & finite",
    "extended_real        ==  extended_negative | zero | extended_positive",
    "extended_negative    ==  extended_nonpositive & extended_nonzero",
    "extended_positive    ==  extended_nonnegative & extended_nonzero",
    "extended_nonpositive ==  extended_real & !extended_positive",
    "extended_nonnegative ==  extended_real & !extended_negative",
    "real           ==  negative | zero | positive",
    "negative       ==  nonpositive & nonzero",
    "positive       ==  nonnegative & nonzero",
    "nonpositive    ==  real & !positive",
    "nonnegative    ==  real & !negative",
    "positive       ==  extended_positive & finite",
    "negative       ==  extended_negative & finite",
    "nonpositive    ==  extended_nonpositive & finite",
    "nonnegative    ==  extended_nonnegative & finite",
    "nonzero        ==  extended_nonzero & finite",
    "zero           ->  even & finite",
    "zero           ==  extended_nonnegative & extended_nonpositive",
    "zero           ==  nonnegative & nonpositive",
    "nonzero        ->  real",
    "prime          ->  integer & positive",
    "composite      ->  integer & positive & !prime",
    "!composite     ->  !positive | !even | prime",
    "irrational     ==  real & !rational",
    "imaginary      ->  !extended_real",
    "infinite       ==  !finite",
    "noninteger     ==  extended_real & !integer",
    "extended_nonzero == extended_real & !zero",
];

/// The compiled assumption rules the engine deduces with (SymPy's
/// `_load_pre_generated_assumption_rules()`), read from its tables. `polar`
/// is no fact of the rules.
pub fn assumption_rules() -> &'static FactRules {
    static RULES: OnceLock<FactRules> = OnceLock::new();
    RULES.get_or_init(|| {
        let name = |f: Fact| f.name().to_string();
        let pair = |&(f, v): &(Fact, bool)| (name(f), v);
        let beta_rules: Vec<(BTreeSet<Pair>, Pair)> = BETA_RULES
            .iter()
            .map(|(cond, imp)| (cond.iter().map(pair).collect(), pair(imp)))
            .collect();
        let in_beta: BTreeSet<&Pair> = beta_rules.iter().flat_map(|(c, _)| c).collect();
        let mut full_implications = BTreeMap::new();
        let mut beta_triggers = BTreeMap::new();
        let mut defined_facts = BTreeSet::new();
        let mut prereq = BTreeMap::new();
        for f in Fact::ALL {
            if f == Fact::Polar {
                continue;
            }
            for v in [false, true] {
                let imp = IMPLICATIONS[f as usize][v as usize];
                let trig = BETA_TRIGGERS[f as usize][v as usize];
                let key = (name(f), v);
                // The facts SymPy's compiler keys: those with an alpha
                // chain or in a beta condition.
                if imp.is_empty() && trig.is_empty() && !in_beta.contains(&key) {
                    continue;
                }
                defined_facts.insert(name(f));
                full_implications.insert(key.clone(), imp.iter().map(pair).collect());
                beta_triggers.insert(key, trig.iter().map(|&i| i as usize).collect());
            }
            let pre = PREREQ[f as usize];
            if !pre.is_empty() {
                prereq.insert(name(f), pre.iter().map(|&g| name(g)).collect());
            }
        }
        debug_assert_eq!(Fact::ALL.len(), NUM_FACTS);
        FactRules {
            beta_rules,
            defined_facts,
            full_implications,
            beta_triggers,
            prereq,
        }
    })
}

#[cfg(test)]
mod tests;
