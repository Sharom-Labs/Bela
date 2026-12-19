//! Printed forms of shared subexpressions, kept for the rest of the
//! printer's run.
//!
//! An expression DAG can be far smaller than its tree (a linearized
//! multibody model: 1301 distinct nodes printing as 36 million), and
//! printing it naively orders and prints every shared sum and product
//! again at each occurrence. A node's text depends only on the node, the
//! print level as far as floats see it (`level > 1`), the indent level and
//! the settings, so once a node has been printed twice its text is kept.
//! Unmarked host hooks still run as often as SymPy calls them. Explicitly
//! pure hooks may cache their own answers; whole-subtree reuse additionally
//! requires that every hook reached while printing the subtree is pure.

use crate::Expr;

/// The bytes of printed text kept at most; past it, nothing new is kept.
const MAX_BYTES: usize = 64 << 20;

/// `(node, level, indent level, checking, hook-only)`. Native text can
/// clamp level to 2; host hooks keep the full caller level.
pub(super) type Key = (Expr, i64, i64, bool, bool);

#[derive(Default)]
pub(super) struct PrintMemo {
    /// Nodes printed once (their second printing is kept).
    seen: hashbrown::HashSet<Key, crate::hash::MixBuildHasher>,
    text: hashbrown::HashMap<Key, String, crate::hash::MixBuildHasher>,
    bytes: usize,
    /// Whether the node being printed reached Python.
    pub(super) impure: bool,
}

impl PrintMemo {
    pub(super) fn get(&self, key: &Key) -> Option<&String> {
        self.text.get(key)
    }

    /// Record a pure node's text: kept from its second printing on.
    pub(super) fn record(&mut self, key: Key, text: &str) {
        if self.seen.contains(&key) {
            if self.bytes + text.len() <= MAX_BYTES {
                self.bytes += text.len();
                self.text.insert(key, text.to_string());
            }
        } else {
            self.seen.insert(key);
        }
    }
}
