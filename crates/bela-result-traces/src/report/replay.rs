//! Structural replay is deliberately separate from checking mathematical
//! evidence. Applying a recorded replacement never evaluates its ancestors.

use bela_core::{Compound, Context, Error, Expr, Node, Result, order::sympy_args};

use super::{Rewrite, Step};

impl Rewrite {
    /// Apply the stored replacement to the given tree at the child indices
    /// exposed by `args`. A stale location or mismatched subtree is an error,
    /// rather than an invitation to find a similar occurrence elsewhere.
    pub fn replay(&self, source: &Expr) -> Result<Expr> {
        let c = source.context();
        c.check(&self.before)?;
        c.check(&self.after)?;
        let mut node = source.clone();
        let mut parents = Vec::with_capacity(self.position.len());
        for &index in self.position.iter() {
            let args = sympy_args(&node);
            let next = args.get(index).ok_or_else(|| {
                Error::InvalidArgument("rewrite position is outside the expression".into())
            })?;
            let next = next.clone();
            parents.push((node, args, index));
            node = next;
        }
        if node != self.before {
            return Err(Error::InvalidArgument(
                "rewrite input does not match the subtree at its position".into(),
            ));
        }
        let mut replacement = self.after.clone();
        for (parent, mut args, index) in parents.into_iter().rev() {
            args[index] = replacement;
            replacement = rebuild(&c, &parent, args)?;
        }
        Ok(replacement)
    }
}

/// For sums and products use an ordered unevaluated node. In particular,
/// inserting 0 in a sum must not immediately erase that child or move other
/// children before the separate normalization records can be applied.
pub(super) fn rebuild(c: &Context, parent: &Expr, args: Vec<Expr>) -> Result<Expr> {
    Ok(match parent.node() {
        Node::Add(_) => c.ordered_assoc(args, Node::Add, 0),
        Node::Mul(_) => c.ordered_assoc(args, Node::Mul, 1),
        Node::Pow(_) => c.raw_pow(&args[0], &args[1]),
        Node::Func(f, _) => c.intern(Node::Func(*f, args.into())),
        Node::Apply(f, _) => c.intern(Node::Apply(f.clone(), args.into())),
        // Subs uses special interning, and extension/opaque constructors may
        // project a different argument tree. Decline those rather than
        // pretending their exposed arguments can be rebuilt without hooks.
        Node::Compound(kind, _) if !matches!(kind, Compound::Subs | Compound::Ext(_)) => {
            c.intern(Node::Compound(*kind, args.into()))
        }
        _ => {
            return Err(Error::Unsupported(
                "cannot structurally replay through this expression head".into(),
            ));
        }
    })
}

impl<E> Step<E> {
    /// Reconstruct the accepted candidate from the recorded local changes.
    /// Rejected steps have no candidate. A trace with a gap fails closed.
    pub fn replay(&self) -> Result<Option<Expr>> {
        let Some(expected) = self.after() else {
            return Ok(None);
        };
        let mut expression = self.before.clone();
        for rewrite in self.rewrites() {
            expression = rewrite.replay(&expression)?;
        }
        if expression != *expected {
            return Err(Error::InvalidArgument(
                "rewrite sequence does not reach the accepted result".into(),
            ));
        }
        Ok(Some(expression))
    }
}
