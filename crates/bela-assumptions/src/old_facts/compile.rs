//! The rule compiler of `sympy.core.facts`: the alpha network (the
//! transitive closure of literal implications) extended statically by the
//! beta rules, and the routing tables `FactRules` keeps for inference.
//!
//! Ported from SymPy 1.14 `sympy/core/facts.py`, Copyright (c) SymPy
//! Development Team, BSD-3-Clause.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use super::logic::Logic;
use super::prover::Prover;
use crate::Error;

/// A fact with its value, as `('real', True)`.
pub type Pair = (String, bool);

/// Python's `repr` of a formula: a fact name quoted, as `'a'`.
pub(crate) fn logic_repr(l: &Logic) -> String {
    match l {
        Logic::Atom(s) => py_str_repr(s),
        l => l.to_string(),
    }
}

/// Python's `repr` of a str.
pub(crate) fn py_str_repr(s: &str) -> String {
    if s.contains('\'') && !s.contains('"') {
        format!("\"{s}\"")
    } else {
        format!("'{}'", s.replace('\\', "\\\\").replace('\'', "\\'"))
    }
}

/// `transitive_closure(implications)`: Warshall's algorithm over the
/// implication pairs.
pub fn transitive_closure(implications: &[(Logic, Logic)]) -> BTreeSet<(Logic, Logic)> {
    let mut literals: Vec<Logic> = vec![];
    let mut index: HashMap<Logic, usize> = HashMap::new();
    for (a, b) in implications {
        for x in [a, b] {
            if !index.contains_key(x) {
                index.insert(x.clone(), literals.len());
                literals.push(x.clone());
            }
        }
    }
    let n = literals.len();
    let words = n.div_ceil(64);
    let mut rel = vec![0u64; n * words];
    for (a, b) in implications {
        let (i, j) = (index[a], index[b]);
        rel[i * words + j / 64] |= 1 << (j % 64);
    }
    for k in 0..n {
        for i in 0..n {
            if rel[i * words + k / 64] >> (k % 64) & 1 == 1 {
                for w in 0..words {
                    let v = rel[k * words + w];
                    rel[i * words + w] |= v;
                }
            }
        }
    }
    let mut out = BTreeSet::new();
    for i in 0..n {
        for j in 0..n {
            if rel[i * words + j / 64] >> (j % 64) & 1 == 1 {
                out.insert((literals[i].clone(), literals[j].clone()));
            }
        }
    }
    out
}

/// `deduce_alpha_implications(implications)`: every implication that
/// follows from `implications` (and their contrapositives), as
/// `{a: {b, c, ...}}`. Inconsistent implications (`a -> !a`) are a
/// `ValueError`.
pub fn deduce_alpha_implications(
    implications: &[(Logic, Logic)],
) -> crate::Result<BTreeMap<Logic, BTreeSet<Logic>>> {
    let mut all = implications.to_vec();
    all.extend(implications.iter().map(|(i, j)| (j.not(), i.not())));
    let mut res: BTreeMap<Logic, BTreeSet<Logic>> = BTreeMap::new();
    for (a, b) in transitive_closure(&all) {
        if a == b {
            continue; // a -> a cyclic input
        }
        res.entry(a).or_default().insert(b);
    }
    for (a, imp) in res.iter_mut() {
        imp.remove(a);
        let na = a.not();
        if imp.contains(&na) {
            let items: Vec<String> = imp.iter().map(logic_repr).collect();
            return Err(Error::InvalidArgument(format!(
                "implications are inconsistent: {a} -> {na} {{{}}}",
                items.join(", ")
            )));
        }
    }
    Ok(res)
}

/// An alpha chain extended by the beta rules: its implications and the
/// indices of the beta rules it may trigger.
pub type Route = (BTreeSet<Logic>, Vec<usize>);

/// `apply_beta_to_alpha_route(alpha_implications, beta_rules)`: extend the
/// alpha chains statically by the beta rules their implications satisfy
/// (`x -> a, b` and `&(a, b) -> c` give `x -> a, b, c`), and attach to each
/// chain the beta rules it may trigger at runtime. Each beta condition must
/// be an `And` (a `TypeError` otherwise).
pub fn apply_beta_to_alpha_route(
    alpha: &[(Logic, BTreeSet<Logic>)],
    beta_rules: &[(Logic, Logic)],
) -> crate::Result<Vec<(Logic, Route)>> {
    let mut x_impl: Vec<(Logic, Route)> = vec![];
    let mut index: HashMap<Logic, usize> = HashMap::new();
    for (x, imp) in alpha {
        match index.get(x) {
            Some(&i) => x_impl[i].1 = (imp.clone(), vec![]),
            None => {
                index.insert(x.clone(), x_impl.len());
                x_impl.push((x.clone(), (imp.clone(), vec![])));
            }
        }
    }
    for (bcond, _) in beta_rules {
        for bk in bcond.args() {
            if !index.contains_key(bk) {
                index.insert(bk.clone(), x_impl.len());
                x_impl.push((bk.clone(), (BTreeSet::new(), vec![])));
            }
        }
    }
    let conds: Vec<BTreeSet<Logic>> = beta_rules
        .iter()
        .map(|(bcond, _)| match bcond {
            Logic::And(args) => Ok(args.iter().cloned().collect()),
            _ => Err(Error::Type("Cond is not And".into())),
        })
        .collect::<crate::Result<_>>()?;

    // static extensions to alpha rules:
    // A: x -> a,b   B: &(a,b) -> c  ==>  A: x -> a,b,c
    let mut seen_static_extension = true;
    while seen_static_extension {
        seen_static_extension = false;
        for ((_, bimpl), bargs) in beta_rules.iter().zip(&conds) {
            for xi in 0..x_impl.len() {
                let (x, (ximpls, _)) = &x_impl[xi];
                let in_all = |l: &Logic| l == x || ximpls.contains(l);
                // A: ... -> a   B: &(...) -> a  is non-informative
                if !in_all(bimpl) && bargs.iter().all(in_all) {
                    let extra = index
                        .get(bimpl)
                        .map(|&j| x_impl[j].1.0.clone())
                        .unwrap_or_default();
                    let ximpls = &mut x_impl[xi].1.0;
                    ximpls.insert(bimpl.clone());
                    // a new implication: restore the completeness of the set
                    ximpls.extend(extra);
                    seen_static_extension = true;
                }
            }
        }
    }

    // attach beta-nodes which can be possibly triggered by an alpha-chain
    for (bidx, ((_, bimpl), bargs)) in beta_rules.iter().zip(&conds).enumerate() {
        for (x, (ximpls, bb)) in x_impl.iter_mut() {
            let x_all = || std::iter::once(&*x).chain(ximpls.iter());
            // A: ... -> a   B: &(...) -> a      (non-informative)
            if x_all().any(|l| l == bimpl) {
                continue;
            }
            // A: x -> a...  B: &(!a,...) -> ... (will never trigger)
            // A: x -> a...  B: &(...) -> !a     (will never trigger)
            if x_all().any(|xi| {
                let n = xi.not();
                bargs.contains(&n) || n == *bimpl
            }) {
                continue;
            }
            if x_all().any(|l| bargs.contains(l)) {
                bb.push(bidx);
            }
        }
    }
    Ok(x_impl)
}

/// `rules_2prereq(rules)`: the prerequisites table of rules
/// `{a: [b, c, ...]}` (literal names): from which facts each fact may be
/// deduced, `{c: {a, b, ...}}`.
pub fn rules_2prereq<'a>(
    rules: impl IntoIterator<Item = (&'a str, Vec<&'a str>)>,
) -> BTreeMap<String, BTreeSet<String>> {
    let mut prereq: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for (a, imp) in rules {
        for i in imp {
            prereq
                .entry(i.to_string())
                .or_default()
                .insert(a.to_string());
        }
    }
    prereq
}

/// SymPy's `FactRules`: rules compiled into tables for forward chaining
/// (`full_implications`, `beta_rules`, `beta_triggers`) and backward
/// chaining (`prereq`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FactRules {
    /// The rules `&(conditions) -> implied`.
    pub beta_rules: Vec<(BTreeSet<Pair>, Pair)>,
    /// The fact names the rules define.
    pub defined_facts: BTreeSet<String>,
    /// All the implications of each `(fact, value)`.
    pub full_implications: BTreeMap<Pair, BTreeSet<Pair>>,
    /// The beta rules each `(fact, value)` may trigger.
    pub beta_triggers: BTreeMap<Pair, Vec<usize>>,
    /// The facts that could determine each fact.
    pub prereq: BTreeMap<String, BTreeSet<String>>,
}

/// SymPy's `InconsistentAssumptions(kb, fact, value)`: a fact told a value
/// other than the one it has.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Inconsistent {
    pub fact: String,
    pub value: Option<bool>,
}

/// A knowledge base the rules deduce into (SymPy's `FactKB`, a dict of
/// fact name to True, False or None).
pub trait FactStore {
    /// The entry of `fact`: None if absent, `Some(None)` if unknown.
    fn get(&self, fact: &str) -> Option<Option<bool>>;
    /// Set `fact` to `value`.
    fn set(&mut self, fact: &str, value: Option<bool>);
}

impl FactStore for Vec<(String, Option<bool>)> {
    fn get(&self, fact: &str) -> Option<Option<bool>> {
        self.iter().find(|(k, _)| k == fact).map(|(_, v)| *v)
    }
    fn set(&mut self, fact: &str, value: Option<bool>) {
        match self.iter_mut().find(|(k, _)| k == fact) {
            Some(e) => e.1 = value,
            None => self.push((fact.to_string(), value)),
        }
    }
}

/// `FactKB._tell`: whether the KB changed.
fn tell(kb: &mut impl FactStore, k: &str, v: Option<bool>) -> Result<bool, Inconsistent> {
    match kb.get(k) {
        Some(Some(cur)) if Some(cur) == v => Ok(false),
        Some(Some(_)) => Err(Inconsistent {
            fact: k.to_string(),
            value: v,
        }),
        _ => {
            kb.set(k, v);
            Ok(true)
        }
    }
}

impl FactRules {
    /// `FactRules(rules)`: compile rules such as `a -> b`, `a -> !b`,
    /// `a == b & c` or `a -> b | c` into lookup tables.
    pub fn new<S: AsRef<str>>(rules: &[S]) -> crate::Result<FactRules> {
        let mut p = Prover::new();
        for rule in rules {
            let rule = rule.as_ref();
            // `a, op, b = rule.split(None, 2)`
            let mut rest = rule.trim_start();
            let mut parts = vec![];
            while parts.len() < 2 && !rest.is_empty() {
                let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
                parts.push(&rest[..end]);
                rest = rest[end..].trim_start();
            }
            if !rest.is_empty() {
                parts.push(rest);
            }
            if parts.len() != 3 {
                return Err(Error::InvalidArgument(format!(
                    "not enough values to unpack (expected 3, got {})",
                    parts.len()
                )));
            }
            let a = Logic::fromstring(parts[0])?;
            let b = Logic::fromstring(parts[2])?;
            match parts[1] {
                "->" => p.process_rule(a, b),
                "==" => {
                    p.process_rule(a.clone(), b.clone());
                    p.process_rule(b, a);
                }
                op => {
                    return Err(Error::InvalidArgument(format!(
                        "unknown op {}",
                        py_str_repr(op)
                    )));
                }
            }
        }
        let (rules_alpha, rules_beta) = p.split_alpha_beta();
        let pair = |l: &Logic| {
            l.as_pair().ok_or_else(|| {
                Error::Unsupported(format!("a compound fact ({l}) in a rule's condition"))
            })
        };
        let mut beta = vec![];
        for (bcond, bimpl) in &rules_beta {
            let cond = bcond
                .args()
                .iter()
                .map(pair)
                .collect::<crate::Result<_>>()?;
            beta.push((cond, pair(bimpl)?));
        }
        let impl_a: Vec<_> = deduce_alpha_implications(&rules_alpha)?
            .into_iter()
            .collect();
        let impl_ab = apply_beta_to_alpha_route(&impl_a, &rules_beta)?;

        let mut full_implications = BTreeMap::new();
        let mut beta_triggers = BTreeMap::new();
        let mut defined_facts = BTreeSet::new();
        for (k, (imp, betaidxs)) in impl_ab {
            let k = pair(&k)?;
            defined_facts.insert(k.0.clone());
            let imp = imp.iter().map(pair).collect::<crate::Result<_>>()?;
            full_implications.insert(k.clone(), imp);
            beta_triggers.insert(k, betaidxs);
        }
        let prereq = Self::prereq_of(&full_implications);
        Ok(FactRules {
            beta_rules: beta,
            defined_facts,
            full_implications,
            beta_triggers,
            prereq,
        })
    }

    /// The prerequisites of the forward chains.
    pub fn prereq_of(
        full_implications: &BTreeMap<Pair, BTreeSet<Pair>>,
    ) -> BTreeMap<String, BTreeSet<String>> {
        rules_2prereq(
            full_implications
                .iter()
                .map(|((a, _), imp)| (a.as_str(), imp.iter().map(|(i, _)| i.as_str()).collect())),
        )
    }

    /// `FactKB.deduce_all_facts`: tell `kb` the facts and all they imply.
    /// On a contradiction the facts told so far stay told.
    pub fn deduce_all_facts(
        &self,
        kb: &mut impl FactStore,
        facts: Vec<(String, Option<bool>)>,
    ) -> Result<(), Inconsistent> {
        let mut facts = facts;
        while !facts.is_empty() {
            let mut beta_maytrigger = BTreeSet::new();
            // --- alpha chains ---
            for (k, v) in &facts {
                if !tell(kb, k, *v)? {
                    continue;
                }
                let Some(v) = *v else { continue };
                let key = (k.clone(), v);
                if let Some(imp) = self.full_implications.get(&key) {
                    for (ik, iv) in imp {
                        tell(kb, ik, Some(*iv))?;
                    }
                }
                if let Some(t) = self.beta_triggers.get(&key) {
                    beta_maytrigger.extend(t.iter().copied());
                }
            }
            // --- beta chains ---
            facts = vec![];
            for bidx in beta_maytrigger {
                let (bcond, (ik, iv)) = &self.beta_rules[bidx];
                if bcond.iter().all(|(k, v)| kb.get(k) == Some(Some(*v))) {
                    facts.push((ik.clone(), Some(*iv)));
                }
            }
        }
        Ok(())
    }

    /// `print_rules()`: the plain Python representation of the tables,
    /// line by line, as SymPy's `assumptions_generated.py`.
    pub fn print_rules(&self) -> Vec<String> {
        let pair_repr = |(k, v): &Pair| format!("({}, {})", py_str_repr(k), py_bool(*v));
        let mut out = vec![];
        out.push("defined_facts = [".to_string());
        for fact in &self.defined_facts {
            out.push(format!("    {},", py_str_repr(fact)));
        }
        out.push("] # defined_facts".into());
        out.extend(["".into(), "".into()]);

        out.push("full_implications = dict( [".into());
        let empty = BTreeSet::new();
        for fact in &self.defined_facts {
            for value in [true, false] {
                out.push(format!(
                    "    # Implications of {fact} = {}:",
                    py_bool(value)
                ));
                out.push(format!(
                    "    (({}, {}), set( (",
                    py_str_repr(fact),
                    py_bool(value)
                ));
                let imp = self
                    .full_implications
                    .get(&(fact.clone(), value))
                    .unwrap_or(&empty);
                for implied in imp {
                    out.push(format!("        {},", pair_repr(implied)));
                }
                out.push("       ) ),".into());
                out.push("     ),".into());
            }
        }
        out.push(" ] ) # full_implications".into());
        out.extend(["".into(), "".into()]);

        out.push("prereq = {".into());
        out.push("".into());
        for (fact, pre) in &self.prereq {
            out.push(format!(
                "    # facts that could determine the value of {fact}"
            ));
            out.push(format!("    {}: {{", py_str_repr(fact)));
            for p in pre {
                out.push(format!("        {},", py_str_repr(p)));
            }
            out.push("    },".into());
            out.push("".into());
        }
        out.push("} # prereq".into());
        out.extend(["".into(), "".into()]);

        let mut reverse: BTreeMap<&Pair, Vec<(&BTreeSet<Pair>, usize)>> = BTreeMap::new();
        for (n, (pre, implied)) in self.beta_rules.iter().enumerate() {
            reverse.entry(implied).or_default().push((pre, n));
        }
        out.push("# Note: the order of the beta rules is used in the beta_triggers".into());
        out.push("beta_rules = [".into());
        out.push("".into());
        let mut indices = vec![0usize; self.beta_rules.len()];
        let mut m = 0;
        for (implied, rules) in &reverse {
            out.push(format!(
                "    # Rules implying {} = {}",
                implied.0,
                py_bool(implied.1)
            ));
            for (pre, n) in rules {
                indices[*n] = m;
                m += 1;
                let setstr: Vec<String> = pre.iter().map(pair_repr).collect();
                out.push(format!("    ({{{}}},", setstr.join(", ")));
                out.push(format!("        {}),", pair_repr(implied)));
            }
            out.push("".into());
        }
        out.push("] # beta_rules".into());
        out.push("beta_triggers = {".into());
        for (query, triggers) in &self.beta_triggers {
            let t: Vec<String> = triggers.iter().map(|n| indices[*n].to_string()).collect();
            out.push(format!("    {}: [{}],", pair_repr(query), t.join(", ")));
        }
        out.push("} # beta_triggers".into());
        out.extend(["".into(), "".into()]);
        out.push(
            "generated_assumptions = {'defined_facts': defined_facts, 'full_implications': full_implications,"
                .into(),
        );
        out.push(
            "               'prereq': prereq, 'beta_rules': beta_rules, 'beta_triggers': beta_triggers}"
                .into(),
        );
        out
    }
}

fn py_bool(b: bool) -> &'static str {
    if b { "True" } else { "False" }
}
