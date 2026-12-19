//! `TensorSymmetry` (a BSGS of the slot symmetries), the deprecated
//! `tensorsymmetry` and `TensorType`.
#[allow(unused_imports)]
use crate::prelude::*;

use bela_combinatorics::perm::Af;
use bela_combinatorics::tensor_can::bsgs;

use super::{T, raw, value_error};
use crate::array_expr::perm as aperm;
use crate::error::{Error, Result};
use crate::expr::{Context, Expr};

/// `TensorSymmetry(base, generators)`.
pub fn symmetry(ctx: &Context, base: &[usize], gens: &[Af]) -> Result<Expr> {
    let b: Vec<Expr> = base.iter().map(|&i| ctx.int(i as i64)).collect();
    let g = gens
        .iter()
        .map(|a| aperm::node(ctx, a))
        .collect::<Result<Vec<_>>>()?;
    Ok(raw(
        ctx,
        T::TensorSymmetry,
        vec![ctx.tuple(&b)?, ctx.tuple(&g)?],
    ))
}

/// `TensorSymmetry(base, generators)` from given nodes (a `Tuple` of
/// integers and a `Tuple` of permutations).
pub fn symmetry_from(ctx: &Context, base: &Expr, gens: &Expr) -> Expr {
    raw(ctx, T::TensorSymmetry, vec![base.clone(), gens.clone()])
}

/// The base of a symmetry.
pub fn base(s: &Expr) -> Result<Vec<usize>> {
    s.args()[0]
        .args()
        .iter()
        .map(|x| {
            super::as_i64(x)
                .and_then(|i| usize::try_from(i).ok())
                .ok_or_else(|| Error::Type("base must hold integers".into()))
        })
        .collect()
}

/// The generators of a symmetry, in array form.
pub fn generators(s: &Expr) -> Result<Vec<Af>> {
    s.args()[1].args().iter().map(aperm::af_of).collect()
}

/// `symmetry.rank`: `generators[0].size - 2`.
pub fn rank(s: &Expr) -> Result<i64> {
    let g = s.args()[1]
        .args()
        .first()
        .ok_or_else(|| Error::Index("tuple index out of range".into()))?;
    Ok(aperm::af_of(g)?.len() as i64 - 2)
}

/// `TensorSymmetry.fully_symmetric(rank)` (antisymmetric if `rank < 0`).
pub fn fully_symmetric(ctx: &Context, rank: i64) -> Result<Expr> {
    let (b, g) = match rank {
        0 => (vec![], vec![aperm::identity(2)]),
        r if r > 0 => bsgs::symmetric_group_sgs(r as usize, false),
        r => bsgs::symmetric_group_sgs((-r) as usize, true),
    };
    symmetry(ctx, &b, &g)
}

/// `TensorSymmetry.direct_product(*args)`.
pub fn direct_product(ctx: &Context, args: &[i64]) -> Result<Expr> {
    let mut base: Vec<usize> = vec![];
    let mut sgs: Vec<Af> = vec![aperm::identity(2)];
    for &a in args {
        let (b2, g2) = match a {
            0 => continue,
            a if a > 0 => bsgs::symmetric_group_sgs(a as usize, false),
            a => bsgs::symmetric_group_sgs((-a) as usize, true),
        };
        (base, sgs) = bsgs::bsgs_direct_product(&base, &sgs, &b2, &g2, true);
    }
    symmetry(ctx, &base, &sgs)
}

/// `TensorSymmetry.riemann()`.
pub fn riemann(ctx: &Context) -> Result<Expr> {
    let (b, g) = bsgs::riemann_bsgs();
    symmetry(ctx, &b, &g)
}

/// `TensorSymmetry.no_symmetry(rank)`.
pub fn no_symmetry(ctx: &Context, rank: i64) -> Result<Expr> {
    symmetry(ctx, &[], &[aperm::identity((rank + 2).max(0) as usize)])
}

/// `tensorsymmetry(*args)` (deprecated): Young tableaux shapes.
pub fn tensorsymmetry(ctx: &Context, shapes: &[Vec<i64>]) -> Result<Expr> {
    if shapes.is_empty() {
        return symmetry(ctx, &[], &[aperm::identity(2)]);
    }
    let tableau = |a: &[i64]| -> Result<(Vec<usize>, Vec<Af>)> {
        if a.len() == 1 {
            return Ok(bsgs::symmetric_group_sgs(a[0].max(0) as usize, true));
        }
        if a.iter().all(|&x| x == 1) {
            return Ok(bsgs::symmetric_group_sgs(a.len(), false));
        }
        if a == [2, 2] {
            return Ok(bsgs::riemann_bsgs());
        }
        Err(Error::NotImplemented(String::new()))
    };
    let (mut base, mut sgs) = tableau(&shapes[0])?;
    for a in &shapes[1..] {
        let (bx, gx) = tableau(a)?;
        // SymPy's `gens[0]` fails on the empty generators of a rank 0 tableau.
        (base, sgs) = bsgs::try_bsgs_direct_product(&base, &sgs, &bx, &gx, true)
            .ok_or_else(|| Error::Index("list index out of range".into()))?;
    }
    symmetry(ctx, &base, &sgs)
}

/// `TensorType(index_types, symmetry)` (deprecated).
pub fn tensor_type(ctx: &Context, index_types: Vec<Expr>, sym: &Expr) -> Result<Expr> {
    if rank(sym)? != index_types.len() as i64 {
        return Err(value_error("AssertionError"));
    }
    Ok(raw(
        ctx,
        T::TensorType,
        vec![ctx.tuple(&index_types)?, sym.clone()],
    ))
}
