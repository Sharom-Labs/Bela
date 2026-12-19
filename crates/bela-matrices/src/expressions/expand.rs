//! `expand()` of matrix expressions: products distributed over sums
//! (`Mul._eval_expand_mul` on a `MatMul`), canonicalized as `MatMul.expand`
//! and `MatAdd.expand` do; with `kroneckerproduct`, Kronecker products
//! distributed over sums too.

use super::{MatClass, class, raw};
use crate::error::Result;
use crate::expr::{Expr, Node};

/// The factor alternatives of a product to distribute: the terms of each
/// sum (matrix or scalar), each other factor alone.
fn alternatives(args: &[Expr]) -> Vec<Vec<Expr>> {
    args.iter()
        .map(|a| match a.node() {
            Node::Add(_) => crate::order::sympy_args(a),
            _ if super::is(a, MatClass::MatAdd) => a.args().to_vec(),
            _ => vec![a.clone()],
        })
        .collect()
}

/// Every choice of one alternative per factor, in order.
fn products(alts: &[Vec<Expr>]) -> Vec<Vec<Expr>> {
    let mut out: Vec<Vec<Expr>> = vec![vec![]];
    for alt in alts {
        let mut next = Vec::with_capacity(out.len() * alt.len());
        for prefix in &out {
            for x in alt {
                let mut p = prefix.clone();
                p.push(x.clone());
                next.push(p);
            }
        }
        out = next;
    }
    out
}

/// `e.expand()`, for a matrix expression; `kron` is the
/// `kroneckerproduct=True` hint.
pub fn expand(e: &Expr, kron: bool) -> Result<Expr> {
    let ctx = e.context();
    let args = e
        .args()
        .iter()
        .map(|a| {
            if super::is_matrix(a) || class(a).is_some() {
                expand(a, kron)
            } else if crate::traverse::post_order(std::slice::from_ref(a))
                .iter()
                .any(super::is_matrix)
            {
                Ok(a.clone())
            } else {
                ctx.expand(a)
            }
        })
        .collect::<Result<Vec<_>>>()?;
    let e = if args.as_slice() == e.args() {
        e.clone()
    } else {
        ctx.rebuild(e.node(), args)?
    };
    match class(&e) {
        Some(MatClass::MatMul) => {
            // `fraction` rebuilds the product with `Mul`, whose
            // postprocessor puts the scalars into an explicit matrix.
            let e = if e.args().iter().any(super::is_explicit) {
                super::ops::postprocess(&ctx, e.args().to_vec(), true)?
            } else {
                e
            };
            if super::is_explicit(&e) {
                // `expand` repeats until nothing changes: the entries too.
                let m = crate::matrix_node::to_matrix(&e)?;
                let data = m
                    .data
                    .iter()
                    .map(|x| ctx.expand(x))
                    .collect::<Result<Vec<_>>>()?;
                return crate::matrix_node::new(&ctx, m.rows, m.cols, data);
            }
            if !super::is(&e, MatClass::MatMul) {
                return Ok(e);
            }
            let terms = products(&alternatives(e.args()));
            if terms.len() == 1 {
                return super::matmul::canonicalize(&e);
            }
            let terms = terms
                .into_iter()
                .map(|t| {
                    let m = super::matmul::new(&ctx, t, true)?;
                    // `expand` repeats until nothing changes: a term with
                    // an explicit matrix takes in its scalars
                    let m = super::matmul::canonicalize(&m)?;
                    if super::is(&m, MatClass::MatMul) && m.args().iter().any(super::is_explicit) {
                        expand(&m, kron)
                    } else {
                        Ok(m)
                    }
                })
                .collect::<Result<Vec<_>>>()?;
            super::matadd::new_evaluated(&ctx, terms)
        }
        Some(MatClass::MatAdd) => super::matadd::canonicalize(&e),
        Some(MatClass::KroneckerProduct) if kron => {
            let terms = products(&alternatives(e.args()));
            if terms.len() == 1 {
                return Ok(super::matadd::flatten(&e));
            }
            let terms: Vec<Expr> = terms
                .into_iter()
                .map(|t| raw(&ctx, MatClass::KroneckerProduct, t))
                .collect();
            super::matadd::new_evaluated(&ctx, terms)
        }
        _ => Ok(e),
    }
}
