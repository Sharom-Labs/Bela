//! Ordinary structural interning and shard table hashes.

use super::*;

impl Context {
    /// Return the unique node with this structure, creating it if needed.
    ///
    /// The caller guarantees that `node` is canonical and that its children
    /// belong to this context.
    pub fn intern(&self, node: Node) -> Expr {
        self.intern_with(node, false, AssocState::Raw)
    }

    /// Intern an unevaluated sum or product whose arguments are kept in the
    /// order given, which differs from SymPy's canonical order. As in
    /// SymPy, it is a different expression from the canonical one with the
    /// same arguments, and from those with the arguments in other orders.
    pub(crate) fn intern_ordered(&self, node: Node) -> Expr {
        debug_assert!(matches!(node, Node::Add(_) | Node::Mul(_)));
        self.intern_with(node, true, AssocState::Raw)
    }

    /// AssocOp.__new__ sets commutativity to a bool; _from_args uses
    /// fuzzy_and instead. Preserve that instance metadata without changing
    /// structural equality (as with symbols' original assumptions).
    pub(crate) fn evaluated_assoc(&self, e: Expr) -> Expr {
        if crate::opaque::assoc_is_mul(&e).is_some()
            && e.maybe_nc()
            && e.args()
                .iter()
                .any(|a| crate::assume::ask(a, crate::assume::Fact::Commutative).is_none())
        {
            self.intern_with(e.node().clone(), e.is_ordered(), AssocState::Evaluated)
        } else {
            e
        }
    }

    pub(crate) fn with_assoc_state(&self, e: Expr, state: AssocState) -> Expr {
        if e.0.assoc_state == state {
            e
        } else {
            self.intern_with(e.node().clone(), e.is_ordered(), state)
        }
    }

    pub(super) fn intern_with(&self, node: Node, ordered: bool, assoc_state: AssocState) -> Expr {
        debug_assert!(node.args().iter().all(|a| self.owns(a)));
        if let Node::Compound(Compound::Subs, a) = &node
            && a.len() == 3
        {
            return self.intern_subs(node);
        }
        if let Node::Opaque(c, a) = &node
            && c.has(crate::opaque::hooks::KEYED)
            && let Some(key) = crate::opaque::eq_key(self, c, a)
        {
            return self.intern_opaque_keyed(node, key, assoc_state);
        }
        let hash = if ordered {
            mix(node.structural_hash(), 0x0d)
        } else {
            node.structural_hash()
        };
        // Instances of a user class are filed under their class too: the
        // classes made again and again under one name (in a loop, a test
        // run repeatedly) would otherwise share one chain of the table.
        let class_hashed = matches!(node, Node::Opaque(..));
        let thash = table_hash(&node, hash, class_hashed);
        let mut table = self.0.shard(thash);
        // SAFETY (of the dereferences below): an entry stays in the table,
        // with its fields intact, until its `Drop` removes it under this
        // same lock. A positive strong count read here doesn't keep the node
        // alive (its last reference may go on another thread at any time),
        // so `Drop` mutates no field (not even `anchor`) before that removal.
        let equal = |w: &Weak<NodeInner>| {
            w.strong_count() > 0
                && unsafe {
                    (*w.as_ptr()).ordered == ordered
                        && ((*w.as_ptr()).node == node
                            || same_public_value(&(*w.as_ptr()).node, &node))
                }
        };
        // Equal nodes may be different objects: symbols with other given
        // assumptions, and nodes with such symbols. While every live node
        // is its class's representative, equal children are identical, so
        // only symbols and dimensions with display-only metadata can be.
        // An integral with a claim about it equals the one without.
        let variant = matches!(node, Node::Symbol(_))
            || matches!(node, Node::Compound(k, _) if k.is_integral())
            || matches!(&node, Node::Compound(Compound::Ext(h), _) if h.public_args().is_some())
            || assoc_state != AssocState::Raw
            || matches!(node, Node::Add(_) | Node::Mul(_))
                && node.args().iter().any(Expr::maybe_nc)
            || variants_alive();
        let found = table
            .find(thash, |w| {
                equal(w)
                    && unsafe { (*w.as_ptr()).assoc_state == assoc_state }
                    && (!variant || identical(unsafe { &(*w.as_ptr()).node }, &node))
            })
            .and_then(Weak::upgrade);
        if let Some(existing) = found {
            drop(table);
            drop(node);
            return Expr(existing);
        }
        // An equal node that is not identical puts the new node in its
        // equality class.
        let class = if variant {
            table.find(thash, equal).and_then(|w| {
                // A node's anchor is alive while the node is in the table,
                // even dying (its `Drop` releases it only after removing the
                // node under this lock); a live node is its own. Neither
                // reference can be the last one dropped here: it goes into
                // the new node.
                unsafe { (*w.as_ptr()).anchor.clone() }.or_else(|| w.upgrade().map(Expr))
            })
        } else {
            None
        };
        let inner = self.new_inner(node, hash, ordered, assoc_state, class, class_hashed);
        // SAFETY: as above, every entry's allocation is alive while in the table.
        table.insert_unique(thash, Arc::downgrade(&inner), |w| unsafe {
            (*w.as_ptr()).table_hash()
        });
        Expr(inner)
    }
}

/// The hash the intern table files `node` (of hash `hash`) under: with
/// `class_hashed`, mixed with the class of a user-class instance.
pub(super) fn table_hash(node: &Node, hash: u64, class_hashed: bool) -> u64 {
    match node {
        Node::Opaque(c, _) if class_hashed => mix(hash, c.id()),
        _ => hash,
    }
}

impl NodeInner {
    /// The hash the intern table files this node under.
    pub(super) fn table_hash(&self) -> u64 {
        table_hash(&self.node, self.hash, self.class_hashed)
    }

    /// The representative of this node's equality class.
    #[inline]
    pub(in crate::expr) fn anchor(&self) -> *const NodeInner {
        match &self.anchor {
            Some(a) => Arc::as_ptr(&a.0),
            None => self,
        }
    }
}
