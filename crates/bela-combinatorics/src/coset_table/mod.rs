//! Coset tables and Todd-Coxeter coset enumeration (SymPy's
//! `coset_table.py`): the table, definitions and scans here,
//! coincidences in [`coincidence`], standardizing and compressing in
//! [`normalize`], the HLT and Felsch strategies in [`enumerate`].
//!
//! Columns follow SymPy's alphabet `A = [x_0, x_0**-1, x_1, ...]`: the
//! letter of generator `g` is column `2g`, its inverse `2g + 1`.
//! "Modified" enumeration also keeps, for each entry, a word `P` in the
//! subgroup generators (`a_0, a_1, ...`) it stands for.

pub mod coincidence;
pub mod enumerate;
pub mod normalize;

#[cfg(test)]
mod source_state_tests;

use std::collections::HashMap;

use crate::free_groups::Word;
use crate::{Error, Result};

/// The column of a letter.
pub fn col(l: i32) -> usize {
    2 * (l.unsigned_abs() as usize - 1) + usize::from(l < 0)
}

/// The column of a letter's inverse.
pub fn inv_col(l: i32) -> usize {
    col(l) ^ 1
}

/// The letter of a column.
pub fn col_letter(c: usize) -> i32 {
    let g = (c / 2) as i32 + 1;
    if c % 2 == 0 { g } else { -g }
}

#[derive(Clone, Debug)]
pub struct CosetTable {
    /// The number of generators of the group.
    pub ngens: usize,
    pub relators: Vec<Word>,
    pub subgroup: Vec<Word>,
    pub limit: usize,
    pub max_stack_size: usize,
    pub table: Vec<Vec<Option<usize>>>,
    pub p: Vec<usize>,
    /// SymPy's `P`: the subgroup words of the entries (modified methods).
    pub pw: Vec<Vec<Option<Word>>>,
    pub p_p: HashMap<usize, Word>,
    pub deduction_stack: Vec<(usize, i32)>,
}

impl CosetTable {
    pub fn new(ngens: usize, relators: Vec<Word>, subgroup: Vec<Word>, limit: usize) -> CosetTable {
        CosetTable {
            ngens,
            relators,
            subgroup,
            limit,
            max_stack_size: 100,
            table: vec![vec![None; 2 * ngens]],
            p: vec![0],
            pw: vec![vec![None; 2 * ngens]],
            p_p: HashMap::from([(0, Word::identity())]),
            deduction_stack: Vec::new(),
        }
    }

    /// Rewrite an element as a word in the subgroup generators using a
    /// complete modified coset table. A nonzero final coset is a nonmember.
    pub fn subgroup_word(&self, word: &Word) -> Result<Word> {
        let mut coset = 0;
        let mut result = Word::identity();
        for letter in word.letters() {
            let column = col(letter);
            if let Some(w) = &self.pw[coset][column] {
                result = result.mul(w);
            }
            coset = self.table[coset][column]
                .ok_or_else(|| Error::value("coset table is incomplete"))?;
        }
        if coset != 0 {
            return Err(Error::value(
                "Given element is not in the image of the homomorphism.",
            ));
        }
        Ok(result)
    }

    pub fn width(&self) -> usize {
        2 * self.ngens
    }

    /// `omega`: the live cosets.
    pub fn omega(&self) -> Vec<usize> {
        (0..self.p.len()).filter(|&c| self.p[c] == c).collect()
    }

    /// `n`: one more than the largest live coset.
    pub fn n(&self) -> usize {
        if self.table.is_empty() {
            return 0;
        }
        self.omega().iter().max().map_or(0, |m| m + 1)
    }

    pub fn is_complete(&self) -> bool {
        self.omega()
            .iter()
            .all(|&c| self.table[c].iter().all(|e| e.is_some()))
    }

    /// `copy()` (table, `p` and the deduction stack).
    pub fn copy(&self) -> CosetTable {
        let mut c = CosetTable::new(
            self.ngens,
            self.relators.clone(),
            self.subgroup.clone(),
            self.limit,
        );
        c.max_stack_size = self.max_stack_size;
        c.table = self.table.clone();
        c.p = self.p.clone();
        c.deduction_stack = self.deduction_stack.clone();
        c
    }

    fn check_limit(&self) -> Result<()> {
        if self.table.len() >= self.limit {
            return Err(Error::value(format!(
                "the coset enumeration has defined more than {} cosets. Try with a greater value max number of cosets ",
                self.limit
            )));
        }
        Ok(())
    }

    /// `define(alpha, x, modified)`.
    pub fn define(&mut self, alpha: usize, x: i32, modified: bool) -> Result<()> {
        self.check_limit()?;
        let w = self.width();
        let beta = self.table.len();
        self.table.push(vec![None; w]);
        self.pw.push(vec![None; w]);
        self.p.push(beta);
        self.table[alpha][col(x)] = Some(beta);
        self.table[beta][inv_col(x)] = Some(alpha);
        if modified {
            self.pw[alpha][col(x)] = Some(Word::identity());
            self.pw[beta][inv_col(x)] = Some(Word::identity());
            self.p_p.insert(beta, Word::identity());
        }
        Ok(())
    }

    /// `define_c(alpha, x)`.
    pub fn define_c(&mut self, alpha: usize, x: i32) -> Result<()> {
        self.check_limit()?;
        let beta = self.table.len();
        self.table.push(vec![None; self.width()]);
        self.p.push(beta);
        self.table[alpha][col(x)] = Some(beta);
        self.table[beta][inv_col(x)] = Some(alpha);
        self.deduction_stack.push((alpha, x));
        Ok(())
    }

    fn entry(&self, c: usize, column: usize) -> Option<usize> {
        self.table[c][column]
    }

    fn pword(&self, c: usize, column: usize) -> Result<Word> {
        self.pw
            .get(c)
            .and_then(|r| r[column].clone())
            .ok_or_else(|| Error::type_("unsupported operand type(s) for *: 'NoneType'"))
    }

    pub(crate) fn pp(&self, c: usize) -> Result<Word> {
        self.p_p
            .get(&c)
            .cloned()
            .ok_or_else(|| Error::value(format!("KeyError: {c}")))
    }

    /// `scan_c(alpha, word)` (Felsch: deduce, never define).
    pub fn scan_c(&mut self, alpha: usize, word: &[i32]) {
        let (mut f, mut b) = (alpha, alpha);
        let mut i = 0isize;
        let mut j = word.len() as isize - 1;
        while i <= j {
            match self.entry(f, col(word[i as usize])) {
                Some(n) => f = n,
                None => break,
            }
            i += 1;
        }
        if i > j {
            if f != b {
                self.coincidence_c(f, b);
            }
            return;
        }
        while j >= i {
            match self.entry(b, inv_col(word[j as usize])) {
                Some(n) => b = n,
                None => break,
            }
            j -= 1;
        }
        if j < i {
            self.coincidence_c(f, b);
        } else if j == i {
            let x = word[i as usize];
            self.table[f][col(x)] = Some(b);
            self.table[b][inv_col(x)] = Some(f);
            self.deduction_stack.push((f, x));
        }
    }

    /// `scan(alpha, word, y, fill, modified)`.
    pub fn scan(
        &mut self,
        alpha: usize,
        word: &[i32],
        y: Option<&Word>,
        fill: bool,
        modified: bool,
    ) -> Result<()> {
        let (mut f, mut b) = (alpha, alpha);
        let mut i = 0isize;
        let mut j = word.len() as isize - 1;
        let mut b_p = y.cloned().unwrap_or_default();
        let mut f_p = Word::identity();
        let mut first = true;
        while fill || first {
            first = false;
            while i <= j {
                let c = col(word[i as usize]);
                let Some(n) = self.entry(f, c) else { break };
                if modified {
                    f_p = f_p.mul(&self.pword(f, c)?);
                }
                f = n;
                i += 1;
            }
            if i > j {
                if f != b {
                    if modified {
                        let w = f_p.inverse().mul(&y.cloned().unwrap_or_default());
                        self.coincidence(f, b, Some(&w), true)?;
                    } else {
                        self.coincidence(f, b, None, false)?;
                    }
                }
                return Ok(());
            }
            while j >= i {
                let c = inv_col(word[j as usize]);
                let Some(n) = self.entry(b, c) else { break };
                if modified {
                    b_p = b_p.mul(&self.pword(b, c)?);
                }
                b = n;
                j -= 1;
            }
            if j < i {
                if modified {
                    let w = f_p.inverse().mul(&b_p);
                    self.coincidence(f, b, Some(&w), true)?;
                } else {
                    self.coincidence(f, b, None, false)?;
                }
            } else if j == i {
                let x = word[i as usize];
                self.table[f][col(x)] = Some(b);
                self.table[b][inv_col(x)] = Some(f);
                if modified {
                    self.pw[f][col(x)] = Some(f_p.inverse().mul(&b_p));
                    self.pw[b][inv_col(x)] = Some(b_p.inverse().mul(&f_p));
                }
                return Ok(());
            } else if fill {
                self.define(f, word[i as usize], modified)?;
            }
        }
        Ok(())
    }

    /// `scan_check(alpha, word)`.
    pub fn scan_check(&mut self, alpha: usize, word: &[i32]) -> bool {
        let (mut f, mut b) = (alpha, alpha);
        let mut i = 0isize;
        let mut j = word.len() as isize - 1;
        while i <= j {
            match self.entry(f, col(word[i as usize])) {
                Some(n) => f = n,
                None => break,
            }
            i += 1;
        }
        if i > j {
            return f == b;
        }
        while j >= i {
            match self.entry(b, inv_col(word[j as usize])) {
                Some(n) => b = n,
                None => break,
            }
            j -= 1;
        }
        if j < i {
            return false;
        }
        if j == i {
            let x = word[i as usize];
            self.table[f][col(x)] = Some(b);
            self.table[b][inv_col(x)] = Some(f);
        }
        true
    }

    /// `scan_and_fill_c(alpha, word)`.
    pub fn scan_and_fill_c(&mut self, alpha: usize, word: &[i32]) -> Result<()> {
        let (mut f, mut b) = (alpha, alpha);
        let mut i = 0isize;
        let mut j = word.len() as isize - 1;
        loop {
            while i <= j {
                match self.entry(f, col(word[i as usize])) {
                    Some(n) => f = n,
                    None => break,
                }
                i += 1;
            }
            if i > j {
                if f != b {
                    self.coincidence_c(f, b);
                }
                return Ok(());
            }
            while j >= i {
                match self.entry(b, inv_col(word[j as usize])) {
                    Some(n) => b = n,
                    None => break,
                }
                j -= 1;
            }
            if j < i {
                self.coincidence_c(f, b);
            } else if j == i {
                let x = word[i as usize];
                self.table[f][col(x)] = Some(b);
                self.table[b][inv_col(x)] = Some(f);
                self.deduction_stack.push((f, x));
            } else {
                self.define_c(f, word[i as usize])?;
            }
        }
    }

    /// `look_ahead()`: scan every live coset under the relators.
    pub fn look_ahead(&mut self) -> Result<()> {
        let rels: Vec<Vec<i32>> = self.relators.iter().map(|r| r.letters()).collect();
        for beta in self.omega() {
            for w in &rels {
                self.scan(beta, w, None, false, false)?;
                if self.p[beta] < beta {
                    break;
                }
            }
        }
        Ok(())
    }

    /// `process_deductions(R_c_x, R_c_x_inv)`.
    pub fn process_deductions(&mut self, r_x: &[Vec<i32>], r_x_inv: &[Vec<i32>]) -> Result<()> {
        while !self.deduction_stack.is_empty() {
            if self.deduction_stack.len() >= self.max_stack_size {
                self.look_ahead()?;
                self.deduction_stack.clear();
                continue;
            }
            let (alpha, x) = self.deduction_stack.pop().unwrap();
            if self.p[alpha] == alpha {
                for w in r_x {
                    self.scan_c(alpha, w);
                    if self.p[alpha] < alpha {
                        break;
                    }
                }
            }
            if let Some(beta) = self.table[alpha][col(x)]
                && self.p[beta] == beta
            {
                for w in r_x_inv {
                    self.scan_c(beta, w);
                    if self.p[beta] < beta {
                        break;
                    }
                }
            }
        }
        Ok(())
    }

    /// `process_deductions_check(R_c_x, R_c_x_inv)`.
    pub fn process_deductions_check(&mut self, r_x: &[Vec<i32>], r_x_inv: &[Vec<i32>]) -> bool {
        while let Some((alpha, x)) = self.deduction_stack.pop() {
            if !r_x.iter().all(|w| self.scan_check(alpha, w)) {
                return false;
            }
            if let Some(beta) = self.table[alpha][col(x)]
                && !r_x_inv.iter().all(|w| self.scan_check(beta, w))
            {
                return false;
            }
        }
        true
    }

    /// `coset_representative(coset)`: a word taking coset 0 to `coset`.
    pub fn coset_representative(&self, coset: usize) -> Result<Option<Word>> {
        for c in 0..self.width() {
            let gamma = self.table[coset][c];
            if coset == 0 {
                return Ok(Some(Word::identity()));
            }
            let gamma = gamma.ok_or_else(|| {
                Error::type_("'<' not supported between instances of 'NoneType' and 'int'")
            })?;
            if gamma < coset {
                let rep = self.coset_representative(gamma)?.unwrap_or_default();
                return Ok(Some(rep.mul(&Word::from_letter(-col_letter(c)))));
            }
        }
        Ok(None)
    }
}
