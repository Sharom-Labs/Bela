//! Arrangements in lexicographic order: `itertools.permutations` and
//! `combinations` of indices, `multiset_permutations` (arrangements of a
//! multiset given by its counts) and the count vectors of
//! `multiset_combinations`.

/// The arrangements of length `size` of the multiset with `counts[g]`
/// copies of `g`, in lexicographic order of `g`: SymPy's
/// `multiset_permutations` and, with all counts 1, `itertools.permutations`.
#[derive(Clone, Debug)]
pub struct Arrangements {
    counts: Vec<usize>,
    seq: Vec<usize>,
    size: usize,
    started: bool,
    done: bool,
}

impl Arrangements {
    pub fn new(counts: Vec<usize>, size: usize) -> Arrangements {
        let total: usize = counts.iter().sum();
        let mut a = Arrangements {
            counts,
            seq: Vec::with_capacity(size),
            size,
            started: false,
            done: size > total,
        };
        if !a.done {
            a.fill_from(0);
        }
        a
    }

    /// Fill the positions from `len(seq)` on with the smallest available.
    fn fill_from(&mut self, mut g: usize) {
        while self.seq.len() < self.size {
            while self.counts[g] == 0 {
                g += 1;
            }
            self.counts[g] -= 1;
            self.seq.push(g);
            g = 0;
        }
    }

    fn step(&mut self) -> bool {
        while let Some(g) = self.seq.pop() {
            self.counts[g] += 1;
            if let Some(h) = (g + 1..self.counts.len()).find(|&h| self.counts[h] > 0) {
                self.counts[h] -= 1;
                self.seq.push(h);
                self.fill_from(0);
                return true;
            }
        }
        false
    }
}

impl Iterator for Arrangements {
    type Item = Vec<usize>;

    fn next(&mut self) -> Option<Vec<usize>> {
        if self.done {
            return None;
        }
        if self.started && !self.step() {
            self.done = true;
            return None;
        }
        self.started = true;
        Some(self.seq.clone())
    }
}

/// `itertools.combinations(range(n), r)`.
#[derive(Clone, Debug)]
pub struct Combinations {
    n: usize,
    idx: Vec<usize>,
    started: bool,
    done: bool,
}

impl Combinations {
    pub fn new(n: usize, r: usize) -> Combinations {
        Combinations {
            n,
            idx: (0..r).collect(),
            started: false,
            done: r > n,
        }
    }
}

impl Iterator for Combinations {
    type Item = Vec<usize>;

    fn next(&mut self) -> Option<Vec<usize>> {
        if self.done {
            return None;
        }
        if self.started {
            let r = self.idx.len();
            let Some(i) = (0..r).rev().find(|&i| self.idx[i] != i + self.n - r) else {
                self.done = true;
                return None;
            };
            self.idx[i] += 1;
            for j in i + 1..r {
                self.idx[j] = self.idx[j - 1] + 1;
            }
        }
        self.started = true;
        Some(self.idx.clone())
    }
}

/// The multiplicities of `multiset_combinations(m, n)`: vectors `c` with
/// `c[i] <= counts[i]` summing to `n`, the first entry largest first
/// (SymPy's recursion order).
#[derive(Clone, Debug)]
pub struct CountVectors {
    counts: Vec<usize>,
    c: Vec<usize>,
    started: bool,
    done: bool,
}

impl CountVectors {
    pub fn new(counts: Vec<usize>, n: usize) -> CountVectors {
        let total: usize = counts.iter().sum();
        let mut c = vec![0; counts.len()];
        let done = n > total;
        if !done {
            Self::fill(&counts, &mut c, 0, n);
        }
        CountVectors {
            counts,
            c,
            started: false,
            done,
        }
    }

    fn fill(counts: &[usize], c: &mut [usize], from: usize, mut n: usize) {
        for i in from..counts.len() {
            c[i] = counts[i].min(n);
            n -= c[i];
        }
    }
}

impl Iterator for CountVectors {
    type Item = Vec<usize>;

    fn next(&mut self) -> Option<Vec<usize>> {
        if self.done {
            return None;
        }
        if self.started {
            let len = self.c.len();
            let mut right = 0;
            let mut cap = 0;
            let mut found = false;
            for p in (0..len).rev() {
                if self.c[p] > 0 && cap > right {
                    self.c[p] -= 1;
                    Self::fill(&self.counts, &mut self.c, p + 1, right + 1);
                    found = true;
                    break;
                }
                right += self.c[p];
                cap += self.counts[p];
            }
            if !found {
                self.done = true;
                return None;
            }
        }
        self.started = true;
        Some(self.c.clone())
    }
}

#[cfg(test)]
#[path = "arrangements/tests.rs"]
mod tests;
