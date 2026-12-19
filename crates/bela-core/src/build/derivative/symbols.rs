use super::*;

impl Context {
    /// Free symbols of an integral transform. The function variable binds
    /// only the integrand, not the transform target expression.
    pub fn transform_free_symbols(
        &self,
        function: &Expr,
        variable: &Expr,
        target: &Expr,
    ) -> ExprSet {
        transform_symbol_sets(
            &self.free_symbols(function),
            variable,
            &self.free_symbols(target),
        )
    }

    /// `e.free_symbols`: the symbols `e` depends on, without the bound
    /// variables of a `Subs`, `Sum` or `Product` and with the symbolic
    /// counts of a `Derivative`.
    pub fn free_symbols(&self, e: &Expr) -> ExprSet {
        let cacheable =
            !e.has_opaque() && DERIVATIVE_SYMBOLS.with(|cache| cache.borrow().is_some());
        if cacheable {
            if let Some(symbols) = DERIVATIVE_SYMBOLS.with(|cache| {
                cache
                    .borrow()
                    .as_ref()
                    .and_then(|memo| memo.get(e).cloned())
            }) {
                return symbols;
            }
        }
        let mut memo: ExprMap<ExprSet> = ExprMap::default();
        for n in post_order(std::slice::from_ref(e)) {
            let set = self.node_free_symbols(&n, &memo, &ExprSet::default());
            memo.insert(n, set);
        }
        if cacheable {
            let symbols = memo.get(e).cloned().unwrap_or_default();
            DERIVATIVE_SYMBOLS.with(|cache| {
                if let Some(cache) = cache.borrow_mut().as_mut() {
                    cache.extend(memo);
                }
            });
            symbols
        } else {
            memo.remove(e).unwrap_or_default()
        }
    }

    /// The free symbols of the node `n`, given those of its arguments in
    /// `memo`, with the expressions of `mask` counting as symbols of their
    /// own (see [`free_symbols_masked`]).
    pub(super) fn node_free_symbols(
        &self,
        n: &Expr,
        memo: &ExprMap<ExprSet>,
        mask: &ExprSet,
    ) -> ExprSet {
        if !mask.is_empty() && mask.contains(n) {
            return [n.clone()].into_iter().collect();
        }
        if matches!(n.node(), Node::Compound(Compound::Ext(h), _)
            if h.has(crate::ext::flags::NO_FREE_SYMBOLS))
        {
            return ExprSet::default();
        }
        if let Some(symbols) = crate::ext::head(n)
            .and_then(|h| crate::ext::family(h.family).free_symbols(n))
            .or_else(|| crate::ext::operations::of(n).and_then(|f| f.free_symbols(n)))
        {
            return symbols.into_iter().collect();
        }
        match n.node() {
            Node::Symbol(_) | Node::Compound(Compound::BaseScalar | Compound::BaseVector, _) => {
                [n.clone()].into_iter().collect()
            }
            Node::Compound(Compound::Subs, a) => {
                let mut s = memo[&a[0]].clone();
                for v in a[1].args() {
                    s.remove(v);
                }
                s.extend(memo[&a[2]].iter().cloned());
                s
            }
            Node::Compound(Compound::Derivative, a) => {
                let mut s = memo[&a[0]].clone();
                for vc in &a[1..] {
                    s.extend(memo[&vc.args()[1]].iter().cloned());
                }
                s
            }
            // A user class's own `free_symbols`.
            Node::Opaque(c, _) if c.has(crate::opaque::hooks::FREE_SYMBOLS) => {
                match c.def().free_symbols(n) {
                    Some(v) => v.into_iter().filter(|s| self.owns(s)).collect(),
                    None => n
                        .args()
                        .iter()
                        .flat_map(|a| memo[a].iter().cloned())
                        .collect(),
                }
            }
            Node::Opaque(..)
                if crate::ext::operations::of(n)
                    .and_then(|f| f.free_symbols(n))
                    .is_some() =>
            {
                [n.clone()].into_iter().collect()
            }
            Node::Apply(head, args) => {
                if let Some(symbols) = head.def().and_then(|def| def.free_symbols(n)) {
                    symbols.into_iter().filter(|s| self.owns(s)).collect()
                } else if head.base().is_some_and(Func::is_transform) {
                    transform_symbol_sets(&memo[&args[0]], &args[1], &memo[&args[2]])
                } else {
                    args.iter()
                        .flat_map(|arg| memo[arg].iter().cloned())
                        .collect()
                }
            }
            // The integration variable binds only the function. A target
            // expression contributes its free symbols, even if one has the
            // same name as the integration variable (#30895).
            Node::Func(f, a) if f.is_transform() => {
                transform_symbol_sets(&memo[&a[0]], &a[1], &memo[&a[2]])
            }
            // CRootOf.free_symbols is empty.
            Node::Compound(Compound::CRootOf, _) => ExprSet::default(),
            // RootSum: the generator is bound.
            Node::Compound(Compound::RootSum, a) => {
                let mut s = memo[&a[0]].clone();
                s.remove(&a[2]);
                s.extend(memo[&a[1]].iter().cloned());
                s
            }
            // Lambda.free_symbols: the variables are bound.
            Node::Compound(Compound::Lambda, a) => {
                let mut s = memo[&a[1]].clone();
                for v in post_order(std::slice::from_ref(&a[0])) {
                    if matches!(v.node(), Node::Symbol(_)) {
                        s.remove(&v);
                    }
                }
                s
            }
            // ConditionSet.free_symbols: the symbol is bound.
            Node::Compound(Compound::ConditionSet, a) => {
                let mut s = memo[&a[1]].clone();
                for v in memo[&a[0]].iter() {
                    s.remove(v);
                }
                s.extend(memo[&a[2]].iter().cloned());
                s
            }
            // Order: the expression's symbols and the variables.
            Node::Compound(Compound::Order, a) => {
                let mut s = memo[&a[0]].clone();
                for vp in &a[1..] {
                    s.insert(vp.args()[0].clone());
                }
                s
            }
            // Limit(e, z, z0): z is bound.
            Node::Compound(Compound::Limit, a) => {
                let mut s = memo[&a[0]].clone();
                for v in memo[&a[1]].iter() {
                    s.remove(v);
                }
                s.extend(memo[&a[2]].iter().cloned());
                s
            }
            // SeqBase and other extension classes can bind argument symbols
            // (Sum-like heads take the limits arm below). Without bound
            // variables this is the generic union over `args()`, which can
            // differ from an extension node's stored payload.
            Node::Compound(Compound::Ext(h), _) if !h.has(crate::ext::flags::SUM) => {
                let mut s: ExprSet = n
                    .args()
                    .iter()
                    .flat_map(|a| memo[a].iter().cloned())
                    .collect();
                if let Some(variables) = crate::ext::family(h.family).bound_variables(n) {
                    for v in variables {
                        s.remove(&v);
                    }
                }
                s
            }
            Node::Compound(k, a) if k.has_limits() => {
                super::super::concrete::limits_free_symbols_known(a, mask, memo)
            }
            _ => n
                .args()
                .iter()
                .flat_map(|a| memo[a].iter().cloned())
                .collect(),
        }
    }
}
