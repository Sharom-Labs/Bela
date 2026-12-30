//! Structural Boolean helpers required by Piecewise and kernel class protocols.
//! Truth-table minimization and ANF belong to bela-logic.
use crate::error::Result;
use crate::expr::{Compound, Context, Expr, Node};
use crate::order::sympy_args;

/// `isinstance(e, BooleanFunction)`.
pub fn is_boolean_function(e: &Expr) -> bool {
    matches!(
        e.node(),
        Node::Compound(
            Compound::And
                | Compound::Or
                | Compound::Not
                | Compound::Xor
                | Compound::Implies
                | Compound::Equivalent
                | Compound::Nand
                | Compound::Nor
                | Compound::Xnor
                | Compound::ITE,
            _
        )
    )
}

pub fn is_kind(e: &Expr, k: Compound) -> bool {
    matches!(e.node(), Node::Compound(kk, _) if *kk == k)
}

/// `is_literal(expr)`.
pub fn is_literal(e: &Expr) -> bool {
    match e.node() {
        Node::Compound(Compound::Not, a) => is_literal(&a[0]),
        Node::Compound(Compound::AppliedPredicate, _) => true,
        _ if e.args().is_empty() => true,
        _ if is_boolean_function(e) => false,
        _ => sympy_args(e).iter().all(|a| a.args().is_empty()),
    }
}

/// `_is_form(expr, function1, function2)`.
pub fn is_form(e: &Expr, f1: Compound, f2: Compound) -> bool {
    let vals = if is_kind(e, f1) {
        sympy_args(e)
    } else {
        vec![e.clone()]
    };
    for lit in vals {
        if is_kind(&lit, f2) {
            if !sympy_args(&lit).iter().all(is_literal) {
                return false;
            }
        } else if !is_literal(&lit) {
            return false;
        }
    }
    true
}

/// `is_cnf(expr)`.
pub fn is_cnf(e: &Expr) -> bool {
    is_form(e, Compound::And, Compound::Or)
}

impl Context {
    pub fn boolean_kind_args(&self, k: Compound, args: Vec<Expr>) -> Result<Expr> {
        match k {
            Compound::And => self.and_or(true, args),
            Compound::Or => self.and_or(false, args),
            Compound::Xor => self.xor(args),
            _ => unreachable!("And, Or or Xor"),
        }
    }

    /// `_distribute((expr, outer, inner))`.
    fn boolean_distribute(&self, e: &Expr, outer: Compound, inner: Compound) -> Result<Expr> {
        // The normal form can be exponentially long.
        crate::interrupt::check_signals()?;
        if is_kind(e, inner) {
            let args = sympy_args(e);
            let Some(conj) = args.iter().find(|a| is_kind(a, outer)).cloned() else {
                return Ok(e.clone());
            };
            let rest =
                self.boolean_kind_args(inner, args.into_iter().filter(|a| *a != conj).collect())?;
            let parts = sympy_args(&conj)
                .iter()
                .map(|c| {
                    let x = self.boolean_kind_args(inner, vec![c.clone(), rest.clone()])?;
                    self.boolean_distribute(&x, outer, inner)
                })
                .collect::<Result<Vec<_>>>()?;
            self.boolean_kind_args(outer, parts)
        } else if is_kind(e, outer) {
            let parts = sympy_args(e)
                .iter()
                .map(|x| self.boolean_distribute(x, outer, inner))
                .collect::<Result<Vec<_>>>()?;
            self.boolean_kind_args(outer, parts)
        } else {
            Ok(e.clone())
        }
    }

    /// `distribute_and_over_or(expr)`.
    pub fn distribute_and_over_or(&self, e: &Expr) -> Result<Expr> {
        self.boolean_distribute(e, Compound::And, Compound::Or)
    }

    /// `distribute_or_over_and(expr)`.
    pub fn distribute_or_over_and(&self, e: &Expr) -> Result<Expr> {
        self.boolean_distribute(e, Compound::Or, Compound::And)
    }

    /// Exactly `to_cnf(expr, simplify=false, force=false)`, for Piecewise.
    /// No minimization is needed; non-CNF input uses the installed logic owner.
    pub fn boolean_cnf(&self, e: &Expr) -> Result<Expr> {
        if !is_boolean_function(e) || is_cnf(e) {
            return Ok(e.clone());
        }
        let e = self.to_nnf_opt(e, false)?;
        self.distribute_and_over_or(&e)
    }
}
