//! `DFT(n)` and `IDFT(n)`, the unitary discrete Fourier transform
//! matrices (`fourier.py`).
//!
//! Ported from SymPy 1.14, Copyright (c) SymPy Development Team,
//! BSD-3-Clause.

use super::{MatClass, raw};
use crate::error::Result;
use crate::expr::{Context, Expr, Func, Special};

/// `DFT(n)` or `IDFT(n)` (`inverse`): `n` must be a dimension.
pub fn new(ctx: &Context, n: &Expr, inverse: bool) -> Result<Expr> {
    super::shape::check_dim(n)?;
    let c = if inverse {
        MatClass::IDFT
    } else {
        MatClass::DFT
    };
    Ok(raw(ctx, c, vec![n.clone()]))
}

/// `_entry(i, j)`: `w**(i*j)/sqrt(n)` with `w = exp(-2*pi*I/n)` (for the
/// inverse, `w**(-i*j)`).
pub fn entry(e: &Expr, i: &Expr, j: &Expr, inverse: bool) -> Result<Expr> {
    let ctx = e.context();
    let n = &e.args()[0];
    let arg = ctx.div_(
        &ctx.mul_(vec![
            ctx.int(-2),
            ctx.special(Special::Pi),
            ctx.special(Special::ImaginaryUnit),
        ]),
        n,
    );
    let w = ctx.func(Func::Exp, &[arg])?;
    let mut ij = ctx.mul_(vec![i.clone(), j.clone()]);
    if inverse {
        ij = ctx.neg_(&ij);
    }
    let half = ctx.rat(1.into(), 2.into());
    Ok(ctx.div_(&ctx.pow_(&w, &ij), &ctx.pow_(n, &half)))
}

/// `_eval_inverse()`: `IDFT(n)` of `DFT(n)` and back.
pub fn inverse(e: &Expr, inverse: bool) -> Expr {
    raw(
        &e.context(),
        if inverse {
            MatClass::DFT
        } else {
            MatClass::IDFT
        },
        e.args().to_vec(),
    )
}
