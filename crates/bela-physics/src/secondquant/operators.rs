//! `Dagger`, the operators' properties relative to the Fermi surface and
//! the sorting of anticommuting operators and indices.
#[allow(unused_imports)]
use crate::prelude::*;
use std::cmp::Ordering;

use super::{SqClass, SqErrorArg, SqErrorKind, fact, sq_class, sq_error};
use crate::expr::{Func, Special};
use crate::order::{compare, sympy_args};
use crate::{Expr, Node, Result};

/// `FermionicOperator.is_above_fermi`.
pub(crate) fn is_above_fermi(op: &Expr) -> bool {
    !fact(&op.args()[0], "below_fermi")
}

/// `FermionicOperator.is_below_fermi`.
pub(crate) fn is_below_fermi(op: &Expr) -> bool {
    !fact(&op.args()[0], "above_fermi")
}

pub(crate) fn is_only_below_fermi(op: &Expr) -> bool {
    is_below_fermi(op) && !is_above_fermi(op)
}

pub(crate) fn is_only_above_fermi(op: &Expr) -> bool {
    is_above_fermi(op) && !is_below_fermi(op)
}

/// `is_q_creator` of a fermionic annihilator or creator (0 if it never
/// creates a quasi-particle, else +1 or -1); `None` for another node.
pub fn is_q_creator(op: &Expr) -> Option<i64> {
    Some(match sq_class(op)? {
        SqClass::AnnihilateFermion => -i64::from(is_below_fermi(op)),
        SqClass::CreateFermion => i64::from(is_above_fermi(op)),
        _ => return None,
    })
}

/// `is_q_annihilator`, as [`is_q_creator`].
pub fn is_q_annihilator(op: &Expr) -> Option<i64> {
    Some(match sq_class(op)? {
        SqClass::AnnihilateFermion => i64::from(is_above_fermi(op)),
        SqClass::CreateFermion => -i64::from(is_below_fermi(op)),
        _ => return None,
    })
}

pub fn is_only_q_creator(op: &Expr) -> Option<bool> {
    Some(match sq_class(op)? {
        SqClass::AnnihilateFermion => is_only_below_fermi(op),
        SqClass::CreateFermion => is_only_above_fermi(op),
        _ => return None,
    })
}

pub fn is_only_q_annihilator(op: &Expr) -> Option<bool> {
    Some(match sq_class(op)? {
        SqClass::AnnihilateFermion => is_only_above_fermi(op),
        SqClass::CreateFermion => is_only_below_fermi(op),
        _ => return None,
    })
}

/// The fermionic properties of an operator: `is_restricted`,
/// `is_above_fermi`, `is_below_fermi`, `is_only_below_fermi`,
/// `is_only_above_fermi`.
pub fn fermion_properties(op: &Expr) -> (i64, [bool; 4]) {
    let s = &op.args()[0];
    let restricted = if fact(s, "below_fermi") {
        -1
    } else if fact(s, "above_fermi") {
        1
    } else {
        0
    };
    (
        restricted,
        [
            is_above_fermi(op),
            is_below_fermi(op),
            is_only_below_fermi(op),
            is_only_above_fermi(op),
        ],
    )
}

/// A sort key `(rank, label, hash)` of SymPy's: the hash only breaks ties
/// (Python's hash of the object, which here is the canonical order).
#[derive(Clone, Debug)]
pub struct SortKey {
    pub rank: u8,
    pub label: String,
    pub expr: Expr,
}

impl PartialEq for SortKey {
    fn eq(&self, o: &Self) -> bool {
        self.cmp(o) == Ordering::Equal
    }
}
impl Eq for SortKey {}
impl PartialOrd for SortKey {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}
impl Ord for SortKey {
    fn cmp(&self, o: &Self) -> Ordering {
        self.rank
            .cmp(&o.rank)
            .then_with(|| self.label.cmp(&o.label))
            .then_with(|| {
                if self.expr == o.expr {
                    Ordering::Equal
                } else {
                    compare(&self.expr, &o.expr)
                }
            })
    }
}

/// `FermionicOperator._sortkey()` (`_sqkey_operator`); `None` where SymPy
/// gets no key (not a fermionic annihilator or creator).
pub fn operator_key(op: &Expr) -> Option<SortKey> {
    let k = sq_class(op)?;
    if !k.is_fermionic() {
        return None;
    }
    let label = crate::display::to_str(&op.args()[0]);
    let rank = if is_only_q_creator(op) == Some(true) {
        1
    } else if is_only_q_annihilator(op) == Some(true) {
        4
    } else if k.is_annihilator() {
        3
    } else if k.is_creator() {
        2
    } else {
        return None;
    };
    Some(SortKey {
        rank,
        label,
        expr: op.clone(),
    })
}

/// `_sqkey_index(index)`.
pub fn index_key(index: &Expr) -> SortKey {
    let label = crate::display::to_str(index);
    let dummy = matches!(index.node(), Node::Symbol(s) if s.dummy_index().is_some());
    let base = if dummy { 20 } else { 10 };
    let rank = if fact(index, "above_fermi") {
        base
    } else if fact(index, "below_fermi") {
        base + 1
    } else {
        base + 2
    };
    SortKey {
        rank,
        label,
        expr: index.clone(),
    }
}

/// `_sort_anticommuting_fermions(string1, key)`: the bubble sort, forward
/// and then backward, with the number of transpositions. Two equal keys
/// are a `ViolationOfPauliPrinciple`.
pub fn sort_anticommuting(
    string1: &[Expr],
    key: impl Fn(&Expr) -> Option<SortKey>,
) -> Result<(Vec<Expr>, usize)> {
    let mut keyed: Vec<(SortKey, Expr)> = Vec::with_capacity(string1.len());
    for e in string1 {
        let k = key(e).ok_or_else(|| {
            crate::Error::Attribute(format!(
                "'{}' object has no attribute '_sortkey'",
                crate::order::class_name(e)
            ))
        })?;
        keyed.push((k, e.clone()));
    }
    let n = keyed.len();
    let pauli = |a: &Expr, b: &Expr| {
        sq_error(
            SqErrorKind::ViolationOfPauliPrinciple,
            vec![SqErrorArg::Expr(a.clone()), SqErrorArg::Expr(b.clone())],
        )
    };
    let mut sign = 0;
    loop {
        let mut verified = true;
        for i in 0..n.saturating_sub(1) {
            match keyed[i].0.cmp(&keyed[i + 1].0) {
                Ordering::Equal => return Err(pauli(&keyed[i].1, &keyed[i + 1].1)),
                Ordering::Greater => {
                    verified = false;
                    keyed.swap(i, i + 1);
                    sign += 1;
                }
                Ordering::Less => {}
            }
        }
        if verified {
            break;
        }
        for i in (0..n.saturating_sub(2)).rev() {
            match keyed[i].0.cmp(&keyed[i + 1].0) {
                Ordering::Equal => return Err(pauli(&keyed[i].1, &keyed[i + 1].1)),
                Ordering::Greater => {
                    verified = false;
                    keyed.swap(i, i + 1);
                    sign += 1;
                }
                Ordering::Less => {}
            }
        }
        if verified {
            break;
        }
    }
    Ok((keyed.into_iter().map(|(_, e)| e).collect(), sign))
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait SecondquantOperatorsContext {
    /// `Dagger(arg)`: `Dagger.eval`, or the unevaluated `Dagger`.
    fn sq_dagger(&self, arg: &Expr) -> Result<Expr>;
    /// `Dagger.eval(arg)`.
    fn sq_dagger_eval(&self, arg: &Expr) -> Result<Option<Expr>>;
    /// `op.apply_operator(state)`.
    fn sq_apply_operator(&self, op: &Expr, state: &Expr) -> Result<Expr>;
    /// An explicit class method call uses the declared operator's algorithm,
    /// even when its receiver is an instance of a different operator class.
    fn sq_apply_operator_as(&self, op: &Expr, state: &Expr, k: SqClass) -> Result<Expr>;
}

impl SecondquantOperatorsContext for crate::Context {
    fn sq_dagger(&self, arg: &Expr) -> Result<Expr> {
        match self.sq_dagger_eval(arg)? {
            Some(e) => Ok(e),
            None => Ok(self.sq_raw(SqClass::Dagger, vec![arg.clone()])),
        }
    }
    fn sq_dagger_eval(&self, arg: &Expr) -> Result<Option<Expr>> {
        if let Some(k) = sq_class(arg) {
            let a = arg.args();
            let swap = match k {
                SqClass::Dagger => return Ok(Some(a[0].clone())),
                SqClass::AnnihilateBoson => Some(SqClass::CreateBoson),
                SqClass::CreateBoson => Some(SqClass::AnnihilateBoson),
                SqClass::AnnihilateFermion => Some(SqClass::CreateFermion),
                SqClass::CreateFermion => Some(SqClass::AnnihilateFermion),
                SqClass::FockStateBosonKet => Some(SqClass::FockStateBosonBra),
                SqClass::FockStateBosonBra => Some(SqClass::FockStateBosonKet),
                SqClass::FockStateFermionKet => Some(SqClass::FockStateFermionBra),
                SqClass::FockStateFermionBra => Some(SqClass::FockStateFermionKet),
                _ => None,
            };
            if let Some(to) = swap {
                return self.sq_new(to, a.to_vec()).map(Some);
            }
        }
        match arg.node() {
            Node::Symbol(_) if crate::assume::commutes(arg) => {
                return Ok(Some(self.func_(Func::Conjugate, vec![arg.clone()])));
            }
            Node::Add(_) => {
                let terms = sympy_args(arg)
                    .iter()
                    .map(|t| self.sq_dagger(t))
                    .collect::<Result<Vec<_>>>()?;
                return Ok(Some(self.add_(terms)));
            }
            Node::Mul(_) => {
                let mut factors = sympy_args(arg);
                factors.reverse();
                let factors = factors
                    .iter()
                    .map(|t| self.sq_dagger(t))
                    .collect::<Result<Vec<_>>>()?;
                return Ok(Some(self.mul_(factors)));
            }
            Node::Number(_) => return Ok(Some(arg.clone())),
            Node::Pow([b, e]) => {
                return Ok(Some(self.pow_(&self.sq_dagger(b)?, e)));
            }
            Node::Special(Special::ImaginaryUnit) => return Ok(Some(self.neg_(arg))),
            _ => {}
        }
        let is_function = matches!(arg.node(), Node::Func(..) | Node::Apply(..))
            || sq_class(arg) == Some(SqClass::Commutator);
        if is_function && arg.args().iter().all(crate::assume::commutes) {
            let args = arg
                .args()
                .iter()
                .map(|a| self.sq_dagger(a))
                .collect::<Result<Vec<_>>>()?;
            return self.rebuild(arg.node(), args).map(Some);
        }
        Ok(None)
    }
    fn sq_apply_operator(&self, op: &Expr, state: &Expr) -> Result<Expr> {
        let k = sq_class(op).filter(|k| k.is_operator()).ok_or_else(|| {
            crate::Error::InvalidArgument("apply_operator needs an operator".into())
        })?;
        self.sq_apply_operator_as(op, state, k)
    }
    fn sq_apply_operator_as(&self, op: &Expr, state: &Expr, k: SqClass) -> Result<Expr> {
        let element = |attr: &str| {
            if sq_class(op).is_some_and(SqClass::is_operator) {
                Ok(&op.args()[0])
            } else {
                Err(crate::Error::Attribute(format!(
                    "'{}' object has no attribute '{attr}'",
                    crate::order::class_name(op)
                )))
            }
        };
        let product = || self.mul_(vec![op.clone(), state.clone()]);
        let state_kind = sq_class(state);
        match k {
            SqClass::AnnihilateBoson | SqClass::CreateBoson => {
                let element = element("is_symbolic")?;
                let symbolic =
                    !matches!(element.as_number(), Some(crate::number::Number::Integer(_)));
                if symbolic || !state_kind.is_some_and(SqClass::is_ket) {
                    return Ok(product());
                }
                let n = self.sq_state_item(state, element)?;
                if k == SqClass::AnnihilateBoson {
                    let amp = self.sqrt(&n)?;
                    Ok(self.mul_(vec![amp, self.sq_down(state, element)?]))
                } else {
                    let amp = self.sqrt(&self.add_(vec![n, self.one()]))?;
                    Ok(self.mul_(vec![amp, self.sq_up(state, element)?]))
                }
            }
            SqClass::AnnihilateFermion | SqClass::CreateFermion => {
                let step = |s: &Expr| {
                    let element = element("state")?;
                    if k == SqClass::AnnihilateFermion {
                        self.sq_down(s, element)
                    } else {
                        self.sq_up(s, element)
                    }
                };
                if state_kind == Some(SqClass::FockStateFermionKet) {
                    return step(state);
                }
                if matches!(state.node(), Node::Mul(_)) {
                    let (c, nc) = crate::order::args_cnc(state);
                    let first = nc
                        .first()
                        .ok_or_else(|| crate::Error::Index("list index out of range".into()))?;
                    if sq_class(first) == Some(SqClass::FockStateFermionKet) {
                        let mut factors = c;
                        factors.push(step(first)?);
                        factors.extend(nc[1..].iter().cloned());
                        return Ok(self.mul_(factors));
                    }
                }
                Ok(product())
            }
            _ => Err(crate::Error::NotImplemented(
                "implement apply_operator in a subclass".into(),
            )),
        }
    }
}
