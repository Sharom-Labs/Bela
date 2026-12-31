use super::*;

/// Sort the factors of a product as `as_ordered_factors` does: the
/// leading commutative ones by sort key, then the others (from the first
/// noncommutative one on) in their order. Keys that Python leaves without an
/// order, as those of `x + 1` and `(1.0*x + 1.0)**2`, stay in place as by its sort.
pub fn sort_factors(factors: &mut [Expr]) {
    // args_cnc: the commutative factors before the first one that isn't.
    let commutative = if factors.iter().any(Expr::maybe_nc) {
        factors
            .iter()
            .position(|f| !crate::assume::commutes(f))
            .unwrap_or(factors.len())
    } else {
        factors.len()
    };
    let factors = &mut factors[..commutative];
    let mut keys = SortKeys;
    sort_by_key(factors, |f| keys.key(f));
}

/// `sorted(items, key=...)` for sort keys. Items that Python leaves without an
/// order, as `1` and `1.0`, stay in place as by its sort.
pub fn sort_by_key<T: Clone>(items: &mut [T], mut key: impl FnMut(&T) -> Key) {
    if items.len() < 2 {
        return;
    }
    let mut keyed: Vec<(Key, T)> = items.iter().map(|e| (key(e), e.clone())).collect();
    super::py_sort::py_sort_by(&mut keyed, false, |a, b| {
        a.0.py_cmp(&b.0) == Some(Ordering::Less)
    });
    for (slot, (_, e)) in items.iter_mut().zip(keyed) {
        *slot = e;
    }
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
    tree_count_direct(e, &mut budget).unwrap_or_else(|| NodeCounts::default().of(e))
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

/// [`node_count`] of many expressions that share parts. Each expression that
/// was counted must live as long as this, since they are known by address.
#[derive(Default)]
pub struct NodeCounts(std::collections::HashMap<usize, f64, crate::hash::MixBuildHasher>);

/// The levels that are counted by recursion, which is faster than a list of
/// what is left to do. WebAssembly's stack can't grow.
const RECURSIVE_LEVELS: u32 = if cfg!(target_family = "wasm") {
    128
} else {
    8192
};
/// So often, the stack gets more room if it needs some.
const CHECKED_LEVELS: u32 = 128;

impl NodeCounts {
    /// The nodes in the tree of `e`, a Float counting one half.
    pub fn of(&mut self, e: &Expr) -> f64 {
        match e.node() {
            Node::Number(Number::Float(_)) => 0.5,
            _ => self.within(e, e.args(), RECURSIVE_LEVELS - 1),
        }
    }

    /// The count of an expression, no Float, with these arguments.
    fn within(&mut self, e: &Expr, args: &[Expr], levels: u32) -> f64 {
        if args.is_empty() {
            return 1.0;
        }
        if let Some(&count) = self.0.get(&e.id()) {
            return count;
        }
        if levels % CHECKED_LEVELS == 0 {
            return self.with_room(e, args, levels);
        }
        let mut sum = 0.0;
        for a in args {
            sum += match a.node() {
                Node::Number(Number::Float(_)) => 0.5,
                _ => match a.args() {
                    [] => 1.0,
                    args => self.within(a, args, levels - 1),
                },
            };
        }
        let count = 1.0 + sum;
        self.0.insert(e.id(), count);
        count
    }

    /// [`Self::within`] after a check of the stack. Apart from it, whose frame
    /// stays small.
    #[cold]
    #[inline(never)]
    fn with_room(&mut self, e: &Expr, args: &[Expr], levels: u32) -> f64 {
        match levels {
            0 => self.deep(e),
            _ => crate::recursion::with_stack(|| self.within(e, args, levels - 1)),
        }
    }

    /// The count of an expression that has arguments, however deep it is.
    fn deep(&mut self, e: &Expr) -> f64 {
        // Each expression with the arguments not looked at yet, and the sum
        // of the others' counts.
        let mut stack = vec![(e, e.args().iter(), 0.0)];
        loop {
            let (e, rest, sum) = stack.last_mut().expect("the root is last");
            if let Some(a) = rest.next() {
                match self.known(a) {
                    Some(n) => *sum += n,
                    None => stack.push((a, a.args().iter(), 0.0)),
                }
                continue;
            }
            let count = 1.0 + *sum;
            self.0.insert(e.id(), count);
            stack.pop();
            match stack.last_mut() {
                Some((_, _, above)) => *above += count,
                None => return count,
            }
        }
    }

    /// The count of an atom, or of what was counted before.
    fn known(&self, e: &Expr) -> Option<f64> {
        atom_count(e).or_else(|| self.0.get(&e.id()).copied())
    }
}

/// The count of an expression without arguments.
#[inline]
fn atom_count(e: &Expr) -> Option<f64> {
    match e.node() {
        Node::Number(Number::Float(_)) => Some(0.5),
        _ => e.args().is_empty().then_some(1.0),
    }
}

/// `ordered(seq)` with the default keys: by `_nodes`, then
/// `default_sort_key`. Expressions that the keys leave level, as decimals of
/// one value and different precision, stay in place as by Python's sort.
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
        super::py_sort::py_sort_by(&mut keyed, false, |a, b| {
            bela_par::work::leave_sometimes();
            let count = a.0.total_cmp(&b.0);
            count.is_lt() || count.is_eq() && a.1.py_cmp(&b.1) == Some(Ordering::Less)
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
            super::py_sort::py_sort_by(&mut keyed, false, |a, b| {
                bela_par::work::leave_sometimes();
                a.0.py_cmp(&b.0) == Some(Ordering::Less)
            });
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
