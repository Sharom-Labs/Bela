//! `multiset_derangements`: the arrangements of a multiset with no element
//! in its original place, in SymPy's order. Elements are class numbers;
//! the binding maps them to Python objects.

use super::arrangements::{Arrangements, Combinations};

/// A level of SymPy's recursive `do(j)`: the class placed at this level
/// and the combinations of open positions it tries.
#[derive(Clone, Debug)]
struct Level {
    class: usize,
    pool: Vec<usize>,
    combos: Combinations,
    current: Option<Vec<usize>>,
}

/// `finish_derangements()`: the last two classes.
#[derive(Clone, Debug)]
struct Finish {
    started: bool,
    forced_a: Vec<usize>,
    forced_b: Vec<usize>,
    open_free: Vec<usize>,
    combos: Option<Combinations>,
}

#[derive(Clone, Debug)]
enum Frame {
    Level(Level),
    Finish(Finish),
}

#[derive(Clone, Debug)]
enum Mode {
    /// `2*mx == n`: the other elements fill the places of the most common
    /// one, in `multiset_permutations` order.
    Half {
        imajor: Vec<usize>,
        perms: Arrangements,
        /// The class of each rank of the permutation alphabet.
        by_rank: Vec<usize>,
    },
    /// `n - 2*mx == 1` with the other elements distinct.
    OneOver {
        inon: Vec<usize>,
        imajor: Vec<usize>,
        i: usize,
        i1: usize,
        ifill: Vec<usize>,
        perms: Option<Arrangements>,
        swap: usize,
        k: usize,
        swapping: bool,
    },
    General {
        stack: Vec<Frame>,
    },
    Done,
}

/// The derangements of `s` (class numbers), each as the classes of
/// SymPy's shared list `rv`.
#[derive(Clone, Debug)]
pub struct MultisetDerangements {
    s: Vec<usize>,
    rv: Vec<Option<usize>>,
    major: usize,
    /// `take`: `(class, count)` sorted by count, then element.
    take: Vec<(usize, usize)>,
    mode: Mode,
}

impl MultisetDerangements {
    /// `s` with `counts[c]` copies of class `c`; `major` the first class
    /// (in order of first appearance) of the largest count. `rank` orders
    /// the classes as `ordered` does (for `multiset_permutations`) and
    /// `take` lists `(class, count)` sorted by `(count, element)`. The
    /// caller handles `2*mx > n` and all-distinct inputs.
    pub fn new(
        s: Vec<usize>,
        counts: &[usize],
        major: usize,
        rank: &[usize],
        take: Vec<(usize, usize)>,
    ) -> MultisetDerangements {
        let n = s.len();
        let mx = counts[major];
        let inon: Vec<usize> = (0..n).filter(|&i| s[i] != major).collect();
        let imajor: Vec<usize> = (0..n).filter(|&i| s[i] == major).collect();
        let mut rv = vec![None; n];
        let distinct_others = counts.len() == n - mx + 1;
        let mode = if 2 * mx == n {
            for &i in &inon {
                rv[i] = Some(major);
            }
            let mut by_rank = vec![0; counts.len()];
            for (c, &r) in rank.iter().enumerate() {
                by_rank[r] = c;
            }
            let mut rcounts = vec![0; counts.len()];
            for &i in &inon {
                rcounts[rank[s[i]]] += 1;
            }
            Mode::Half {
                perms: Arrangements::new(rcounts, inon.len()),
                imajor,
                by_rank,
            }
        } else if n - 2 * mx == 1 && distinct_others {
            Mode::OneOver {
                inon,
                imajor,
                i: 0,
                i1: 0,
                ifill: vec![],
                perms: None,
                swap: 0,
                k: 0,
                swapping: false,
            }
        } else {
            let top = Self::level(&s, &rv, &take, take.len() - 1);
            Mode::General { stack: vec![top] }
        };
        MultisetDerangements {
            s,
            rv,
            major,
            take,
            mode,
        }
    }

    /// The frame of `do(j)`.
    fn level(s: &[usize], rv: &[Option<usize>], take: &[(usize, usize)], j: usize) -> Frame {
        if j == 1 {
            return Frame::Finish(Finish {
                started: false,
                forced_a: vec![],
                forced_b: vec![],
                open_free: vec![],
                combos: None,
            });
        }
        let (class, mx) = take[j];
        let pool: Vec<usize> = (0..s.len())
            .filter(|&i| rv[i].is_none() && s[i] != class)
            .collect();
        Frame::Level(Level {
            class,
            combos: Combinations::new(pool.len(), mx),
            pool,
            current: None,
        })
    }

    fn snapshot(&self) -> Vec<usize> {
        self.rv.iter().map(|c| c.expect("filled")).collect()
    }

    fn next_general(&mut self) -> bool {
        let Mode::General { stack } = &mut self.mode else {
            unreachable!()
        };
        let (a, a_ct) = self.take[1];
        let (b, b_ct) = self.take[0];
        while let Some(top) = stack.last_mut() {
            match top {
                Frame::Level(l) => {
                    if let Some(cur) = l.current.take() {
                        for &p in &cur {
                            self.rv[l.pool[p]] = None;
                        }
                    }
                    match l.combos.next() {
                        None => {
                            stack.pop();
                        }
                        Some(c) => {
                            for &p in &c {
                                self.rv[l.pool[p]] = Some(l.class);
                            }
                            l.current = Some(c);
                            let j = self.take.len() - stack.len() - 1;
                            let child = Self::level(&self.s, &self.rv, &self.take, j);
                            stack.push(child);
                        }
                    }
                }
                Frame::Finish(f) => {
                    if !f.started {
                        f.started = true;
                        for i in 0..self.s.len() {
                            if self.rv[i].is_none() {
                                if self.s[i] == a {
                                    f.forced_b.push(i);
                                } else if self.s[i] == b {
                                    f.forced_a.push(i);
                                } else {
                                    f.open_free.push(i);
                                }
                            }
                        }
                        if f.forced_a.len() > a_ct || f.forced_b.len() > b_ct {
                            stack.pop();
                            continue;
                        }
                        for &i in &f.forced_a {
                            self.rv[i] = Some(a);
                        }
                        for &i in &f.forced_b {
                            self.rv[i] = Some(b);
                        }
                        f.combos = Some(Combinations::new(
                            f.open_free.len(),
                            a_ct - f.forced_a.len(),
                        ));
                    } else {
                        for &i in &f.open_free {
                            self.rv[i] = None;
                        }
                    }
                    match f.combos.as_mut().and_then(Iterator::next) {
                        Some(place) => {
                            for &p in &place {
                                self.rv[f.open_free[p]] = Some(a);
                            }
                            for &i in &f.open_free {
                                if self.rv[i].is_none() {
                                    self.rv[i] = Some(b);
                                }
                            }
                            return true;
                        }
                        None => {
                            for &i in f.forced_a.iter().chain(&f.forced_b) {
                                self.rv[i] = None;
                            }
                            stack.pop();
                        }
                    }
                }
            }
        }
        false
    }
}

impl Iterator for MultisetDerangements {
    type Item = Vec<usize>;

    fn next(&mut self) -> Option<Vec<usize>> {
        let major = self.major;
        match &mut self.mode {
            Mode::Done => None,
            Mode::Half {
                imajor,
                perms,
                by_rank,
            } => match perms.next() {
                None => {
                    self.mode = Mode::Done;
                    None
                }
                Some(p) => {
                    for (&i, &r) in imajor.iter().zip(&p) {
                        self.rv[i] = Some(by_rank[r]);
                    }
                    Some(self.snapshot())
                }
            },
            Mode::OneOver {
                inon,
                imajor,
                i,
                i1,
                ifill,
                perms,
                swap,
                k,
                swapping,
            } => loop {
                if *swapping {
                    if *swap < imajor.len() {
                        let j = imajor[*swap];
                        self.rv.swap(j, *k);
                        *k = j;
                        *swap += 1;
                        return Some(self.snapshot());
                    }
                    *swapping = false;
                }
                if let Some(p) = perms.as_mut().and_then(Iterator::next) {
                    self.rv[*i1] = Some(self.s[*i1]);
                    for (&j, &pi) in imajor.iter().zip(&p) {
                        self.rv[j] = Some(self.s[ifill[pi]]);
                    }
                    *k = *i1;
                    *swap = 0;
                    *swapping = true;
                    continue;
                }
                if *i >= inon.len() {
                    self.mode = Mode::Done;
                    return None;
                }
                *i1 = inon[*i];
                *ifill = inon
                    .iter()
                    .enumerate()
                    .filter(|&(t, _)| t != *i)
                    .map(|(_, &x)| x)
                    .collect();
                for &j in ifill.iter() {
                    self.rv[j] = Some(major);
                }
                *perms = Some(Arrangements::new(vec![1; ifill.len()], ifill.len()));
                *i += 1;
            },
            Mode::General { .. } => {
                if self.next_general() {
                    Some(self.snapshot())
                } else {
                    self.mode = Mode::Done;
                    None
                }
            }
        }
    }
}

#[cfg(test)]
#[path = "derangements/tests.rs"]
mod tests;
