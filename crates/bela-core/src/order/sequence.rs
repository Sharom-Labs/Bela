use super::*;

/// Sort the factors of a product as `as_ordered_factors` does: the
/// leading commutative ones by sort key, then the others (from the first
/// noncommutative one on) in their order.
pub fn sort_factors(factors: &mut [Expr]) {
    let mut keys = SortKeys;
    if factors.iter().any(Expr::maybe_nc) {
        // args_cnc: the commutative factors before the first one that
        // isn't.
        let i = factors
            .iter()
            .position(|f| !crate::assume::commutes(f))
            .unwrap_or(factors.len());
        factors[..i].sort_by_cached_key(|f| keys.key(f));
        return;
    }
    factors.sort_by_cached_key(|f| keys.key(f));
}

/// `e.sort_key()`.
pub fn sort_key(e: &Expr) -> Key {
    SortKeys.key(e)
}

/// SymPy's `_nodes`: the number of nodes in the tree, a Float counting
/// one half. A Derivative at the top counts its orders instead of its
/// variable-count tuples; inside other nodes it is counted node by node,
/// as SymPy's `_node_count` does.
pub fn node_count(e: &Expr) -> f64 {
    match e.node() {
        Node::Compound(crate::Compound::Derivative, a) => {
            node_count(&a[0])
                + a[1..]
                    .iter()
                    .map(|vc| {
                        let n = &vc.args()[1];
                        match n.as_number() {
                            Some(k) => k.to_f64(),
                            None => node_count(n),
                        }
                    })
                    .sum::<f64>()
        }
        _ => tree_count(e),
    }
}

/// SymPy's `_node_count`: the size of the expression tree, counted once per
/// distinct node so that shared subexpressions cost their DAG size.
fn tree_count(e: &Expr) -> f64 {
    // Small trees are counted directly, without a memo table.
    let mut budget = 256usize;
    tree_count_direct(e, &mut budget).unwrap_or_else(|| tree_count_memo(e, &mut Default::default()))
}

/// The count of a tree with at most `budget` nodes; `None` beyond that.
fn tree_count_direct(e: &Expr, budget: &mut usize) -> Option<f64> {
    *budget = budget.checked_sub(1)?;
    Some(match e.node() {
        Node::Number(Number::Float(_)) => 0.5,
        _ => {
            let mut sum = 0.0;
            for a in e.args().iter() {
                sum += tree_count_direct(a, budget)?;
            }
            1.0 + sum
        }
    })
}

/// Counts by node identity, for nodes kept alive by the root of the walk.
fn tree_count_memo(
    e: &Expr,
    memo: &mut std::collections::HashMap<usize, f64, crate::hash::MixBuildHasher>,
) -> f64 {
    let args = match e.node() {
        Node::Number(Number::Float(_)) => return 0.5,
        _ => e.args(),
    };
    if args.is_empty() {
        return 1.0;
    }
    if let Some(&count) = memo.get(&e.id()) {
        return count;
    }
    let mut sum = 0.0;
    for a in args.iter() {
        sum += tree_count_memo(a, memo);
    }
    let count = 1.0 + sum;
    memo.insert(e.id(), count);
    count
}

/// `ordered(seq)` with the default keys: by `_nodes`, then
/// `default_sort_key` (a stable sort).
pub fn ordered(seq: &mut [Expr]) {
    if seq.len() < 2 {
        return;
    }
    let mut keys = SortKeys;
    let mut counted: Vec<(f64, Expr)> = seq.iter().map(|e| (node_count(e), e.clone())).collect();
    // If all counts tie, every secondary key is needed: keep the original
    // single sort, moving expressions rather than cloning them again.
    // NaN counts do not form ordinary equivalence classes either, so retain
    // the original comparator for unusual unevaluated derivatives too.
    if counted.iter().any(|(n, _)| n.is_nan()) || counted.iter().all(|(n, _)| *n == counted[0].0) {
        let mut keyed: Vec<_> = counted
            .into_iter()
            .map(|(n, e)| (n, keys.key(&e), e))
            .collect();
        keyed.sort_by(|a, b| {
            a.0.partial_cmp(&b.0)
                .unwrap_or(Ordering::Equal)
                .then_with(|| a.1.cmp(&b.1))
        });
        for (slot, (_, _, e)) in seq.iter_mut().zip(keyed) {
            *slot = e;
        }
        return;
    }
    counted.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
    let mut start = 0;
    while start < counted.len() {
        let mut end = start + 1;
        while end < counted.len() && counted[end].0 == counted[start].0 {
            end += 1;
        }
        if end - start > 1 {
            let mut keyed: Vec<_> = counted[start..end]
                .iter()
                .map(|(_, e)| (keys.key(e), e.clone()))
                .collect();
            keyed.sort_by(|a, b| a.0.cmp(&b.0));
            for ((_, slot), (_, e)) in counted[start..end].iter_mut().zip(keyed) {
                *slot = e;
            }
        }
        start = end;
    }
    for (slot, (_, e)) in seq.iter_mut().zip(counted) {
        *slot = e;
    }
}
