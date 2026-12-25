//! Coset enumeration: relator-based (HLT, `coset_enumeration_r`, also
//! modified) and coset-table based (Felsch, `coset_enumeration_c`).

use super::normalize::conjugates_by_letter;
use super::{CosetTable, col, col_letter};
use crate::free_groups::Word;
use crate::{ErrorKind, Result};

/// The part of a draft table an enumeration starts from.
pub struct Draft {
    pub table: Vec<Vec<Option<usize>>>,
    pub p: Vec<usize>,
    pub deduction_stack: Vec<(usize, i32)>,
}

/// Run `f`, treating a coset-limit `ValueError` as "stop" when the
/// enumeration may be incomplete.
fn limited(incomplete: bool, r: Result<()>) -> Result<bool> {
    match r {
        Ok(()) => Ok(false),
        Err(e)
            if incomplete
                && e.kind == ErrorKind::Value
                && e.message.starts_with("the coset enumeration has defined") =>
        {
            Ok(true)
        }
        Err(e) => Err(e),
    }
}

impl CosetTable {
    /// `coset_enumeration_r` on this (new) table.
    pub fn enumerate_r(
        &mut self,
        draft: Option<Draft>,
        incomplete: bool,
        modified: bool,
    ) -> Result<()> {
        if let Some(d) = draft {
            self.table = d.table;
            self.p = d.p;
        }
        let rels: Vec<Vec<i32>> = self.relators.iter().map(|r| r.letters()).collect();
        let ys: Vec<Vec<i32>> = self.subgroup.iter().map(|y| y.letters()).collect();
        for (i, y) in ys.iter().enumerate() {
            if modified {
                self.scan(0, y, Some(&Word::generator(i as u32)), true, true)?;
            } else {
                self.scan(0, y, None, true, false)?;
            }
        }
        let id = Word::identity();
        let mut alpha = 0;
        while alpha < self.p.len() {
            if alpha % 256 == 0 {
                crate::interrupt::check()?;
            }
            if self.p[alpha] == alpha {
                let r = (|| -> Result<()> {
                    for w in &rels {
                        if modified {
                            self.scan(alpha, w, Some(&id), true, true)?;
                        } else {
                            self.scan(alpha, w, None, true, false)?;
                        }
                        if self.p[alpha] < alpha {
                            break;
                        }
                    }
                    if self.p[alpha] == alpha {
                        for x in 0..self.width() {
                            if self.table[alpha][x].is_none() {
                                self.define(alpha, col_letter(x), modified)?;
                            }
                        }
                    }
                    Ok(())
                })();
                if limited(incomplete, r)? {
                    return Ok(());
                }
            }
            alpha += 1;
        }
        Ok(())
    }

    /// `coset_enumeration_c` on this (new) table.
    pub fn enumerate_c(&mut self, draft: Option<Draft>, incomplete: bool) -> Result<()> {
        if let Some(d) = draft {
            self.table = d.table;
            self.p = d.p;
            self.deduction_stack = d.deduction_stack;
            for alpha in 0..self.table.len() {
                for g in 0..self.ngens {
                    let x = g as i32 + 1;
                    if self.table[alpha][col(x)].is_some() {
                        self.deduction_stack.push((alpha, x));
                    }
                }
            }
        }
        let reduced: Vec<Word> = self
            .relators
            .iter()
            .map(|r| r.identity_cyclic_reduction())
            .collect();
        let r_c: Vec<Vec<Vec<i32>>> = conjugates_by_letter(&reduced, self.width())
            .into_iter()
            .map(|ws| ws.iter().map(|w| w.letters()).collect())
            .collect();
        let ys: Vec<Vec<i32>> = self.subgroup.iter().map(|y| y.letters()).collect();
        for y in &ys {
            self.scan_and_fill_c(0, y)?;
        }
        for x in 0..self.width() {
            self.process_deductions(&r_c[x], &r_c[x ^ 1])?;
        }
        let mut alpha = 0;
        while alpha < self.table.len() {
            if alpha % 256 == 0 {
                crate::interrupt::check()?;
            }
            if self.p[alpha] == alpha {
                let r = (|| -> Result<()> {
                    for x in 0..self.width() {
                        if self.p[alpha] != alpha {
                            break;
                        }
                        if self.table[alpha][x].is_none() {
                            self.define_c(alpha, col_letter(x))?;
                            self.process_deductions(&r_c[x], &r_c[x ^ 1])?;
                        }
                    }
                    Ok(())
                })();
                if limited(incomplete, r)? {
                    return Ok(());
                }
            }
            alpha += 1;
        }
        Ok(())
    }
}
