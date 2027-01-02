//! Public-value equality and instance identity comparisons.

use super::*;

/// Whether two nodes of an extension class with private storage slots agree
/// on their public arguments (they are then equal: variants of one value).
pub(super) fn same_public_value(a: &Node, b: &Node) -> bool {
    match (a, b) {
        (Node::Compound(Compound::Ext(h), x), Node::Compound(k, y)) if Compound::Ext(*h) == *k => {
            h.public_args().is_some_and(|n| x[..n] == y[..n])
        }
        // A `NonElementaryIntegral` and the `Integral` it is about.
        (Node::Compound(j, x), Node::Compound(k, y)) if j.is_integral() && k.is_integral() => {
            x == y
        }
        _ => false,
    }
}

/// Whether two equal nodes are the same object: their children are the
/// same nodes and their symbols have the same given assumptions.
pub(super) fn identical(a: &Node, b: &Node) -> bool {
    match (a, b) {
        (Node::Symbol(x), Node::Symbol(y)) => {
            x.given == y.given && x.name == y.name && x.kind == y.kind && x.name_repr == y.name_repr
        }
        (Node::Compound(j, _), Node::Compound(k, _)) if j.is_integral() && j != k => false,
        // Extension classes with private slots: every stored argument.
        (Node::Compound(Compound::Ext(h), x), Node::Compound(Compound::Ext(g), y))
            if h.public_args().is_some() && g.public_args().is_some() =>
        {
            x.iter().zip(y.iter()).all(|(x, y)| Arc::ptr_eq(&x.0, &y.0))
        }
        (Node::Opaque(c, x), Node::Opaque(_, y))
            if c.def().as_any().is::<crate::containers::NativeDict>() =>
        {
            x.len() == y.len() && x.iter().zip(y.iter()).all(|(x, y)| Arc::ptr_eq(&x.0, &y.0))
        }
        _ => a
            .args()
            .iter()
            .zip(b.args())
            .all(|(x, y)| Arc::ptr_eq(&x.0, &y.0)),
    }
}
