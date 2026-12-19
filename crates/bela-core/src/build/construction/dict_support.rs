//! Ordered Dict construction/access shared by series and statistics.
use crate::{Context, Expr, Node, Result};

/// `Dict(items)`, owned by the engine in both adapters.
pub fn build_dict(c: &Context, items: Vec<(Expr, Expr)>) -> Result<Expr> {
    crate::containers::dict(c, items)
}

/// The items of a `Dict` node, in its order.
pub fn dict_items(e: &Expr) -> Option<Vec<(Expr, Expr)>> {
    match e.node() {
        Node::Opaque(c, _) if c.name() == "Dict" => Some(
            crate::containers::dict_ordered_pairs(e)
                .iter()
                .map(|t| (t.args()[0].clone(), t.args()[1].clone()))
                .collect(),
        ),
        _ => None,
    }
}
