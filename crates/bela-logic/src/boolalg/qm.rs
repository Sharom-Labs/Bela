//! `SOPform` and `POSform` (`sympy.logic.boolalg`) from their term lists:
//! `_input_to_binlist`'s integers, bit lists and variable assignments,
//! then the Quine-McCluskey forms ([`Context::sop_form`],
//! [`Context::pos_form`]).
#[allow(unused_imports)]
use crate::prelude::*;

use super::Bits;
use crate::error::{Error, Result};
use crate::expr::Expr;

/// A term of `SOPform`/`POSform`'s lists.
#[derive(Clone, Debug)]
pub enum QmTerm {
    /// An integer: its binary digits.
    Int(crate::Integer),
    /// The bits, one per variable.
    Bits(Vec<i64>),
    /// A dict of some variables' values; the rest take every value.
    Dict(Vec<(Expr, i64)>),
}

/// The binary digits of `n`, most significant first, zero-padded to
/// `width` (`ibin(n, width)`, with its errors).
fn ibin(n: &crate::Integer, width: usize) -> Result<Bits> {
    if n.is_negative() {
        return Err(Error::InvalidArgument(
            "negative numbers are not allowed".into(),
        ));
    }
    let big = n.to_big();
    let len = big.bits();
    if len > width as u64 {
        return Err(Error::InvalidArgument(format!("`bits` must be >= {len}")));
    }
    Ok((0..width as u64)
        .rev()
        .map(|i| i64::from(big.bit(i)))
        .collect())
}

/// The `width`-digit binary form of the machine-size `n`.
fn ibin_small(n: u64, width: usize) -> Bits {
    (0..width).rev().map(|i| ((n >> i) & 1) as i64).collect()
}

/// `_input_to_binlist(inputs, variables)`.
pub fn qm_binlist(vars: &[Expr], inputs: &[QmTerm]) -> Result<Vec<Bits>> {
    let n = vars.len();
    let mut out = Vec::new();
    for val in inputs {
        match val {
            QmTerm::Int(i) => out.push(ibin(i, n)?),
            QmTerm::Dict(d) => {
                let mut free: Vec<usize> = (0..n).collect();
                for (k, _) in d {
                    match free.iter().position(|&i| vars[i] == *k) {
                        Some(p) => {
                            free.remove(p);
                        }
                        None => {
                            return Err(Error::InvalidArgument(
                                "list.remove(x): x not in list".into(),
                            ));
                        }
                    }
                }
                for combo in 0..(1u64 << free.len()) {
                    let fb = ibin_small(combo, free.len());
                    let row = (0..n)
                        .map(|i| match free.iter().position(|&f| f == i) {
                            Some(k) => fb[k],
                            None => {
                                d.iter()
                                    .rev()
                                    .find(|(k, _)| *k == vars[i])
                                    .expect("an assigned variable")
                                    .1
                            }
                        })
                        .collect();
                    out.push(row);
                }
            }
            QmTerm::Bits(row) => {
                if row.len() != n {
                    return Err(Error::InvalidArgument(format!(
                        "Each term must contain {n} bits as there are\n{n} variables (or be an integer)."
                    )));
                }
                out.push(row.clone());
            }
        }
    }
    Ok(out)
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait BoolalgQmContext {
    /// `SOPform(variables, minterms, dontcares)` (`sop`) or `POSform`.
    fn qm_form(
        &self,
        vars: &[Expr],
        minterms: &[QmTerm],
        dontcares: &[QmTerm],
        sop: bool,
    ) -> Result<Expr>;
}

impl BoolalgQmContext for crate::Context {
    fn qm_form(
        &self,
        vars: &[Expr],
        minterms: &[QmTerm],
        dontcares: &[QmTerm],
        sop: bool,
    ) -> Result<Expr> {
        if minterms.is_empty() {
            return Ok(self.boolean(false));
        }
        let minterms = qm_binlist(vars, minterms)?;
        let dontcares = qm_binlist(vars, dontcares)?;
        for d in &dontcares {
            if minterms.contains(d) {
                return Err(Error::InvalidArgument(format!(
                    "{d:?} in minterms is also in dontcares"
                )));
            }
        }
        if vars.is_empty() {
            return Err(Error::Index("tuple index out of range".into()));
        }
        if sop {
            self.sop_form(vars, &minterms, &dontcares)
        } else {
            self.pos_form(vars, &minterms, &dontcares)
        }
    }
}
