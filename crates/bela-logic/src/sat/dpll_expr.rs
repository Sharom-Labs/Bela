//! The expression half of `sympy/logic/algorithms/dpll.py`: `dpll` and its
//! helpers on clauses of SymPy expressions, `dpll_satisfiable`, and the
//! shallow `pl_true` they evaluate clauses with.
//!
//! A model `{symbol: bool}` is held in insertion order.
//!
//! Copyright (c) SymPy Development Team, BSD-3-Clause (ported code).
#[allow(unused_imports)]
use crate::prelude::*;

use crate::Result;
use crate::boolalg::{find_predicates, is_boolean_function};
use crate::error::Error;
use crate::expr::{Compound, Expr, Node, Special};
use crate::hash::ExprMap;
use crate::order::sort_key;
use crate::sat::dpll::{Model, Symbols, dpll_int_repr};
use bela_sets::pyset::py_set_order;

/// An expression model `{symbol: value}` in insertion order.
pub type ExprModel = Vec<(Expr, bool)>;

fn truth(e: &Expr) -> Option<bool> {
    match e.node() {
        Node::Special(Special::True) => Some(true),
        Node::Special(Special::False) => Some(false),
        _ => None,
    }
}

fn is_not(e: &Expr) -> bool {
    matches!(e.node(), Node::Compound(Compound::Not, _))
}

/// `disjuncts(e)` (as a list, without duplicates).
fn disjuncts(e: &Expr) -> Vec<Expr> {
    match e.node() {
        Node::Compound(Compound::Or, a) => a.to_vec(),
        _ => vec![e.clone()],
    }
}

/// `conjuncts(e)`: `And.make_args(e)`, the `_argset` frozenset in its
/// iteration order (which orders dpll's search and model).
fn conjuncts(ctx: &crate::Context, e: &Expr) -> Vec<Expr> {
    match e.node() {
        Node::Compound(Compound::And, a) => {
            crate::python_hash::with_fixed_string_hash(|| ctx.lattice_argset(e, a))
        }
        _ => vec![e.clone()],
    }
}

/// `literal_symbol(literal)`.
pub fn literal_symbol(e: &Expr) -> Result<Expr> {
    match e.node() {
        Node::Special(Special::True | Special::False) | Node::Symbol(_) => Ok(e.clone()),
        Node::Compound(Compound::Not, a) => literal_symbol(&a[0]),
        _ => Err(Error::InvalidArgument(
            "Argument must be a boolean literal.".into(),
        )),
    }
}

fn model_has(model: &ExprModel, k: &Expr) -> bool {
    model.iter().any(|(m, _)| m == k)
}

fn model_set(model: &mut ExprModel, k: Expr, v: bool) {
    match model.iter_mut().find(|(m, _)| *m == k) {
        Some(entry) => entry.1 = v,
        None => model.push((k, v)),
    }
}

/// `pl_true`'s `_validate`: symbols and truth values under Boolean
/// functions.
fn valid_boolean(e: &Expr) -> bool {
    match e.node() {
        Node::Symbol(_) | Node::Special(Special::True | Special::False) => true,
        _ if is_boolean_function(e) => e.args().iter().all(valid_boolean),
        _ => false,
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait SatDpllExprContext {
    /// `pl_true(expr, model)` without `deep`: the value of `expr` under the
    /// model, or `None` when it is not decided, with the substituted
    /// expression.
    fn pl_true_shallow(&self, e: &Expr, model: &ExprModel) -> Result<(Option<bool>, Expr)>;
    /// `find_pure_symbol(symbols, unknown_clauses)`.
    fn find_pure_symbol(&self, symbols: &[Expr], clauses: &[Expr]) -> Result<Option<(Expr, bool)>>;
    /// `find_unit_clause(clauses, model)`.
    fn find_unit_clause(&self, clauses: &[Expr], model: &ExprModel)
    -> Result<Option<(Expr, bool)>>;
    /// `unit_propagate(clauses, symbol)`.
    fn unit_propagate(&self, clauses: &[Expr], symbol: &Expr) -> Result<Vec<Expr>>;
    /// `dpll(clauses, symbols, model)`: a model, or `None` (SymPy's
    /// `False`). `symbols` pops from its end, as a list does.
    fn dpll(
        &self,
        clauses: Vec<Expr>,
        symbols: Vec<Expr>,
        model: ExprModel,
    ) -> Result<Option<ExprModel>>;
    /// `to_int_repr(clauses, symbols)`: each clause as a set of signed
    /// 1-based indices into `symbols`, in Python's iteration order.
    fn to_int_repr(&self, clauses: &[Expr], symbols: &[Expr]) -> Result<Vec<Vec<i64>>>;
    /// `dpll_satisfiable(expr)` of `dpll.py`: a model, or `None` when
    /// `expr` is unsatisfiable.
    fn dpll_satisfiable(&self, e: &Expr) -> Result<Option<ExprModel>>;
}

impl SatDpllExprContext for crate::Context {
    fn pl_true_shallow(&self, e: &Expr, model: &ExprModel) -> Result<(Option<bool>, Expr)> {
        if let Some(b) = truth(e) {
            return Ok((Some(b), e.clone()));
        }
        if !valid_boolean(e) {
            return Err(Error::InvalidArgument(format!(
                "{e} is not a valid boolean expression"
            )));
        }
        let map: ExprMap<Expr> = model
            .iter()
            .map(|(k, v)| (k.clone(), self.boolean(*v)))
            .collect();
        let r = crate::subs::xreplace(std::slice::from_ref(e), &map)?.remove(0);
        Ok((truth(&r), r))
    }
    fn find_pure_symbol(&self, symbols: &[Expr], clauses: &[Expr]) -> Result<Option<(Expr, bool)>> {
        for sym in symbols {
            let nsym = self.not(sym)?;
            let (mut pos, mut neg) = (false, false);
            for c in clauses {
                let d = disjuncts(c);
                if !pos && d.contains(sym) {
                    pos = true;
                }
                if !neg && d.contains(&nsym) {
                    neg = true;
                }
            }
            if pos != neg {
                return Ok(Some((sym.clone(), pos)));
            }
        }
        Ok(None)
    }
    fn find_unit_clause(
        &self,
        clauses: &[Expr],
        model: &ExprModel,
    ) -> Result<Option<(Expr, bool)>> {
        for clause in clauses {
            let mut unbound = None;
            let mut n = 0;
            for lit in disjuncts(clause) {
                let sym = literal_symbol(&lit)?;
                if !model_has(model, &sym) {
                    n += 1;
                    unbound = Some((sym, !is_not(&lit)));
                }
            }
            if n == 1 {
                return Ok(unbound);
            }
        }
        Ok(None)
    }
    fn unit_propagate(&self, clauses: &[Expr], symbol: &Expr) -> Result<Vec<Expr>> {
        let nsym = self.not(symbol)?;
        let mut out = vec![];
        for c in clauses {
            let Node::Compound(Compound::Or, args) = c.node() else {
                out.push(c.clone());
                continue;
            };
            let mut keep = true;
            for arg in args.iter() {
                if *arg == nsym {
                    let rest = args.iter().filter(|x| **x != nsym).cloned().collect();
                    out.push(self.and_or(false, rest)?);
                    keep = false;
                    break;
                }
                if arg == symbol {
                    keep = false;
                    break;
                }
            }
            if keep {
                out.push(c.clone());
            }
        }
        Ok(out)
    }
    fn dpll(
        &self,
        mut clauses: Vec<Expr>,
        mut symbols: Vec<Expr>,
        mut model: ExprModel,
    ) -> Result<Option<ExprModel>> {
        let remove = |symbols: &mut Vec<Expr>, p: &Expr| -> Result<()> {
            let i = symbols
                .iter()
                .position(|s| s == p)
                .ok_or_else(|| Error::InvalidArgument("list.remove(x): x not in list".into()))?;
            symbols.remove(i);
            Ok(())
        };
        while let Some((p, value)) = self.find_unit_clause(&clauses, &model)? {
            model_set(&mut model, p.clone(), value);
            remove(&mut symbols, &p)?;
            let p = if value { p } else { self.not(&p)? };
            clauses = self.unit_propagate(&clauses, &p)?;
        }
        while let Some((p, value)) = self.find_pure_symbol(&symbols, &clauses)? {
            model_set(&mut model, p.clone(), value);
            remove(&mut symbols, &p)?;
            let p = if value { p } else { self.not(&p)? };
            clauses = self.unit_propagate(&clauses, &p)?;
        }
        let mut unknown = vec![];
        for c in &clauses {
            match self.pl_true_shallow(c, &model)?.0 {
                Some(false) => return Ok(None),
                Some(true) => {}
                None => unknown.push(c.clone()),
            }
        }
        if unknown.is_empty() || clauses.is_empty() {
            return Ok(Some(model));
        }
        let p = symbols
            .pop()
            .ok_or_else(|| Error::Index("pop from empty list".into()))?;
        let mut model_copy = model.clone();
        model_set(&mut model, p.clone(), true);
        model_set(&mut model_copy, p.clone(), false);
        let symbols_copy = symbols.clone();
        let first = self.unit_propagate(&unknown, &p)?;
        if let Some(m) = self.dpll(first, symbols, model)? {
            return Ok(Some(m));
        }
        let second = self.unit_propagate(&unknown, &self.not(&p)?)?;
        self.dpll(second, symbols_copy, model_copy)
    }
    fn to_int_repr(&self, clauses: &[Expr], symbols: &[Expr]) -> Result<Vec<Vec<i64>>> {
        let index: ExprMap<i64> = symbols
            .iter()
            .enumerate()
            .map(|(i, s)| (s.clone(), i as i64 + 1))
            .collect();
        let lookup = |e: &Expr| {
            index
                .get(e)
                .copied()
                // SymPy's `dict` lookup: `KeyError(key)`.
                .ok_or_else(|| Error::KeyExpr(e.clone()))
        };
        clauses
            .iter()
            .map(|c| {
                let lits = disjuncts(c)
                    .iter()
                    .map(|a| match a.node() {
                        Node::Compound(Compound::Not, x) => lookup(&x[0]).map(|i| -i),
                        _ => lookup(a),
                    })
                    .collect::<Result<Vec<i64>>>()?;
                Ok(py_set_order(lits))
            })
            .collect()
    }
    fn dpll_satisfiable(&self, e: &Expr) -> Result<Option<ExprModel>> {
        let clauses = conjuncts(self, &self.to_cnf(e, false, false)?);
        if clauses.iter().any(|c| truth(c) == Some(false)) {
            return Ok(None);
        }
        let mut symbols = find_predicates(e);
        symbols.sort_by_cached_key(sort_key);
        let ints = self
            .to_int_repr(&clauses, &symbols)?
            .into_iter()
            .map(|row| row.into_iter().map(bela_core::Integer::from).collect())
            .collect();
        let all: Symbols = (1..=symbols.len() as i64)
            .map(bela_core::Integer::from)
            .collect();
        let Some(m) = dpll_int_repr(ints, all, Model::default()) else {
            return Ok(None);
        };
        Ok(Some(
            m.0.into_iter()
                .map(|(k, v)| {
                    (
                        symbols[k.to_i64().expect("encoded variable") as usize - 1].clone(),
                        v,
                    )
                })
                .collect(),
        ))
    }
}
