//! The hidden frozenset used by Boolean preorder traversal.
use crate::python_hash::py_set_order_by;
use crate::python_hash::py_set_union_order_by;
use crate::python_hash::structural_hash;
use crate::{Context, Expr};

impl Context {
    pub fn boolean_frozenset_order(&self, args: &[Expr], from_set: bool) -> Vec<Expr> {
        let hashes = args
            .iter()
            .map(|a| structural_hash(a).map(|h| (a.clone(), h)))
            .collect::<Option<Vec<_>>>();
        let Some(hashes) = hashes else {
            return args.to_vec();
        };
        let result = if from_set {
            py_set_union_order_by(vec![], hashes, |(_, h)| *h)
        } else {
            py_set_order_by(hashes, |(_, h)| *h)
        };
        result.into_iter().map(|(a, _)| a).collect()
    }
}
