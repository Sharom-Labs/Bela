//! The subgroups of index at most `N` (`low_index_subgroups`, Sims'
//! algorithm: `descendant_subgroups`, `try_descendant`,
//! `first_in_class`).

use crate::coset_table::normalize::conjugates_by_letter;
use crate::coset_table::{CosetTable, col};
use crate::free_groups::Word;
use crate::{Error, Result};

struct Search<'a> {
    r1_c: Vec<Vec<Vec<i32>>>,
    r2: Vec<Vec<i32>>,
    n: usize,
    y: &'a [Word],
    found: Vec<CosetTable>,
}

/// `low_index_subgroups(G, N, Y)`: the coset tables of the subgroups of
/// index at most `n` containing `y`.
pub fn low_index_subgroups(
    ngens: usize,
    relators: &[Word],
    n: usize,
    y: &[Word],
    limit: usize,
) -> Result<Vec<CosetTable>> {
    let c = CosetTable::new(ngens, relators.to_vec(), Vec::new(), limit);
    let mut r2: Vec<Word> = Vec::new();
    for r in relators {
        if r.len() > 5 && !r2.contains(r) {
            r2.push(r.clone());
        }
    }
    let mut r1: Vec<Word> = Vec::new();
    for r in relators {
        if !r2.contains(r) {
            let w = r.identity_cyclic_reduction();
            if !r1.contains(&w) {
                r1.push(w);
            }
        }
    }
    let r1_c = conjugates_by_letter(&r1, c.width())
        .into_iter()
        .map(|ws| ws.iter().map(|w| w.letters()).collect())
        .collect();
    let mut s = Search {
        r1_c,
        r2: r2.iter().map(|w| w.letters()).collect(),
        n,
        y,
        found: Vec::new(),
    };
    s.descendants(c)?;
    Ok(s.found)
}

impl Search<'_> {
    fn descendants(&mut self, mut c: CosetTable) -> Result<()> {
        crate::interrupt::check()?;
        if c.is_complete() {
            for w in &self.r2 {
                for alpha in c.omega() {
                    if !c.scan_check(alpha, w) {
                        return Ok(());
                    }
                }
            }
            self.found.push(c);
            return Ok(());
        }
        let mut undefined = None;
        'find: for alpha in 0..c.table.len() {
            for x in 0..c.width() {
                if c.table[alpha][x].is_none() {
                    undefined = Some((alpha, x));
                    break 'find;
                }
            }
        }
        let Some((alpha, x)) = undefined else {
            return Ok(());
        };
        let mut reach = c.omega();
        reach.push(c.n());
        for beta in reach {
            if beta < self.n && (beta == c.n() || c.table[beta][x ^ 1].is_none()) {
                self.try_descendant(&c, alpha, x, beta)?;
            }
        }
        Ok(())
    }

    fn try_descendant(
        &mut self,
        c: &CosetTable,
        alpha: usize,
        x: usize,
        beta: usize,
    ) -> Result<()> {
        let mut d = c.copy();
        if beta == d.n() && beta < self.n {
            d.table.push(vec![None; d.width()]);
            d.p.push(beta);
        }
        d.table[alpha][x] = Some(beta);
        d.table[beta][x ^ 1] = Some(alpha);
        d.deduction_stack
            .push((alpha, crate::coset_table::col_letter(x)));
        let (rx, rxi) = (self.r1_c[x].clone(), self.r1_c[x ^ 1].clone());
        if !d.process_deductions_check(&rx, &rxi) {
            return Ok(());
        }
        for w in self.y {
            if !d.scan_check(0, &w.letters()) {
                return Ok(());
            }
        }
        if first_in_class(&d, self.y)? {
            self.descendants(d)?;
        }
        Ok(())
    }
}

/// `first_in_class(C, Y)`: whether the table is the first of its class
/// under renumbering.
pub fn first_in_class(c: &CosetTable, y: &[Word]) -> Result<bool> {
    let n = c.n();
    let mut lamda: isize = -1;
    let mut nu: Vec<Option<usize>> = vec![None; n];
    let mut mu: Vec<Option<usize>> = vec![None; n];
    let ycols: Vec<usize> = y
        .iter()
        .map(|w| {
            let ls = w.letters();
            if ls.len() == 1 {
                col(ls[0])
            } else {
                usize::MAX
            }
        })
        .collect();
    let bad = || Error::type_("list indices must be integers or slices, not NoneType");
    'alpha: for alpha in 1..n {
        for b in 0..=lamda {
            if let Some(m) = mu[b as usize] {
                nu[m] = None;
            }
        }
        for &yc in &ycols {
            if yc == usize::MAX {
                return Err(Error::value("KeyError: word"));
            }
            if c.table[alpha][yc] != Some(alpha) {
                continue 'alpha;
            }
        }
        mu[0] = Some(alpha);
        nu[alpha] = Some(0);
        lamda = 0;
        for beta in 0..n {
            for x in 0..c.width() {
                let gamma = c.table[beta][x];
                let m = mu[beta].ok_or_else(bad)?;
                let delta = c.table[m][x];
                let (Some(gamma), Some(delta)) = (gamma, delta) else {
                    continue 'alpha;
                };
                if nu[delta].is_none() {
                    lamda += 1;
                    nu[delta] = Some(lamda as usize);
                    mu[lamda as usize] = Some(delta);
                }
                let nd = nu[delta].unwrap();
                if nd < gamma {
                    return Ok(false);
                }
                if nd > gamma {
                    continue 'alpha;
                }
            }
        }
    }
    Ok(true)
}
