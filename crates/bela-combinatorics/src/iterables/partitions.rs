//! The partition generators of `sympy.utilities.iterables`: integer
//! partitions (`partitions`, `ordered_partitions`, `binary_partitions`),
//! set partitions (`_set_partitions`) and the compositions behind
//! `sequence_partitions`.

use crate::Error;

/// A Python dict of `part: multiplicity`, keeping insertion order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct OrderedCounts(Vec<(i64, i64)>);

impl OrderedCounts {
    fn get(&self, k: i64) -> i64 {
        self.0.iter().find(|e| e.0 == k).map_or(0, |e| e.1)
    }

    fn set(&mut self, k: i64, v: i64) {
        match self.0.iter_mut().find(|e| e.0 == k) {
            Some(e) => e.1 = v,
            None => self.0.push((k, v)),
        }
    }

    fn remove(&mut self, k: i64) -> i64 {
        let i = self.0.iter().position(|e| e.0 == k).expect("a key");
        self.0.remove(i).1
    }
}

/// `partitions(n, m, k)`: the partitions of `n` into at most `m` parts
/// no larger than `k`, each as `[(part, multiplicity)]` in the insertion
/// order of SymPy's dict.
#[derive(Clone, Debug)]
pub struct IntPartitions {
    ms: OrderedCounts,
    keys: Vec<i64>,
    room: i64,
    started: bool,
    done: bool,
    /// The degenerate input: one empty partition.
    empty: bool,
}

impl IntPartitions {
    pub fn new(n: i64, m: Option<i64>, k: Option<i64>) -> IntPartitions {
        let degenerate = n <= 0
            || m.is_some_and(|m| m < 1)
            || k.is_some_and(|k| k < 1)
            || matches!((m, k), (Some(m), Some(k)) if m != 0 && k != 0 && m.saturating_mul(k) < n);
        if degenerate {
            return IntPartitions {
                ms: OrderedCounts::default(),
                keys: vec![],
                room: 0,
                started: false,
                done: false,
                empty: true,
            };
        }
        let m = m.map_or(n, |m| m.min(n));
        let k = match k {
            Some(k) if k != 0 => k.min(n),
            _ => n,
        };
        let (q, r) = (n / k, n % k);
        let mut ms = OrderedCounts::default();
        ms.set(k, q);
        let mut keys = vec![k];
        if r != 0 {
            ms.set(r, 1);
            keys.push(r);
        }
        let room = m - q - i64::from(r != 0);
        IntPartitions {
            ms,
            keys,
            room,
            started: false,
            done: false,
            empty: false,
        }
    }

    fn step(&mut self) -> bool {
        if self.keys == [1] {
            return false;
        }
        let mut reuse = 0;
        if self.keys.last() == Some(&1) {
            self.keys.pop();
            reuse = self.ms.remove(1);
            self.room += reuse;
        }
        let need = loop {
            let mut i = *self.keys.last().expect("a key");
            let newcount = self.ms.get(i) - 1;
            self.ms.set(i, newcount);
            reuse += i;
            if newcount == 0 {
                self.keys.pop();
                self.ms.remove(i);
            }
            self.room += 1;
            i -= 1;
            let (q, r) = (reuse / i, reuse % i);
            let need = q + i64::from(r != 0);
            if need > self.room {
                if self.keys.is_empty() {
                    return false;
                }
                continue;
            }
            self.ms.set(i, q);
            self.keys.push(i);
            if r != 0 {
                self.ms.set(r, 1);
                self.keys.push(r);
            }
            break need;
        };
        self.room -= need;
        true
    }
}

impl Iterator for IntPartitions {
    type Item = Vec<(i64, i64)>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.done {
            return None;
        }
        if self.empty {
            self.done = true;
            return Some(vec![]);
        }
        if !self.started {
            self.started = true;
        } else if !self.step() {
            self.done = true;
            return None;
        }
        Some(self.ms.0.clone())
    }
}

/// A partition from `ordered_partitions`, and which list object SymPy
/// yields it in: `Some(tag)` for a list it reuses (mutated between
/// yields) while the tag stays the same, `None` for a fresh list.
pub type Tagged = (Vec<i64>, Option<i64>);

/// `ordered_partitions(n)` without `m`: the partitions of `n` in
/// lexicographic order of their (ascending) parts (Kelleher's accel_asc).
struct AccelAsc {
    a: Vec<i64>,
    y: i64,
    v: i64,
    x: i64,
    w: i64,
    inner: bool,
}

impl Iterator for AccelAsc {
    type Item = Tagged;

    fn next(&mut self) -> Option<Tagged> {
        if !self.inner {
            if self.v <= 0 {
                return None;
            }
            self.v -= 1;
            let v = self.v as usize;
            self.x = self.a[v] + 1;
            while self.y >= 2 * self.x {
                self.a[self.v as usize] = self.x;
                self.y -= self.x;
                self.v += 1;
            }
            self.w = self.v + 1;
            self.inner = true;
        }
        let (v, w) = (self.v as usize, self.w as usize);
        if self.x <= self.y {
            self.a[v] = self.x;
            self.a[w] = self.y;
            let out = self.a[..=w].to_vec();
            self.x += 1;
            self.y -= 1;
            return Some((out, None));
        }
        self.a[v] = self.x + self.y;
        self.y = self.a[v] - 1;
        self.inner = false;
        Some((self.a[..w].to_vec(), None))
    }
}

/// `ordered_partitions(n, m, sort)`.
pub fn ordered_partitions(
    n: i64,
    m: Option<i64>,
    sort: bool,
) -> Box<dyn Iterator<Item = Tagged> + Send> {
    if n < 1 || m.is_some_and(|m| m < 1) {
        return Box::new(std::iter::once((vec![], None)));
    }
    let Some(m) = m else {
        return Box::new(AccelAsc {
            a: vec![1; n as usize],
            y: -1,
            v: n,
            x: 0,
            w: 0,
            inner: false,
        });
    };
    if m == 1 {
        return Box::new(std::iter::once((vec![n], None)));
    }
    if n == m {
        return Box::new(std::iter::once((vec![1; n as usize], None)));
    }
    let mu = m as usize;
    Box::new((1..=n / m).flat_map(move |b| {
        let x = n - b * m;
        let fill = move |ax: Vec<i64>| {
            let mut a = vec![b; mu];
            let mi = ax.len();
            for (j, v) in ax.into_iter().enumerate() {
                a[mu - mi + j] = v + b;
            }
            (a, Some(b))
        };
        let it: Box<dyn Iterator<Item = Tagged> + Send> = if x == 0 {
            if sort {
                Box::new(std::iter::once((vec![b; mu], Some(b))))
            } else {
                Box::new(std::iter::empty())
            }
        } else if !sort && x <= m {
            Box::new(ordered_partitions(x, None, false).map(move |(ax, _)| fill(ax)))
        } else {
            Box::new((1..m).flat_map(move |mi| {
                ordered_partitions(x, Some(mi), true).map(move |(ax, _)| fill(ax))
            }))
        };
        it
    }))
}

/// `binary_partitions(n)`: the partitions of `n` into powers of 2, in
/// reverse lexicographic order. The flag says whether SymPy yields its
/// one shared list (all but the last, `[1]*n`).
#[derive(Clone, Debug)]
pub struct BinaryPartitions {
    n: i64,
    partition: Vec<i64>,
    last_num: i64,
    started: bool,
    finished: bool,
}

impl BinaryPartitions {
    pub fn new(n: i64) -> Result<BinaryPartitions, Error> {
        if n <= 0 {
            return Err(Error::value("math domain error"));
        }
        let mut power: i64 = 1;
        while power < n {
            power <<= 1;
        }
        let mut acc = 0;
        let mut partition = vec![];
        while power != 0 {
            if acc + power <= n {
                partition.push(power);
                acc += power;
            }
            power >>= 1;
        }
        let last_num = partition.len() as i64 - 1 - (n & 1);
        Ok(BinaryPartitions {
            n,
            partition,
            last_num,
            started: false,
            finished: false,
        })
    }

    /// SymPy's list `partition` as it now stands.
    pub fn current(&self) -> &[i64] {
        &self.partition
    }

    fn advance(&mut self) {
        let p = &mut self.partition;
        let ln = self.last_num as usize;
        if p[ln] == 2 {
            p[ln] = 1;
            p.push(1);
            self.last_num -= 1;
            return;
        }
        p.push(1);
        p[ln] >>= 1;
        let mut x = p[ln];
        p[ln + 1] = x;
        self.last_num += 1;
        while x > 1 {
            if x < p.len() as i64 - self.last_num {
                let keep = p.len() - (x as usize - 1);
                p.truncate(keep);
                self.last_num += 1;
                p[self.last_num as usize] = x;
            } else {
                x >>= 1;
            }
        }
    }
}

impl Iterator for BinaryPartitions {
    type Item = (Vec<i64>, bool);

    fn next(&mut self) -> Option<Self::Item> {
        if self.finished {
            return None;
        }
        if self.started {
            self.advance();
        }
        self.started = true;
        if self.last_num >= 0 {
            return Some((self.partition.clone(), true));
        }
        self.finished = true;
        Some((vec![1; self.n as usize], false))
    }
}

/// `_set_partitions(n)`: the set partitions of `range(n)` as `(nc, q)`,
/// `q[i]` the block of `i` (restricted growth strings in Gray-code-like
/// order, Knuth's algorithm).
#[derive(Clone, Debug)]
pub struct SetPartitions {
    n: usize,
    p: Vec<i64>,
    q: Vec<usize>,
    nc: usize,
    started: bool,
}

impl SetPartitions {
    pub fn new(n: usize) -> SetPartitions {
        SetPartitions {
            n,
            p: vec![0; n],
            q: vec![0; n],
            nc: 1,
            started: false,
        }
    }
}

impl Iterator for SetPartitions {
    type Item = (usize, Vec<usize>);

    fn next(&mut self) -> Option<Self::Item> {
        if !self.started {
            self.started = true;
            return Some((self.nc, self.q.clone()));
        }
        let n = self.n;
        if self.nc == n {
            return None;
        }
        let mut m = n;
        let mut i;
        loop {
            m -= 1;
            i = self.q[m];
            if self.p[i] != 1 {
                break;
            }
            self.q[m] = 0;
        }
        i += 1;
        self.q[m] = i;
        m += 1;
        self.nc = self.nc + m - n;
        self.p[0] += (n - m) as i64;
        if i == self.nc {
            self.p[self.nc] = 0;
            self.nc += 1;
        }
        self.p[i - 1] -= 1;
        self.p[i] += 1;
        Some((self.nc, self.q.clone()))
    }
}

/// The sizes of the parts of `sequence_partitions(l, n)` for `len(l) ==
/// len`: the compositions of `len` into `n` positive parts, the first part
/// smallest first.
#[derive(Clone, Debug)]
pub struct Compositions {
    parts: Vec<usize>,
    min: usize,
    done: bool,
    started: bool,
}

impl Compositions {
    /// Positive parts (`sequence_partitions`); `n == 1` needs `len > 0`.
    pub fn positive(len: usize, n: usize) -> Compositions {
        Self::with_min(len, n, 1)
    }

    /// Possibly empty parts (`sequence_partitions_empty`).
    pub fn nonnegative(len: usize, n: usize) -> Compositions {
        Self::with_min(len, n, 0)
    }

    fn with_min(len: usize, n: usize, min: usize) -> Compositions {
        if n == 0 || len < n * min || (n == 1 && min == 1 && len == 0) {
            return Compositions {
                parts: vec![],
                min,
                done: true,
                started: true,
            };
        }
        let mut parts = vec![min; n];
        parts[n - 1] = len - min * (n - 1);
        Compositions {
            parts,
            min,
            done: false,
            started: false,
        }
    }
}

impl Iterator for Compositions {
    type Item = Vec<usize>;

    fn next(&mut self) -> Option<Vec<usize>> {
        if self.done {
            return None;
        }
        if !self.started {
            self.started = true;
            return Some(self.parts.clone());
        }
        let n = self.parts.len();
        // The rightmost part (but the last) that can grow: the parts after
        // it must keep their minimum.
        let mut rest: usize = self.parts[n - 1];
        for p in (0..n.saturating_sub(1)).rev() {
            let after = n - 1 - p;
            if rest > after * self.min {
                self.parts[p] += 1;
                let total = rest - 1;
                for j in p + 1..n - 1 {
                    self.parts[j] = self.min;
                }
                self.parts[n - 1] = total - self.min * (after - 1);
                return Some(self.parts.clone());
            }
            rest += self.parts[p];
        }
        self.done = true;
        None
    }
}

#[cfg(test)]
#[path = "partitions/tests.rs"]
mod tests;
