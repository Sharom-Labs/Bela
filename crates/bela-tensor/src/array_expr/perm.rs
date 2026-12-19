//! Permutations of axes: SymPy's `Permutation` objects as array forms,
//! the operations the array expressions use, and the `Permutation` node.
#[allow(unused_imports)]
use crate::prelude::*;

use bela_combinatorics::perm::{self as cp, Af, forms};

use crate::error::{Error, Result};
use crate::expr::{Context, Expr};
use bela_matrices::expressions::permutation as mp;

/// The array form of a `Permutation` node.
pub fn af_of(e: &Expr) -> Result<Af> {
    mp::array_form(e).ok_or_else(|| Error::Type(format!("{e} is not a Permutation")))
}

/// The `Permutation` node of the array form `af`.
pub fn node(ctx: &Context, af: &[usize]) -> Result<Expr> {
    mp::permutation_node(ctx, af)
}

/// `Permutation(array_form)`, checked as SymPy checks it.
pub fn from_array(a: &[i64]) -> Result<Af> {
    forms::from_array(a, None).map_err(comb_err)
}

/// `Permutation(cycles, size=size)`.
pub fn from_cycles(cycles: &[Vec<usize>], size: Option<usize>) -> Result<Af> {
    let c: Vec<Vec<i64>> = cycles
        .iter()
        .map(|c| c.iter().map(|&i| i as i64).collect())
        .collect();
    if c.is_empty() {
        return Ok(cp::identity(size.unwrap_or(0)));
    }
    forms::from_cycles(&c, size.map(|s| s as i64)).map_err(comb_err)
}

/// `p*q`: `p`, then `q`.
pub fn mul(p: &[usize], q: &[usize]) -> Af {
    cp::mul(p, q)
}

/// `_af_invert(a)`.
pub fn invert(a: &[usize]) -> Af {
    cp::invert(a)
}

/// `p.cyclic_form`.
pub fn cyclic_form(a: &[usize]) -> Vec<Vec<usize>> {
    forms::cyclic_form(a)
}

/// `Permutation(n)`: the identity on `0..=n`.
pub fn identity(n: usize) -> Af {
    cp::identity(n)
}

fn comb_err(e: bela_combinatorics::Error) -> Error {
    match e.kind {
        bela_combinatorics::ErrorKind::Type => Error::Type(e.message),
        bela_combinatorics::ErrorKind::NotImplemented => Error::NotImplemented(e.message),
        bela_combinatorics::ErrorKind::Index => Error::Index(e.message),
        bela_combinatorics::ErrorKind::Value => Error::InvalidArgument(e.message),
    }
}
