//! `partition` and `motzkin`.
#[allow(unused_imports)]
use crate::prelude::*;

use super::seq;
use super::{func_err, integer, is_int_one, value_error};
use crate::assume::facts;
use crate::error::Error;
use crate::expr::{Expr, Func, Node};

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait NumbersPartitionContextInternal {
    /// `partition.eval(n)`.
    fn eval_partition(&self, n: &Expr) -> Option<Expr>;
    /// `partition._eval_Mod(q)`: Ramanujan's congruences.
    fn partition_mod(&self, p: &Expr, q: &Expr) -> Option<Expr>;
    /// `motzkin.eval(n)`: `M_(n-1)` (SymPy's indexing), for an integer
    /// `n >= 0`.
    fn eval_motzkin(&self, n: &Expr) -> Option<Expr>;
}

impl NumbersPartitionContextInternal for crate::Context {
    fn eval_partition(&self, n: &Expr) -> Option<Expr> {
        let f = facts(n);
        if f.integer() == Some(false) {
            return func_err(Error::Type("n should be an integer".into()));
        }
        if f.negative() == Some(true) {
            return Some(self.zero());
        }
        if f.zero() == Some(true) || is_int_one(n) {
            return Some(self.one());
        }
        let v = integer(n)?.to_i64()?;
        Some(self.big(super::unless_stopped(|| seq::partition_checked(v as u64))?))
    }
    fn partition_mod(&self, p: &Expr, q: &Expr) -> Option<Expr> {
        let Node::Func(Func::Partition, a) = p.node() else {
            return None;
        };
        let qv = integer(q)?.to_i64()?;
        for (m, rem) in [(5, 4), (7, 5), (11, 6)] {
            if qv == m {
                let r = self.func_(Func::Mod, vec![a[0].clone(), q.clone()]);
                if integer(&r).and_then(|i| i.to_i64()) == Some(rem) {
                    return Some(self.zero());
                }
            }
        }
        None
    }
    fn eval_motzkin(&self, n: &Expr) -> Option<Expr> {
        let msg = "The provided number must be a positive integer";
        let Some(v) = integer(n).and_then(|i| i.to_i64()) else {
            return value_error(msg);
        };
        if v < 0 {
            return value_error(msg);
        }
        if v == 0 {
            return Some(self.one());
        }
        let m = seq::motzkin_numbers(v as u64 - 1).pop()?;
        Some(self.big(m))
    }
}
