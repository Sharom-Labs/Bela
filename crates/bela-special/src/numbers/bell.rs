//! `bell`: the Bell numbers, the Bell polynomials and the incomplete
//! (partial) Bell polynomials of the second kind.
#[allow(unused_imports)]
use crate::prelude::*;

use std::collections::HashMap;

use super::func_err;
use super::seq;
use super::{integer, is_special, value_error};
use crate::assume::facts;
use crate::error::Error;
use crate::expr::{Compound, Expr, Node, Special};
use crate::number::Integer;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait NumbersBellContextInternal {
    /// `bell.eval(n, k_sym=None, symbols=None)`.
    fn eval_bell(&self, n: &Expr, k_sym: Option<&Expr>, symbols: Option<&Expr>) -> Option<Expr>;
    /// `bell._bell_incomplete_poly(n, k, symbols)`.
    fn bell_incomplete(
        &self,
        n: i64,
        k: i64,
        symbols: &[Expr],
        memo: &mut HashMap<(i64, i64), Expr>,
    ) -> crate::Result<Expr>;
}

impl NumbersBellContextInternal for crate::Context {
    fn eval_bell(&self, n: &Expr, k_sym: Option<&Expr>, symbols: Option<&Expr>) -> Option<Expr> {
        if is_special(n, Special::Infinity) {
            if k_sym.is_none() {
                return Some(n.clone());
            }
            return value_error("Bell polynomial is not defined");
        }
        let f = facts(n);
        if f.negative() == Some(true) || f.integer() == Some(false) {
            return value_error("a non-negative integer expected");
        }
        let ni = integer(n)?;
        if ni.is_negative() {
            return None;
        }
        let nv = ni.to_i64()? as u64;
        // The row of Stirling numbers takes above 8 GB before the first step.
        if nv > 1 << 28 && symbols.is_none() {
            return func_err(Error::Memory);
        }
        let Some(k) = k_sym else {
            return Some(self.big(seq::bell(nv)));
        };
        let Some(symbols) = symbols else {
            // sum(S(n, j) * x**j)
            return Some(self.int_poly_expr(&seq::stirling2_row(nv), k));
        };
        let Some(kv) = integer(k).and_then(Integer::to_i64) else {
            return func_err(Error::Type(format!(
                "int() argument must be a string, a bytes-like object or a real number, not \
                 '{}'",
                crate::order::class_name(k)
            )));
        };
        let syms: Vec<Expr> = match symbols.node() {
            Node::Compound(Compound::Tuple, a) => a.to_vec(),
            _ => crate::order::sympy_args(symbols),
        };
        let mut memo = HashMap::new();
        match self.bell_incomplete(nv as i64, kv, &syms, &mut memo) {
            Ok(r) => Some(r),
            Err(e) => func_err(e),
        }
    }
    fn bell_incomplete(
        &self,
        n: i64,
        k: i64,
        symbols: &[Expr],
        memo: &mut HashMap<(i64, i64), Expr>,
    ) -> crate::Result<Expr> {
        if n == 0 && k == 0 {
            return Ok(self.one());
        }
        if n == 0 || k == 0 {
            return Ok(self.zero());
        }
        if let Some(r) = memo.get(&(n, k)) {
            return Ok(r.clone());
        }
        let mut s = self.zero();
        let mut a = self.one();
        for m in 1..(n - k + 2) {
            let b = self.bell_incomplete(n - m, k - 1, symbols, memo)?;
            let x = usize::try_from(m - 1)
                .ok()
                .and_then(|i| symbols.get(i))
                .ok_or_else(|| Error::Index("tuple index out of range".into()))?;
            s = self.add_(vec![s, self.mul_(vec![a.clone(), b, x.clone()])]);
            a = self.div_(&self.mul_(vec![a, self.int(n - m)]), &self.int(m));
        }
        let r = self.expand_mul_deep(&s);
        memo.insert((n, k), r.clone());
        Ok(r)
    }
}
