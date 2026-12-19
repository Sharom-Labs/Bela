//! Satisfiability alone, without a model: DPLL with two watched literals,
//! unit propagation and chronological backtracking, on flat arrays.
//!
//! The assumption system's `satisfiable(...) is not False` checks need
//! only the yes/no answer, which every complete solver gives alike; the
//! model-by-model solver [`super::dpll2`] (whose models come in SymPy's
//! order) builds hash tables of sentinels and scores for each query,
//! which costs more than the search on these small instances.
#[allow(unused_imports)]
use crate::prelude::*;

/// Whether the clauses (integer literals, `v` or `-v` for variable `v >
/// 0`; a `0` literal is `false`) have a model.
pub fn satisfiable(clauses: &[Vec<i64>]) -> bool {
    Solver::new(clauses).is_some_and(|mut s| s.solve())
}

fn lit_index(l: i64) -> usize {
    let v = l.unsigned_abs() as usize;
    2 * v + usize::from(l < 0)
}

struct Solver {
    /// Clauses of two or more literals (as literal indices); the first two
    /// are watched.
    clauses: Vec<Vec<usize>>,
    /// For each literal index, the clauses watching it.
    watches: Vec<Vec<usize>>,
    /// Per variable: 0 unassigned, 1 true, -1 false.
    value: Vec<i8>,
    trail: Vec<usize>,
    /// Per decision: the trail length before it, its literal and whether
    /// it is the second (flipped) branch.
    decisions: Vec<(usize, usize, bool)>,
    /// Next trail position to propagate.
    head: usize,
    /// Variables by descending occurrence count, for the decisions.
    order: Vec<usize>,
}

impl Solver {
    /// `None` when a clause is empty (or the units contradict).
    fn new(input: &[Vec<i64>]) -> Option<Solver> {
        let nvars = input
            .iter()
            .flatten()
            .map(|l| l.unsigned_abs() as usize)
            .max()
            .unwrap_or(0);
        let mut s = Solver {
            clauses: Vec::with_capacity(input.len()),
            watches: vec![Vec::new(); 2 * nvars + 2],
            value: vec![0; nvars + 1],
            trail: Vec::with_capacity(nvars),
            decisions: Vec::new(),
            head: 0,
            order: Vec::new(),
        };
        let mut count = vec![0usize; nvars + 1];
        let mut units = Vec::new();
        let mut seen = vec![false; 2 * nvars + 2];
        'clauses: for c in input {
            let mut lits: Vec<usize> = Vec::with_capacity(c.len());
            for &l in c {
                if l == 0 {
                    continue;
                }
                let i = lit_index(l);
                if seen[i ^ 1] {
                    // a tautology
                    for &j in &lits {
                        seen[j] = false;
                    }
                    continue 'clauses;
                }
                if !seen[i] {
                    seen[i] = true;
                    lits.push(i);
                }
            }
            for &j in &lits {
                seen[j] = false;
                count[j / 2] += 1;
            }
            match lits.len() {
                0 => return None,
                1 => units.push(lits[0]),
                _ => {
                    let k = s.clauses.len();
                    s.watches[lits[0]].push(k);
                    s.watches[lits[1]].push(k);
                    s.clauses.push(lits);
                }
            }
        }
        let mut order: Vec<usize> = (1..=nvars).filter(|&v| count[v] > 0).collect();
        order.sort_by_key(|&v| std::cmp::Reverse(count[v]));
        s.order = order;
        for u in units {
            match s.lit_value(u) {
                1 => {}
                -1 => return None,
                _ => s.assign(u),
            }
        }
        Some(s)
    }

    fn lit_value(&self, i: usize) -> i8 {
        let v = self.value[i / 2];
        if i & 1 == 1 { -v } else { v }
    }

    fn assign(&mut self, i: usize) {
        self.value[i / 2] = if i & 1 == 1 { -1 } else { 1 };
        self.trail.push(i);
    }

    /// Unit propagation; `false` on a conflict.
    fn propagate(&mut self) -> bool {
        while self.head < self.trail.len() {
            let p = self.trail[self.head];
            self.head += 1;
            let falsified = p ^ 1;
            let mut ws = std::mem::take(&mut self.watches[falsified]);
            let mut i = 0;
            let mut ok = true;
            while i < ws.len() {
                let k = ws[i];
                let c = &mut self.clauses[k];
                if c[0] == falsified {
                    c.swap(0, 1);
                }
                let first = c[0];
                let fv = self.value[first / 2];
                if (if first & 1 == 1 { -fv } else { fv }) == 1 {
                    // the other watch is true
                    i += 1;
                    continue;
                }
                let mut moved = false;
                for j in 2..c.len() {
                    let l = c[j];
                    let v = self.value[l / 2];
                    let lv = if l & 1 == 1 { -v } else { v };
                    if lv != -1 {
                        c.swap(1, j);
                        self.watches[l].push(k);
                        ws.swap_remove(i);
                        moved = true;
                        break;
                    }
                }
                if moved {
                    continue;
                }
                match self.lit_value(first) {
                    -1 => {
                        ok = false;
                        break;
                    }
                    0 => self.assign(first),
                    _ => {}
                }
                i += 1;
            }
            self.watches[falsified] = ws;
            if !ok {
                return false;
            }
        }
        true
    }

    fn undo_to(&mut self, len: usize) {
        for &l in &self.trail[len..] {
            self.value[l / 2] = 0;
        }
        self.trail.truncate(len);
        self.head = len;
    }

    fn solve(&mut self) -> bool {
        let mut cursor = 0;
        loop {
            if self.propagate() {
                while cursor < self.order.len() && self.value[self.order[cursor]] != 0 {
                    cursor += 1;
                }
                let Some(&v) = self.order.get(cursor) else {
                    return true;
                };
                self.decisions.push((self.trail.len(), 2 * v, false));
                self.assign(2 * v);
            } else {
                // Backtrack to the latest decision not yet flipped.
                loop {
                    let Some((len, lit, flipped)) = self.decisions.pop() else {
                        return false;
                    };
                    self.undo_to(len);
                    if !flipped {
                        self.decisions.push((len, lit ^ 1, true));
                        self.assign(lit ^ 1);
                        break;
                    }
                }
                cursor = 0;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sat::dpll2::SatSolver;

    fn reference(clauses: &[Vec<i64>]) -> bool {
        let mut cs = Vec::new();
        for c in clauses {
            let lits: Vec<i64> = c.iter().copied().filter(|&l| l != 0).collect();
            if lits.is_empty() {
                return false;
            }
            cs.push(lits);
        }
        let n = clauses
            .iter()
            .flatten()
            .map(|l| l.unsigned_abs() as usize)
            .max()
            .unwrap_or(0);
        SatSolver::new(cs, n, None).next_model().is_some()
    }

    #[test]
    fn edge_cases() {
        crate::test_support::install_subsystems();
        assert!(satisfiable(&[]));
        assert!(!satisfiable(&[vec![]]));
        assert!(!satisfiable(&[vec![0]]));
        assert!(satisfiable(&[vec![0, 1]]));
        assert!(!satisfiable(&[vec![1], vec![-1]]));
        assert!(satisfiable(&[vec![1, -1]]));
        assert!(satisfiable(&[vec![1, 1, 2], vec![-1]]));
        assert!(!satisfiable(&[
            vec![1, 2],
            vec![1, -2],
            vec![-1, 2],
            vec![-1, -2]
        ]));
    }

    #[test]
    fn matches_dpll2_on_random_cnfs() {
        crate::test_support::install_subsystems();
        let mut seed = 0x9e3779b97f4a7c15u64;
        let mut next = |m: u64| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed % m
        };
        let (mut sat, mut unsat) = (0, 0);
        for _ in 0..3000 {
            let nvars = 1 + next(12) as i64;
            let nclauses = next(5 * nvars as u64 + 4);
            let clauses: Vec<Vec<i64>> = (0..nclauses)
                .map(|_| {
                    // Distinct literals, as `EncodedCNF.encode` gives them.
                    let mut c: Vec<i64> = vec![];
                    for _ in 0..1 + next(4) {
                        let v = 1 + next(nvars as u64) as i64;
                        let l = if next(2) == 0 { v } else { -v };
                        if !c.contains(&l) {
                            c.push(l);
                        }
                    }
                    c
                })
                .collect();
            let r = reference(&clauses);
            assert_eq!(satisfiable(&clauses), r, "{clauses:?}");
            if r { sat += 1 } else { unsat += 1 }
        }
        assert!(sat > 300 && unsat > 300, "{sat} {unsat}");
    }
}
