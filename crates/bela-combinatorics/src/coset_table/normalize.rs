//! Normal forms of coset tables: `switch`, `standardize`, `compress`,
//! and the cyclic conjugates of the relators by first letter.

use super::{CosetTable, col};
use crate::free_groups::Word;
use crate::{Error, Result};

impl CosetTable {
    /// `switch(beta, gamma)`: exchange two cosets.
    pub fn switch(&mut self, beta: usize, gamma: usize) {
        for x in 0..self.width() {
            let z = self.table[gamma][x];
            self.table[gamma][x] = self.table[beta][x];
            self.table[beta][x] = z;
            for alpha in 0..self.p.len() {
                if self.p[alpha] == alpha {
                    if self.table[alpha][x] == Some(beta) {
                        self.table[alpha][x] = Some(gamma);
                    } else if self.table[alpha][x] == Some(gamma) {
                        self.table[alpha][x] = Some(beta);
                    }
                }
            }
        }
    }

    /// `standardize()`: number the cosets in order of first appearance.
    pub fn standardize(&mut self) -> Result<()> {
        let mut gamma = 1;
        let n = self.n();
        for alpha in 0..n {
            for x in 0..self.width() {
                let beta = self.table[alpha][x].ok_or_else(|| {
                    Error::type_("'>=' not supported between instances of 'NoneType' and 'int'")
                })?;
                if beta >= gamma {
                    if beta > gamma {
                        self.switch(gamma, beta);
                    }
                    gamma += 1;
                    if gamma == self.n() {
                        return Ok(());
                    }
                }
            }
        }
        Ok(())
    }

    /// `compress()`: remove the dead cosets.
    pub fn compress(&mut self) -> Result<()> {
        let chi: Vec<usize> = (0..self.p.len()).filter(|&i| self.p[i] != i).collect();
        let mut gamma: isize = -1;
        for alpha in self.omega() {
            gamma += 1;
            let g = gamma as usize;
            if g != alpha {
                for x in 0..self.width() {
                    self.table[g][x] = self.table[alpha][x];
                }
            }
        }
        let n = (gamma + 1) as usize;
        self.p = (0..n).collect();
        self.table.truncate(n);
        for row in self.table.iter_mut() {
            for e in row.iter_mut() {
                let v = e.ok_or_else(|| {
                    Error::type_("unsupported operand type(s) for -=: 'NoneType' and 'int'")
                })?;
                *e = Some(v - chi.partition_point(|&c| c < v));
            }
        }
        Ok(())
    }

    /// `conjugates(R)`: the cyclic conjugates of the relators and their
    /// inverses, grouped by first letter (by column).
    pub fn conjugates(&self, rels: &[Word]) -> Vec<Vec<Word>> {
        conjugates_by_letter(rels, self.width())
    }
}

/// The cyclic conjugates of `rels` and of their inverses, grouped by the
/// column of their first letter.
pub fn conjugates_by_letter(rels: &[Word], width: usize) -> Vec<Vec<Word>> {
    let mut all: Vec<Word> = Vec::new();
    for r in rels {
        for w in r
            .cyclic_conjugates()
            .into_iter()
            .chain(r.inverse().cyclic_conjugates())
        {
            if !all.contains(&w) {
                all.push(w);
            }
        }
    }
    let mut out = vec![Vec::new(); width];
    for w in all {
        if let Some(&l) = w.letters().first() {
            out[col(l)].push(w);
        }
    }
    out
}
