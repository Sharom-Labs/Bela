//! StateSpace's four public matrices and private instance identity.
#[allow(unused_imports)]
use crate::prelude::*;
use crate::{Error, Expr, Node, Result};
use std::sync::atomic::{AtomicI64, Ordering};
static NEXT_INSTANCE: AtomicI64 = AtomicI64::new(0);

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait ControlStateSpaceContextInternal {
    fn control_state_space_new(&self, args: Vec<Expr>) -> Result<Expr>;
}

impl ControlStateSpaceContextInternal for crate::Context {
    fn control_state_space_new(&self, mut args: Vec<Expr>) -> Result<Expr> {
        if args.len() != 4 {
            return Err(Error::Type("StateSpace requires four matrices".into()));
        }
        let mut dims = Vec::new();
        for a in &args {
            let mat = bela_core::matrix_node::to_matrix(a).map_err(|_| {
                Error::Type("A, B, C and D inputs must all be sympy Matrices.".into())
            })?;
            dims.push((mat.rows, mat.cols));
        }
        let [a, b, c, d] = &dims[..] else {
            unreachable!()
        };
        for (bad, message) in [
            (a.0 != a.1, "Matrix A must be a square matrix."),
            (
                a.0 != b.0,
                "Matrices A and B must have the same number of rows.",
            ),
            (
                c.0 != d.0,
                "Matrices C and D must have the same number of rows.",
            ),
            (
                a.1 != c.1,
                "Matrices A and C must have the same number of columns.",
            ),
            (
                b.1 != d.1,
                "Matrices B and D must have the same number of columns.",
            ),
        ] {
            if bad {
                return Err(Error::Shape(message.into()));
            }
        }
        args.push(self.int(NEXT_INSTANCE.fetch_add(1, Ordering::Relaxed)));
        Ok(self.intern_physics(Node::Compound(
            crate::control::head::STATE_SPACE,
            args.into(),
        )))
    }
}
