//! The `match` dicts of the system solvers: SymPy's ordered dicts of
//! heterogeneous values, kept as such so the port reads like the source.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::expr::Expr;
use crate::matrix_data::Matrix;

#[derive(Clone, Debug, PartialEq)]
pub enum Val {
    Expr(Expr),
    Bool(bool),
    Int(i64),
    Str(String),
    Mat(Matrix),
    Exprs(Vec<Expr>),
    /// `{func: order}`.
    Order(Vec<(Expr, usize)>),
    /// `canon_eqs`: several canonical systems.
    Systems(Vec<Vec<Expr>>),
    None,
}

/// A Python dict with string keys, in insertion order.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Dict(pub Vec<(String, Val)>);

impl Dict {
    pub fn new() -> Dict {
        Dict(vec![])
    }

    pub fn set(&mut self, k: &str, v: Val) {
        match self.0.iter_mut().find(|(a, _)| a == k) {
            Some(e) => e.1 = v,
            None => self.0.push((k.to_string(), v)),
        }
    }

    pub fn get(&self, k: &str) -> Option<&Val> {
        self.0.iter().find(|(a, _)| a == k).map(|(_, v)| v)
    }

    pub fn has(&self, k: &str) -> bool {
        self.get(k).is_some()
    }

    pub fn pop(&mut self, k: &str) -> Option<Val> {
        let i = self.0.iter().position(|(a, _)| a == k)?;
        Some(self.0.remove(i).1)
    }

    pub fn update(&mut self, o: Dict) {
        for (k, v) in o.0 {
            self.set(&k, v);
        }
    }

    pub fn expr(&self, k: &str) -> Option<Expr> {
        match self.get(k) {
            Some(Val::Expr(e)) => Some(e.clone()),
            _ => None,
        }
    }

    pub fn mat(&self, k: &str) -> Option<Matrix> {
        match self.get(k) {
            Some(Val::Mat(m)) => Some(m.clone()),
            _ => None,
        }
    }

    pub fn str(&self, k: &str) -> Option<String> {
        match self.get(k) {
            Some(Val::Str(s)) => Some(s.clone()),
            _ => None,
        }
    }

    pub fn bool(&self, k: &str) -> bool {
        matches!(self.get(k), Some(Val::Bool(true)))
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}
