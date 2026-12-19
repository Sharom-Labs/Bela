//! The sequence generators of `sympy.utilities.iterables` (`generate_bell`,
//! `necklaces`, `generate_oriented_forest`) and the graph and rotation
//! algorithms (`topological_sort`, `strongly_connected_components`,
//! `least_rotation`), over indices; comparisons of the caller's items go
//! through callbacks.

/// `generate_bell(n)`: the permutations of `range(n)` in the order of the
/// Steinhaus-Johnson-Trotter algorithm (adjacent transpositions).
#[derive(Clone, Debug)]
pub struct Bell {
    l: Vec<i64>,
    op: Vec<i64>,
    small: Option<std::vec::IntoIter<Vec<i64>>>,
    started: bool,
    done: bool,
}

impl Bell {
    /// `n >= 1` (SymPy raises otherwise).
    pub fn new(n: usize) -> Bell {
        let small = match n {
            1 => Some(vec![vec![0]]),
            2 => Some(vec![vec![0, 1], vec![1, 0]]),
            3 => Some(vec![
                vec![0, 1, 2],
                vec![0, 2, 1],
                vec![2, 0, 1],
                vec![2, 1, 0],
                vec![1, 2, 0],
                vec![1, 0, 2],
            ]),
            _ => None,
        };
        let mut op = vec![-1; n];
        if n > 0 {
            op[0] = 0;
        }
        Bell {
            l: (0..n as i64).collect(),
            op,
            small: small.map(Vec::into_iter),
            started: false,
            done: false,
        }
    }
}

impl Iterator for Bell {
    type Item = Vec<i64>;

    fn next(&mut self) -> Option<Vec<i64>> {
        if let Some(s) = &mut self.small {
            return s.next();
        }
        if self.done {
            return None;
        }
        if self.started {
            let n = self.l.len();
            let m = n - 1;
            let mut big: Option<(usize, i64)> = None;
            for i in 0..n {
                if self.op[i] != 0 && self.l[i] > big.map_or(-1, |b| b.1) {
                    big = Some((i, self.l[i]));
                }
            }
            let Some((i, _)) = big else {
                self.done = true;
                return None;
            };
            let j = (i as i64 + self.op[i]) as usize;
            self.l.swap(i, j);
            self.op.swap(i, j);
            if j == 0 || j == m || self.l[(j as i64 + self.op[j]) as usize] > self.l[j] {
                self.op[j] = 0;
            }
            for i in 0..j {
                if self.l[i] > self.l[j] {
                    self.op[i] = 1;
                }
            }
            for i in j + 1..n {
                if self.l[i] > self.l[j] {
                    self.op[i] = -1;
                }
            }
        }
        self.started = true;
        Some(self.l.clone())
    }
}

/// `necklaces(n, k, free)`: the necklaces (or, `free`, the bracelets) of
/// length `n` over `k` beads, as their lexicographically least rotations.
#[derive(Clone, Debug)]
pub struct Necklaces {
    a: Vec<i64>,
    k: i64,
    free: bool,
    started: bool,
    done: bool,
}

impl Necklaces {
    pub fn new(n: usize, k: i64, free: bool) -> Necklaces {
        Necklaces {
            a: vec![0; n],
            k,
            free,
            started: false,
            done: k == 0 && n > 0,
        }
    }

    /// `all(a <= a[j::-1] + a[-1:j:-1] for j in range(n - 1))`.
    fn least_reflection(&self) -> bool {
        let a = &self.a;
        let n = a.len();
        (0..n.saturating_sub(1)).all(|j| {
            let refl = a[..=j].iter().rev().chain(a[j + 1..].iter().rev());
            a.iter().cmp(refl) != std::cmp::Ordering::Greater
        })
    }
}

impl Iterator for Necklaces {
    type Item = Vec<i64>;

    fn next(&mut self) -> Option<Vec<i64>> {
        if self.done {
            return None;
        }
        if !self.started {
            self.started = true;
            if self.a.is_empty() {
                self.done = true;
            }
            return Some(self.a.clone());
        }
        let n = self.a.len();
        loop {
            let mut i = n as i64 - 1;
            while self.a[i as usize] == self.k - 1 {
                i -= 1;
                if i == -1 {
                    self.done = true;
                    return None;
                }
            }
            let i = i as usize;
            self.a[i] += 1;
            for j in 0..n - i - 1 {
                self.a[j + i + 1] = self.a[j];
            }
            if n % (i + 1) == 0 && (!self.free || self.least_reflection()) {
                return Some(self.a.clone());
            }
        }
    }
}

/// `generate_oriented_forest(n)`: the rooted forests on `n` nodes as level
/// sequences (Beyer and Hedetniemi).
#[derive(Clone, Debug)]
pub struct OrientedForest {
    p: Vec<i64>,
    started: bool,
    done: bool,
}

impl OrientedForest {
    pub fn new(n: usize) -> OrientedForest {
        OrientedForest {
            p: (-1..n as i64).collect(),
            started: false,
            done: false,
        }
    }
}

impl Iterator for OrientedForest {
    type Item = Vec<i64>;

    fn next(&mut self) -> Option<Vec<i64>> {
        if self.done {
            return None;
        }
        if self.started {
            let n = self.p.len() - 1;
            let p = &mut self.p;
            if p[n] > 0 {
                p[n] = p[p[n] as usize];
            } else {
                let mut found = false;
                for pp in (1..n).rev() {
                    if p[pp] != 0 {
                        let target = p[pp] - 1;
                        let mut q = 0;
                        for qq in (1..pp).rev() {
                            q = qq;
                            if p[qq] == target {
                                break;
                            }
                        }
                        let offset = pp - q;
                        for i in pp..=n {
                            p[i] = p[i - offset];
                        }
                        found = true;
                        break;
                    }
                }
                if !found {
                    self.done = true;
                    return None;
                }
            }
        }
        self.started = true;
        Some(self.p[1..].to_vec())
    }
}

/// SymPy's `topological_sort((V, edges), key)` over vertex numbers: `s`
/// is SymPy's initial `S` (the vertices without incoming edges, sorted by
/// key in reverse) and `gt(a, b)` is `key(a) > key(b)` (which may fail).
/// `Ok(None)` for a cycle.
pub fn topological_sort<E>(
    mut s: Vec<usize>,
    edges: &[(usize, usize)],
    mut gt: impl FnMut(usize, usize) -> Result<bool, E>,
) -> Result<Option<Vec<usize>>, E> {
    let mut edges: Vec<(usize, usize)> = edges.to_vec();
    let mut out = Vec::with_capacity(s.len());
    while let Some(node) = s.pop() {
        out.push(node);
        for (u, v) in edges.clone() {
            if u != node {
                continue;
            }
            let pos = edges.iter().position(|&e| e == (u, v)).expect("an edge");
            edges.remove(pos);
            if edges.iter().any(|&(_, w)| w == v) {
                continue;
            }
            let mut at = None;
            for (i, &x) in s.iter().enumerate() {
                if gt(v, x)? {
                    at = Some(i);
                    break;
                }
            }
            match at {
                Some(i) => s.insert(i, v),
                None => s.push(v),
            }
        }
    }
    Ok(if edges.is_empty() { Some(out) } else { None })
}

/// Tarjan's strongly connected components of the graph with successor
/// lists `gmap` (vertices `0..n`, visited in order), in reverse
/// topological order, each in SymPy's order.
pub fn strongly_connected_components(gmap: &[Vec<usize>]) -> Vec<Vec<usize>> {
    let n = gmap.len();
    let mut lowlink = vec![usize::MAX; n];
    let mut index = vec![usize::MAX; n];
    let mut stack: Vec<usize> = vec![];
    let mut on_stack = vec![false; n];
    let mut components = vec![];
    for v in 0..n {
        if index[v] != usize::MAX {
            continue;
        }
        let mut callstack: Vec<(usize, usize)> = vec![];
        let start = |v: usize,
                     index: &mut Vec<usize>,
                     lowlink: &mut Vec<usize>,
                     stack: &mut Vec<usize>,
                     on_stack: &mut Vec<bool>,
                     callstack: &mut Vec<(usize, usize)>| {
            let i = stack.len();
            index[v] = i;
            lowlink[v] = i;
            stack.push(v);
            on_stack[v] = true;
            callstack.push((v, 0));
        };
        start(
            v,
            &mut index,
            &mut lowlink,
            &mut stack,
            &mut on_stack,
            &mut callstack,
        );
        while let Some(&(v1, it)) = callstack.last() {
            if it < gmap[v1].len() {
                callstack.last_mut().expect("a frame").1 += 1;
                let v2 = gmap[v1][it];
                if index[v2] == usize::MAX {
                    start(
                        v2,
                        &mut index,
                        &mut lowlink,
                        &mut stack,
                        &mut on_stack,
                        &mut callstack,
                    );
                } else if on_stack[v2] {
                    lowlink[v1] = lowlink[v1].min(index[v2]);
                }
                continue;
            }
            // finish(v1)
            if lowlink[v1] == index[v1] {
                let mut component = vec![];
                loop {
                    let w = stack.pop().expect("on the stack");
                    on_stack[w] = false;
                    component.push(w);
                    if w == v1 {
                        break;
                    }
                }
                component.reverse();
                components.push(component);
            }
            let (v2, _) = callstack.pop().expect("a frame");
            if let Some(&(v1, _)) = callstack.last() {
                lowlink[v1] = lowlink[v1].min(lowlink[v2]);
            }
        }
    }
    components
}

/// Booth's `least_rotation(x)` over `len` items, with `eq(i, j)` and
/// `lt(i, j)` comparing items `i` and `j` (indices into `x + x`, taken
/// modulo `len`).
pub fn least_rotation<E>(
    len: usize,
    mut eq: impl FnMut(usize, usize) -> Result<bool, E>,
    mut lt: impl FnMut(usize, usize) -> Result<bool, E>,
) -> Result<usize, E> {
    let size = 2 * len;
    let at = |i: usize| i % len.max(1);
    let mut f: Vec<i64> = vec![-1; size];
    let mut k: i64 = 0;
    for j in 1..size as i64 {
        let sj = at(j as usize);
        let mut i = f[(j - k - 1) as usize];
        while i != -1 && !eq(sj, at((k + i + 1) as usize))? {
            if lt(sj, at((k + i + 1) as usize))? {
                k = j - i - 1;
            }
            i = f[i as usize];
        }
        if !eq(sj, at((k + i + 1) as usize))? {
            if lt(sj, at(k as usize))? {
                k = j;
            }
            f[(j - k) as usize] = -1;
        } else {
            f[(j - k) as usize] = i + 1;
        }
    }
    Ok(k as usize)
}

#[cfg(test)]
#[path = "sequences/tests.rs"]
mod tests;
