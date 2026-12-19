//! Splitting `0..n` into `k` nonempty consecutive bins, in the order
//! `sympy.utilities.iterables.kbins` gives them: with `ordered = None` the
//! items keep their order; with `ordered = 11` each permutation of them is
//! split in turn, permutations in lexicographic order.

/// The bins (as index lists) of each split, lazily.
#[derive(Debug, Clone)]
pub struct KBins {
    n: usize,
    k: usize,
    permute: bool,
    perm: Vec<usize>,
    /// The `k - 1` cut points, strictly increasing in `1..n`; `None`
    /// before the first split.
    cuts: Option<Vec<usize>>,
    done: bool,
}

impl KBins {
    pub fn new(n: usize, k: usize, permute: bool) -> Self {
        KBins {
            n,
            k,
            permute,
            perm: (0..n).collect(),
            cuts: None,
            done: k == 0 || k > n,
        }
    }

    fn first_cuts(&self) -> Vec<usize> {
        (1..self.k).collect()
    }

    /// The next cut points in lexicographic order, `false` when these
    /// were the last.
    fn advance_cuts(&mut self) -> bool {
        let (n, k) = (self.n, self.k);
        let Some(cuts) = self.cuts.as_mut() else {
            return false;
        };
        let m = k - 1;
        // Rightmost cut that can still move right.
        for i in (0..m).rev() {
            if cuts[i] < n - (m - i) {
                cuts[i] += 1;
                for j in i + 1..m {
                    cuts[j] = cuts[j - 1] + 1;
                }
                return true;
            }
        }
        false
    }

    /// The next permutation in lexicographic order, `false` after the
    /// last.
    fn advance_perm(&mut self) -> bool {
        let p = &mut self.perm;
        let Some(i) = (1..p.len()).rev().find(|&i| p[i - 1] < p[i]) else {
            return false;
        };
        let j = (i..p.len()).rev().find(|&j| p[j] > p[i - 1]).unwrap_or(i);
        p.swap(i - 1, j);
        p[i..].reverse();
        true
    }

    fn bins(&self) -> Vec<Vec<usize>> {
        let cuts = self.cuts.as_deref().unwrap_or(&[]);
        let mut out = Vec::with_capacity(self.k);
        let mut start = 0;
        for &c in cuts.iter().chain(std::iter::once(&self.n)) {
            out.push(self.perm[start..c].to_vec());
            start = c;
        }
        out
    }
}

impl Iterator for KBins {
    type Item = Vec<Vec<usize>>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.done {
            return None;
        }
        if self.cuts.is_none() {
            self.cuts = Some(self.first_cuts());
        } else if !self.advance_cuts() {
            if !(self.permute && self.advance_perm()) {
                self.done = true;
                return None;
            }
            self.cuts = Some(self.first_cuts());
        }
        Some(self.bins())
    }
}

#[cfg(test)]
mod tests {
    use super::KBins;

    #[test]
    fn in_order() {
        let all: Vec<_> = KBins::new(4, 2, false).collect();
        assert_eq!(
            all,
            vec![
                vec![vec![0], vec![1, 2, 3]],
                vec![vec![0, 1], vec![2, 3]],
                vec![vec![0, 1, 2], vec![3]],
            ]
        );
        assert_eq!(KBins::new(3, 3, false).count(), 1);
        assert_eq!(
            KBins::new(3, 1, false).collect::<Vec<_>>(),
            vec![vec![vec![0, 1, 2]]]
        );
        assert_eq!(KBins::new(2, 3, false).count(), 0);
        assert_eq!(KBins::new(2, 0, false).count(), 0);
    }

    #[test]
    fn permuted() {
        let all: Vec<_> = KBins::new(3, 2, true).collect();
        assert_eq!(all.len(), 12);
        assert_eq!(all[0], vec![vec![0], vec![1, 2]]);
        assert_eq!(all[2], vec![vec![0], vec![2, 1]]);
        assert_eq!(all[11], vec![vec![2, 1], vec![0]]);
    }
}
