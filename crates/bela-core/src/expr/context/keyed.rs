//! Keyed equality classes, Subs caches and representative publication.

use super::*;

thread_local! {
    /// The Subs nodes interned lately, by the hash of their arguments.
    static RECENT_SUBS: RefCell<std::collections::HashMap<u64, Weak<NodeInner>>> =
        RefCell::new(std::collections::HashMap::new());
    /// The equality keys of Subs arguments computed lately (the arguments
    /// held, so that they stay the same objects).
    static SUBS_KEYS: RefCell<std::collections::HashMap<u64, (Vec<Expr>, Expr)>> =
        RefCell::new(std::collections::HashMap::new());
}

impl Context {
    /// Intern a `Subs`, whose equality is SymPy's `Subs.__eq__`: `Subs`
    /// with the same [`subs_eq_key`](Context::subs_eq_key) are equal (an
    /// equality class, hashed by the key), and identical only when their
    /// arguments are.
    pub(super) fn intern_subs(&self, node: Node) -> Expr {
        // A Subs built again (as the chain rule does) is found by its
        // arguments, without keying it.
        let args_hash = node.structural_hash();
        let recent = RECENT_SUBS.with_borrow(|m| m.get(&args_hash).and_then(Weak::upgrade));
        if let Some(e) = recent
            && identical(&e.node, &node)
            && matches!(&e.node, Node::Compound(Compound::Subs, _))
        {
            return Expr(e);
        }
        let e = self.intern_subs_keyed(node);
        RECENT_SUBS.with_borrow_mut(|m| {
            if m.len() >= 4096 {
                m.clear();
            }
            m.insert(args_hash, Arc::downgrade(&e.0));
        });
        e
    }

    fn intern_subs_keyed(&self, node: Node) -> Expr {
        // The key of the same arguments, computed lately.
        let args_hash = node.structural_hash();
        let cached = SUBS_KEYS.with_borrow(|m| {
            m.get(&args_hash).and_then(|(args, key)| {
                (args.len() == node.args().len()
                    && args
                        .iter()
                        .zip(node.args())
                        .all(|(a, b)| Arc::ptr_eq(&a.0, &b.0)))
                .then(|| key.clone())
            })
        });
        let key = match cached {
            Some(k) => k,
            None => {
                let k = self.subs_eq_key(node.args());
                SUBS_KEYS.with_borrow_mut(|m| {
                    if m.len() >= 1024 {
                        m.clear();
                    }
                    m.insert(args_hash, (node.args().to_vec(), k.clone()));
                });
                k
            }
        };
        self.intern_by_key(
            node,
            key,
            0x5375_6273,
            |n| matches!(n, Node::Compound(Compound::Subs, a) if a.len() == 3),
            |c| self.subs_eq_key(c.args()),
        )
    }

    /// Intern an instance of a class whose equality is by a key of its
    /// arguments (SymPy's `_hashable_content` override, as `Tr`'s cyclic
    /// order of its factors): instances with the same key are equal (an
    /// equality class, hashed by the key), and identical only when their
    /// arguments are.
    pub(super) fn intern_opaque_keyed(&self, node: Node, key: Expr, state: AssocState) -> Expr {
        let Node::Opaque(class, _) = &node else {
            unreachable!("an opaque node")
        };
        let class = class.clone();
        let key_of = |c: &Expr| crate::opaque::eq_key(self, &class, c.args());
        self.intern_by_key_state(
            node,
            key,
            class.id(),
            |n| matches!(n, Node::Opaque(c, _) if *c == class),
            |c| key_of(c).unwrap_or_else(|| c.clone()),
            state,
        )
    }

    /// Intern a symbol of a user subclass of `Symbol` made by
    /// `Symbol.__xnew__` (a node of its own, by its unique key, so that it
    /// keeps its own instance attributes) in the equality class of the
    /// symbols of its class with the same `content` (SymPy's
    /// `_hashable_content`), which its key holds as `(unique, content)`.
    pub(crate) fn intern_symbol_by_content(&self, node: Node, content: Expr) -> Expr {
        let Node::Symbol(s) = &node else {
            unreachable!("a symbol node")
        };
        let class = s.subclass().expect("a subclass symbol").clone();
        let content_of = |c: &Expr| match c.node() {
            Node::Symbol(t) => t.subclass_content().unwrap_or(c).clone(),
            _ => c.clone(),
        };
        self.intern_by_key(
            node,
            content,
            class.id(),
            |n| matches!(n, Node::Symbol(t) if t.subclass() == Some(&class)),
            content_of,
        )
    }

    /// Intern an instance of a user class whose `_hashable_content` is not
    /// its arguments (an `Atom` holding a Python object): `key` stands for
    /// that content, so instances with the same arguments and key are the
    /// same node, and those with the same key are equal.
    pub(crate) fn intern_opaque_explicit_key(&self, node: Node, key: Expr) -> Expr {
        let Node::Opaque(class, _) = &node else {
            unreachable!("an opaque node")
        };
        let class = class.clone();
        let k = key.clone();
        self.intern_by_key(
            node,
            key,
            class.id(),
            |n| matches!(n, Node::Opaque(c, _) if *c == class),
            move |_| k.clone(),
        )
    }

    /// Intern `node` in the equality class of the nodes of its kind
    /// (`same_kind`) whose key (`key_of`) is `key`: a node with the same
    /// arguments is reused; another node of the class is its
    /// representative.
    fn intern_by_key(
        &self,
        node: Node,
        key: Expr,
        tag: u64,
        same_kind: impl Fn(&Node) -> bool,
        key_of: impl Fn(&Expr) -> Expr,
    ) -> Expr {
        self.intern_by_key_state(node, key, tag, same_kind, key_of, AssocState::Raw)
    }

    fn intern_by_key_state(
        &self,
        node: Node,
        key: Expr,
        tag: u64,
        same_kind: impl Fn(&Node) -> bool,
        key_of: impl Fn(&Expr) -> Expr,
        assoc_state: AssocState,
    ) -> Expr {
        let hash = mix(key.0.hash, tag);
        let same = |w: &Weak<NodeInner>| {
            w.strong_count() > 0
                && unsafe {
                    let n = &*w.as_ptr();
                    n.hash == hash
                        && n.assoc_state == assoc_state
                        && same_kind(&n.node)
                        && identical(&n.node, &node)
                }
        };
        // Filtered before upgrading: a reference dropped under the lock
        // could free its node, whose `Drop` takes the lock.
        let representative = |w: &Weak<NodeInner>| {
            w.strong_count() > 0
                && unsafe {
                    let n = &*w.as_ptr();
                    n.hash == hash && n.anchor.is_none() && same_kind(&n.node)
                }
        };
        let gens = &self.0.keyed_gens[shard_index(hash)];
        // The representatives already keyed (held, so that their addresses
        // aren't reused).
        let mut keyed: Vec<Expr> = Vec::new();
        loop {
            // The representatives of the classes with this hash, keyed
            // outside the lock (keying interns), and the shard's count of
            // representatives published when they were taken.
            let (published, candidates) = {
                let table = self.0.shard(hash);
                if let Some(existing) = table.find(hash, same).and_then(Weak::upgrade) {
                    return Expr(existing);
                }
                let candidates: Vec<Expr> = table
                    .iter_hash(hash)
                    .filter(|w| {
                        representative(w)
                            && !keyed
                                .iter()
                                .any(|k| std::ptr::eq(Arc::as_ptr(&k.0), w.as_ptr()))
                    })
                    .filter_map(Weak::upgrade)
                    .map(Expr)
                    .collect();
                (gens.load(Relaxed), candidates)
            };
            let class = candidates.iter().find(|c| key_of(c) == key).cloned();
            keyed.extend(candidates);
            let mut table = self.0.shard(hash);
            if let Some(existing) = table.find(hash, same).and_then(Weak::upgrade) {
                return Expr(existing);
            }
            if class.is_none() {
                // Another thread may have published a representative of this
                // class while the lock was released: key it too before
                // publishing a second one, which would not equal the first.
                if gens.load(Relaxed) != published {
                    drop(table);
                    continue;
                }
                gens.store(published + 1, Relaxed);
            }
            let inner = self.new_inner(node, hash, false, assoc_state, class, false);
            // SAFETY: as in `intern_with`.
            table.insert_unique(hash, Arc::downgrade(&inner), |w| unsafe {
                (*w.as_ptr()).table_hash()
            });
            return Expr(inner);
        }
    }
}
