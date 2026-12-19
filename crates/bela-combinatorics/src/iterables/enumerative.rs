//! Multiset partitions, from SymPy's `sympy.utilities.enumerative`
//! (Knuth's TAOCP 7.1.2.5 Algorithm M and the range-restricted variants of
//! `MultisetPartitionTraverser`).
//!
//! A state is SymPy's `[f, lpart, pstack]`: part `i` is
//! `pstack[f[i]..f[i + 1]]` for `i <= lpart`, each component holding the
//! element `c`, its unallocated multiplicity `u` and its multiplicity in
//! the part `v`.

/// SymPy's `PartComponent`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PartComponent {
    pub c: usize,
    pub u: i64,
    pub v: i64,
}

/// The parts of a state, each as `(element, multiplicity)` pairs with a
/// positive multiplicity (`list_visitor` before mapping the elements).
pub fn state_parts(f: &[usize], lpart: usize, pstack: &[PartComponent]) -> Vec<Vec<(usize, i64)>> {
    (0..=lpart)
        .map(|i| {
            pstack[f[i]..f[i + 1]]
                .iter()
                .filter(|ps| ps.v > 0)
                .map(|ps| (ps.c, ps.v))
                .collect()
        })
        .collect()
}

/// `part_key(part)`: `(u, v)` of each component, flattened.
pub fn part_key(part: &[PartComponent]) -> Vec<i64> {
    part.iter().flat_map(|p| [p.u, p.v]).collect()
}

/// `multiset_partitions_taocp(multiplicities)`: Algorithm M as a
/// generator of states.
#[derive(Clone, Debug)]
pub struct Taocp {
    pub pstack: Vec<PartComponent>,
    pub f: Vec<usize>,
    pub lpart: usize,
    a: usize,
    b: usize,
    started: bool,
    done: bool,
}

impl Taocp {
    pub fn new(multiplicities: &[i64]) -> Taocp {
        let m = multiplicities.len();
        let n: i64 = multiplicities.iter().sum();
        let n = n.max(0) as usize;
        let mut pstack = vec![PartComponent::default(); n * m + 1];
        for (j, &mj) in multiplicities.iter().enumerate() {
            pstack[j] = PartComponent { c: j, u: mj, v: mj };
        }
        let mut f = vec![0; n + 1];
        if n >= 1 {
            f[1] = m;
        }
        Taocp {
            pstack,
            f,
            lpart: 0,
            a: 0,
            b: m,
            started: false,
            done: false,
        }
    }

    /// Steps M2-M3: subtract `v` from `u` into new parts while possible.
    fn spread(&mut self) {
        loop {
            let mut k = self.b;
            let mut x = false;
            for j in self.a..self.b {
                let u = self.pstack[j].u - self.pstack[j].v;
                self.pstack[k].u = u;
                if u == 0 {
                    x = true;
                } else if !x {
                    self.pstack[k].c = self.pstack[j].c;
                    self.pstack[k].v = self.pstack[j].v.min(u);
                    x = u < self.pstack[j].v;
                    k += 1;
                } else {
                    self.pstack[k].c = self.pstack[j].c;
                    self.pstack[k].v = u;
                    k += 1;
                }
            }
            if k > self.b {
                self.a = self.b;
                self.b = k;
                self.lpart += 1;
                self.f[self.lpart + 1] = self.b;
            } else {
                return;
            }
        }
    }

    /// Steps M5-M6: decrease; `false` when done.
    fn decrease(&mut self) -> bool {
        loop {
            let mut j = self.b - 1;
            while self.pstack[j].v == 0 {
                j -= 1;
            }
            if j == self.a && self.pstack[j].v == 1 {
                if self.lpart == 0 {
                    return false;
                }
                self.lpart -= 1;
                self.b = self.a;
                self.a = self.f[self.lpart];
            } else {
                self.pstack[j].v -= 1;
                for k in j + 1..self.b {
                    self.pstack[k].v = self.pstack[k].u;
                }
                return true;
            }
        }
    }

    /// Advance to the next state; `false` when there is none.
    pub fn advance(&mut self) -> bool {
        if self.done {
            return false;
        }
        if self.started && !self.decrease() {
            self.done = true;
            return false;
        }
        self.started = true;
        self.spread();
        true
    }
}

/// Which generator of `MultisetPartitionTraverser` is running.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Enum {
    All,
    Small { ub: i64 },
    Large { lb: i64 },
    Range { lb: i64, ub: i64 },
}

/// SymPy's `MultisetPartitionTraverser`.
#[derive(Clone, Debug, Default)]
pub struct Traverser {
    pub k1: i64,
    pub k2: i64,
    pub p1: i64,
    pub pstack: Vec<PartComponent>,
    pub f: Vec<usize>,
    pub lpart: usize,
    pub discarded: i64,
    pub pcount: i64,
    pub dp_stack: Vec<Vec<(Vec<i64>, i64)>>,
    pub dp_map: std::collections::HashMap<Vec<i64>, i64>,
}

impl Traverser {
    pub fn new() -> Traverser {
        Traverser::default()
    }

    pub fn initialize_enumeration(&mut self, multiplicities: &[i64]) {
        let num_components = multiplicities.len();
        let cardinality: i64 = multiplicities.iter().sum();
        let cardinality = cardinality.max(0) as usize;
        self.pstack = vec![PartComponent::default(); num_components * cardinality + 1];
        self.f = vec![0; cardinality + 1];
        for (j, &mj) in multiplicities.iter().enumerate() {
            self.pstack[j] = PartComponent { c: j, u: mj, v: mj };
        }
        if cardinality >= 1 {
            self.f[1] = num_components;
        }
        self.lpart = 0;
    }

    pub fn top(&self) -> std::ops::Range<usize> {
        self.f[self.lpart]..self.f[self.lpart + 1]
    }

    pub fn top_part(&self) -> &[PartComponent] {
        &self.pstack[self.top()]
    }

    /// `decrement_part(part)` on the components `r` of the stack.
    pub fn decrement_part(&mut self, r: std::ops::Range<usize>) -> bool {
        decrement_part(&mut self.pstack[r])
    }

    /// Run `f` on the components `r`, taken out of the stack.
    fn with_part<T>(
        &mut self,
        r: std::ops::Range<usize>,
        f: impl FnOnce(&mut Self, &mut [PartComponent]) -> T,
    ) -> T {
        let mut ps = std::mem::take(&mut self.pstack);
        let out = f(self, &mut ps[r]);
        self.pstack = ps;
        out
    }

    pub fn decrement_part_small(&mut self, r: std::ops::Range<usize>, ub: i64) -> bool {
        self.with_part(r, |t, part| t.decrement_small(part, ub))
    }

    pub fn decrement_part_large(&mut self, r: std::ops::Range<usize>, amt: i64, lb: i64) -> bool {
        self.with_part(r, |t, part| t.decrement_large(part, amt, lb))
    }

    pub fn decrement_part_range(&mut self, r: std::ops::Range<usize>, lb: i64, ub: i64) -> bool {
        self.with_part(r, |t, part| t.decrement_range(part, lb, ub))
    }

    /// `decrement_part_range(part, lb, ub)` on any part.
    pub fn decrement_range(&mut self, part: &mut [PartComponent], lb: i64, ub: i64) -> bool {
        self.decrement_small(part, ub) && self.decrement_large(part, 0, lb)
    }
}

/// `decrement_part(part)`: the next smaller part in decreasing order.
pub fn decrement_part(part: &mut [PartComponent]) -> bool {
    let plen = part.len();
    for j in (0..plen).rev() {
        if (j == 0 && part[j].v > 1) || (j > 0 && part[j].v > 0) {
            part[j].v -= 1;
            for pc in &mut part[j + 1..] {
                pc.v = pc.u;
            }
            return true;
        }
    }
    false
}

impl Traverser {
    /// `decrement_part_small(part, ub)` on any part.
    pub fn decrement_small(&mut self, part: &mut [PartComponent], ub: i64) -> bool {
        if self.lpart as i64 >= ub - 1 {
            self.p1 += 1;
            return false;
        }
        let lpart = self.lpart as i64;
        let plen = part.len();
        for j in (0..plen).rev() {
            if j == 0 && (part[0].v - 1) * (ub - lpart) < part[0].u {
                self.k1 += 1;
                return false;
            }
            if (j == 0 && part[j].v > 1) || (j > 0 && part[j].v > 0) {
                part[j].v -= 1;
                for pc in &mut part[j + 1..] {
                    pc.v = pc.u;
                }
                if plen > 1
                    && part[1].v == 0
                    && part[0].u - part[0].v == (ub - lpart - 1) * part[0].v
                {
                    self.k2 += 1;
                    return false;
                }
                return true;
            }
        }
        false
    }

    /// `decrement_part_large(part, amt, lb)` on any part.
    pub fn decrement_large(&mut self, part: &mut [PartComponent], amt: i64, lb: i64) -> bool {
        if amt == 1 && !decrement_part(part) {
            return false;
        }
        let min_unalloc = lb - self.lpart as i64;
        if min_unalloc <= 0 {
            return true;
        }
        let total_mult: i64 = part.iter().map(|p| p.u).sum();
        let total_alloc: i64 = part.iter().map(|p| p.v).sum();
        if total_mult <= min_unalloc {
            return false;
        }
        let mut deficit = min_unalloc - (total_mult - total_alloc);
        if deficit <= 0 {
            return true;
        }
        for i in (0..part.len()).rev() {
            if i == 0 {
                if part[0].v > deficit {
                    part[0].v -= deficit;
                    return true;
                }
                return false;
            } else if part[i].v >= deficit {
                part[i].v -= deficit;
                return true;
            } else {
                deficit -= part[i].v;
                part[i].v = 0;
            }
        }
        // An empty part: SymPy's loop falls through and returns None.
        false
    }

    pub fn spread_part_multiplicity(&mut self) -> bool {
        let mut k = self.f[self.lpart + 1];
        let base = k;
        let mut changed = false;
        for j in self.f[self.lpart]..self.f[self.lpart + 1] {
            let u = self.pstack[j].u - self.pstack[j].v;
            self.pstack[k].u = u;
            if u == 0 {
                changed = true;
            } else {
                self.pstack[k].c = self.pstack[j].c;
                if changed {
                    self.pstack[k].v = u;
                } else if u < self.pstack[j].v {
                    self.pstack[k].v = u;
                    changed = true;
                } else {
                    self.pstack[k].v = self.pstack[j].v;
                }
                k += 1;
            }
        }
        if k > base {
            self.lpart += 1;
            self.f[self.lpart + 1] = k;
            return true;
        }
        false
    }

    /// `count_partitions(multiplicities)`: the number of partitions, with
    /// the memo `dp_map` (kept across calls).
    pub fn count_partitions(&mut self, multiplicities: &[i64]) -> i64 {
        self.pcount = 0;
        self.dp_stack = vec![];
        self.initialize_enumeration(multiplicities);
        let pkey = part_key(self.top_part());
        self.dp_stack.push(vec![(pkey, 0)]);
        loop {
            while self.spread_part_multiplicity() {
                let pkey = part_key(self.top_part());
                if let Some(&c) = self.dp_map.get(&pkey) {
                    self.pcount += c - 1;
                    self.lpart -= 1;
                    break;
                }
                self.dp_stack.push(vec![(pkey, self.pcount)]);
            }
            self.pcount += 1;
            while !self.decrement_part(self.top()) {
                for (key, oldcount) in self.dp_stack.pop().unwrap_or_default() {
                    self.dp_map.insert(key, self.pcount - oldcount);
                }
                if self.lpart == 0 {
                    return self.pcount;
                }
                self.lpart -= 1;
            }
            let pkey = part_key(self.top_part());
            let pc = self.pcount;
            if let Some(last) = self.dp_stack.last_mut() {
                last.push((pkey, pc));
            }
        }
    }

    /// `count_partitions_slow(multiplicities)`.
    pub fn count_partitions_slow(&mut self, multiplicities: &[i64]) -> i64 {
        self.pcount = 0;
        self.initialize_enumeration(multiplicities);
        loop {
            while self.spread_part_multiplicity() {}
            self.pcount += 1;
            while !self.decrement_part(self.top()) {
                if self.lpart == 0 {
                    return self.pcount;
                }
                self.lpart -= 1;
            }
        }
    }
}

/// A running `enum_all`, `enum_small`, `enum_large` or `enum_range`.
#[derive(Clone, Debug)]
pub struct Enumeration {
    pub t: Traverser,
    kind: Enum,
    started: bool,
    done: bool,
}

impl Enumeration {
    /// Start `kind` on `t` (SymPy's generators share the traverser's
    /// state), with the checks SymPy makes before the first state.
    pub fn new(mut t: Traverser, kind: Enum, multiplicities: &[i64]) -> Enumeration {
        let total: i64 = multiplicities.iter().sum();
        let mut done = false;
        match kind {
            Enum::All => t.initialize_enumeration(multiplicities),
            Enum::Small { ub } => {
                t.discarded = 0;
                if ub <= 0 {
                    done = true;
                } else {
                    t.initialize_enumeration(multiplicities);
                }
            }
            Enum::Large { lb } => {
                t.discarded = 0;
                if lb >= total {
                    done = true;
                } else {
                    t.initialize_enumeration(multiplicities);
                    let r = t.top();
                    t.decrement_part_large(r, 0, lb);
                }
            }
            Enum::Range { lb, ub } => {
                t.discarded = 0;
                if ub <= 0 || lb >= total {
                    done = true;
                } else {
                    t.initialize_enumeration(multiplicities);
                    let r = t.top();
                    t.decrement_part_large(r, 0, lb);
                }
            }
        }
        Enumeration {
            t,
            kind,
            started: false,
            done,
        }
    }

    /// Backtrack to the next part that can be decremented; `false` when
    /// the enumeration is over.
    fn backtrack(&mut self) -> bool {
        let t = &mut self.t;
        loop {
            let r = t.top();
            let ok = match self.kind {
                Enum::All => t.decrement_part(r),
                Enum::Small { ub } => t.decrement_part_small(r, ub),
                Enum::Large { lb } => t.decrement_part_large(r, 1, lb),
                Enum::Range { lb, ub } => t.decrement_part_range(r, lb, ub),
            };
            if ok {
                return true;
            }
            if t.lpart == 0 {
                return false;
            }
            t.lpart -= 1;
        }
    }

    /// Spread the top part; `true` if the resulting state is yielded.
    fn spread(&mut self) -> bool {
        let t = &mut self.t;
        match self.kind {
            Enum::All => {
                while t.spread_part_multiplicity() {}
                true
            }
            Enum::Small { ub } => {
                while t.spread_part_multiplicity() {
                    if t.lpart as i64 >= ub {
                        t.discarded += 1;
                        t.lpart = (ub - 2) as usize;
                        return false;
                    }
                }
                true
            }
            Enum::Large { lb } => {
                while t.spread_part_multiplicity() {
                    let r = t.top();
                    if !t.decrement_part_large(r, 0, lb) {
                        t.discarded += 1;
                        return false;
                    }
                }
                true
            }
            Enum::Range { lb, ub } => {
                while t.spread_part_multiplicity() {
                    let r = t.top();
                    if !t.decrement_part_large(r, 0, lb) {
                        t.discarded += 1;
                        return false;
                    } else if t.lpart as i64 >= ub {
                        t.discarded += 1;
                        t.lpart = (ub - 2) as usize;
                        return false;
                    }
                }
                true
            }
        }
    }

    /// Advance to the next state; `false` when there is none.
    pub fn advance(&mut self) -> bool {
        if self.done {
            return false;
        }
        loop {
            if self.started && !self.backtrack() {
                self.done = true;
                return false;
            }
            self.started = true;
            if self.spread() {
                return true;
            }
        }
    }

    pub fn parts(&self) -> Vec<Vec<(usize, i64)>> {
        state_parts(&self.t.f, self.t.lpart, &self.t.pstack)
    }
}

#[cfg(test)]
#[path = "enumerative/tests.rs"]
mod tests;
