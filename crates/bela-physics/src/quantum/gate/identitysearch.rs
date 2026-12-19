//! Searching for gate identities (`identitysearch.py`): circuits whose
//! product is a scalar matrix, the gate rules (LL, LR, RL, RR) and the
//! equivalent identities they give, and a breadth-first search.
#[allow(unused_imports)]
use crate::prelude::*;
#[allow(unused_imports)]
use bela_matrix::prelude::*;

use std::collections::VecDeque;

use crate::error::Error;
use crate::order::sympy_args;
use crate::quantum::registry::{Opts, QArg, QRole};
use crate::{Expr, Node, Result};

/// A circuit as a sequence of gates.
pub type Circuit = Vec<Expr>;

/// A gate rule `(left, right)`.
pub type Rule = (Circuit, Circuit);

/// A circuit argument: a `Mul`'s factors, a number (`None`), or the
/// sequence.
pub enum Seq {
    Number,
    Gates(Circuit),
}

impl Seq {
    pub fn of(e: &QArg) -> Result<Seq> {
        match e {
            QArg::Expr(x) if x.is_number() => Ok(Seq::Number),
            QArg::Expr(x) if matches!(x.node(), Node::Mul(_)) => Ok(Seq::Gates(sympy_args(x))),
            QArg::Expr(x) => Ok(Seq::Gates(x.args().to_vec())),
            QArg::Int(_) => Ok(Seq::Number),
            QArg::List(v) => v
                .iter()
                .map(|a| {
                    a.expr()
                        .cloned()
                        .ok_or_else(|| Error::Type("gates expected".into()))
                })
                .collect::<Result<_>>()
                .map(Seq::Gates),
            _ => Err(Error::Type("a circuit expected".into())),
        }
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait QuantumGateIdentitysearchContext {
    /// `Mul(*circuit)`.
    fn circuit_mul(&self, circuit: Vec<Expr>) -> Expr;
    /// `is_scalar_nonsparse_matrix(circuit, nqubits, identity_only)`.
    fn is_scalar_matrix(&self, circuit: &[Expr], nqubits: i64, identity_only: bool)
    -> Result<bool>;
    /// `ll_op`, `lr_op`, `rl_op` and `rr_op` (`right_side` picks the
    /// circuit, `last` its gate).
    fn gate_rule_op(
        &self,
        left: &[Expr],
        right: &[Expr],
        right_side: bool,
        last: bool,
    ) -> Result<Option<Rule>>;
    /// `generate_gate_rules(gate_seq)` as tuples (`None` for a number).
    fn generate_gate_rules(&self, seq: &Seq) -> Result<Vec<Rule>>;
    /// `generate_equivalent_ids(gate_seq)` as tuples (`None` for a
    /// number: SymPy's `{S.One}`).
    fn generate_equivalent_ids(&self, seq: &Seq) -> Result<Option<Vec<Circuit>>>;
    /// `is_reducible(circuit, nqubits, begin, end)`.
    fn is_reducible(
        &self,
        circuit: &[Expr],
        nqubits: i64,
        begin: usize,
        end: usize,
    ) -> Result<bool>;
    /// `is_degenerate(identity_set, gate_identity)`: the identities by
    /// their gates.
    fn is_degenerate(&self, identities: &[Circuit], candidate: &[Expr]) -> Result<bool>;
    /// `bfs_identity_search(gate_list, nqubits, max_depth, identity_only)`:
    /// the `GateIdentity`s found, in the order found.
    fn bfs_identity_search(
        &self,
        gates: &[Expr],
        nqubits: i64,
        max_depth: Option<i64>,
        identity_only: bool,
    ) -> Result<Vec<Expr>>;
    /// `flatten_ids(ids)`: the equivalent identities of each, sorted.
    fn flatten_ids(&self, identities: &[Expr]) -> Result<Vec<Circuit>>;
}

impl QuantumGateIdentitysearchContext for crate::Context {
    fn circuit_mul(&self, circuit: Vec<Expr>) -> Expr {
        self.mul_(circuit)
    }
    fn is_scalar_matrix(
        &self,
        circuit: &[Expr],
        nqubits: i64,
        identity_only: bool,
    ) -> Result<bool> {
        let o: Opts = vec![("nqubits".into(), QArg::Int(nqubits))];
        let m = self.represent(&self.mul_(circuit.to_vec()), &o)?;
        let Some(mat) = crate::quantum::represent::as_matrix(&m) else {
            if m.is_number() {
                return Ok(!identity_only || m == self.one());
            }
            return Err(Error::Attribute(format!(
                "'{}' object has no attribute 'trace'",
                crate::quantum::qexpr::class_name(&m)
            )));
        };
        // The zero matrix is 0*I. A trace/first-entry quotient would be 0/0.
        if !identity_only && !mat.data.is_empty() && mat.data.iter().all(Expr::is_zero) {
            return Ok(true);
        }
        let trace = self.matrix_trace(&mat).map_err(Error::from)?;
        let first = mat.data[0].clone();
        let adjusted = if identity_only {
            trace
        } else {
            self.div_(&trace, &first)
        };
        let is_identity = !identity_only || first.as_number().is_some_and(|n| n.is_one());
        let correct = adjusted == self.integer(1i64 << nqubits);
        Ok(self.matrix_is_diagonal(&mat) && correct && is_identity)
    }
    fn gate_rule_op(
        &self,
        left: &[Expr],
        right: &[Expr],
        right_side: bool,
        last: bool,
    ) -> Result<Option<Rule>> {
        let side = if right_side { right } else { left };
        let Some(g) = (if last { side.last() } else { side.first() }) else {
            return Ok(None);
        };
        if !self.unitary_gate(g)? {
            return Ok(None);
        }
        let d = self.q_dagger(g)?;
        let rest: Circuit = if last {
            side[..side.len() - 1].to_vec()
        } else {
            side[1..].to_vec()
        };
        let other = if right_side { left } else { right };
        let grown: Circuit = if last {
            other.iter().cloned().chain([d]).collect()
        } else {
            [d].into_iter().chain(other.iter().cloned()).collect()
        };
        Ok(Some(if right_side {
            (grown, rest)
        } else {
            (rest, grown)
        }))
    }
    fn generate_gate_rules(&self, seq: &Seq) -> Result<Vec<Rule>> {
        let Seq::Gates(gates) = seq else {
            return Ok(vec![(vec![], vec![])]);
        };
        let max_ops = gates.len();
        let mut rules: Vec<Rule> = vec![(gates.clone(), vec![])];
        let mut queue: VecDeque<(Circuit, Circuit, usize)> = VecDeque::new();
        queue.push_back((gates.clone(), vec![], 0));
        while let Some((left, right, ops)) = queue.pop_front() {
            for (right_side, last) in [(false, false), (false, true), (true, false), (true, true)] {
                let Some((nl, nr)) = self.gate_rule_op(&left, &right, right_side, last)? else {
                    continue;
                };
                let swapped = (nr.clone(), nl.clone());
                let rule = (nl, nr);
                if !rules.contains(&rule) && !rules.contains(&swapped) {
                    rules.push(rule.clone());
                }
                if ops + 1 < max_ops {
                    queue.push_back((rule.0, rule.1, ops + 1));
                }
            }
        }
        Ok(rules)
    }
    fn generate_equivalent_ids(&self, seq: &Seq) -> Result<Option<Vec<Circuit>>> {
        if matches!(seq, Seq::Number) {
            return Ok(None);
        }
        let mut ids: Vec<Circuit> = vec![];
        for (l, r) in self.generate_gate_rules(seq)? {
            let id = if l.is_empty() {
                r
            } else if r.is_empty() {
                l
            } else {
                continue;
            };
            if !ids.contains(&id) {
                ids.push(id);
            }
        }
        Ok(Some(ids))
    }
    fn is_reducible(
        &self,
        circuit: &[Expr],
        nqubits: i64,
        begin: usize,
        end: usize,
    ) -> Result<bool> {
        let mut current: Circuit = vec![];
        for ndx in (begin..end).rev() {
            let g = circuit
                .get(ndx)
                .ok_or_else(|| Error::Index("tuple index out of range".into()))?;
            current.insert(0, g.clone());
            if self.is_scalar_matrix(&current, nqubits, false)? {
                return Ok(true);
            }
        }
        Ok(false)
    }
    fn is_degenerate(&self, identities: &[Circuit], candidate: &[Expr]) -> Result<bool> {
        for id in identities {
            if let Some(eq) = self.generate_equivalent_ids(&Seq::Gates(id.clone()))?
                && eq.iter().any(|e| e.as_slice() == candidate)
            {
                return Ok(true);
            }
        }
        Ok(false)
    }
    fn bfs_identity_search(
        &self,
        gates: &[Expr],
        nqubits: i64,
        max_depth: Option<i64>,
        identity_only: bool,
    ) -> Result<Vec<Expr>> {
        let max_depth = match max_depth {
            Some(d) if d > 0 => d as usize,
            _ => gates.len(),
        };
        let mut queue: VecDeque<Circuit> = VecDeque::from([vec![]]);
        // The identities found, with their equivalent identities.
        let mut ids: Vec<(Circuit, Vec<Circuit>)> = vec![];
        while let Some(current) = queue.pop_front() {
            for g in gates {
                let mut new = current.clone();
                new.push(g.clone());
                let reducible = self.is_reducible(&new, nqubits, 1, new.len())?;
                if self.is_scalar_matrix(&new, nqubits, identity_only)?
                    && !ids.iter().any(|(_, eq)| eq.contains(&new))
                    && !reducible
                {
                    if !ids.iter().any(|(c, _)| *c == new) {
                        let eq = self
                            .generate_equivalent_ids(&Seq::Gates(new.clone()))?
                            .unwrap_or_default();
                        ids.push((new, eq));
                    }
                } else if new.len() < max_depth && !reducible {
                    queue.push_back(new);
                }
            }
        }
        ids.into_iter()
            .map(|(c, _)| self.q_role_new(QRole::GateIdentity, c))
            .collect()
    }
    fn flatten_ids(&self, identities: &[Expr]) -> Result<Vec<Circuit>> {
        let key = |c: &Circuit| self.tuple(c).map(|t| crate::order::sort_key(&t));
        let mut out: Vec<Circuit> = vec![];
        for id in identities {
            let mut eq = self
                .generate_equivalent_ids(&Seq::Gates(id.args().to_vec()))?
                .unwrap_or_default();
            let mut keyed = eq
                .drain(..)
                .map(|c| Ok((key(&c)?, c)))
                .collect::<Result<Vec<_>>>()?;
            keyed.sort_by(|a, b| a.0.cmp(&b.0));
            out.extend(keyed.into_iter().map(|(_, c)| c));
        }
        let mut keyed = out
            .into_iter()
            .map(|c| Ok((key(&c)?, c)))
            .collect::<Result<Vec<_>>>()?;
        keyed.sort_by(|a, b| a.0.cmp(&b.0));
        Ok(keyed.into_iter().map(|(_, c)| c).collect())
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait QuantumGateIdentitysearchContextInternal {
    /// `_get_min_qubits(a_gate)`.
    fn min_qubits_of(&self, g: &Expr) -> Result<i64>;
    /// Whether `Dagger(g)*g` is the identity.
    fn unitary_gate(&self, g: &Expr) -> Result<bool>;
}

impl QuantumGateIdentitysearchContextInternal for crate::Context {
    fn min_qubits_of(&self, g: &Expr) -> Result<i64> {
        let g = match g.node() {
            Node::Pow([b, _]) => b.clone(),
            _ => g.clone(),
        };
        let m = self.gate_min_qubits(&g)?;
        super::super::qubit::int_of(&m)
            .ok_or_else(|| Error::Type("min_qubits must be an integer".into()))
    }
    fn unitary_gate(&self, g: &Expr) -> Result<bool> {
        let n = self.min_qubits_of(g)?;
        self.is_scalar_matrix(&[self.q_dagger(g)?, g.clone()], n, true)
    }
}
