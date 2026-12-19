//! Words of free groups (SymPy's `FreeGroupElement`), in array form: a
//! list of syllables `(generator index, exponent)`. Products cancel at the
//! junction only, as SymPy's `zero_mul_simp` does, so a word built from
//! generators by products and powers is reduced.
//!
//! A letter is a signed generator number: `i + 1` for generator `i`,
//! `-(i + 1)` for its inverse ([`letter`]).
//!
//! [`words`] holds subwords and substitution, [`cyclic`] the cyclic
//! reductions and conjugates.

pub mod cyclic;
pub mod words;

use std::cmp::Ordering;

use crate::{Error, Result};

/// A syllable: a generator index and a nonzero exponent.
pub type Syllable = (u32, i64);

/// A word in array form.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Word(pub Vec<Syllable>);

/// The letter of generator `g` to the power `sign`.
pub fn letter(g: u32, sign: i64) -> i32 {
    if sign > 0 {
        g as i32 + 1
    } else {
        -(g as i32 + 1)
    }
}

/// The generator of a letter.
pub fn letter_gen(l: i32) -> u32 {
    l.unsigned_abs() - 1
}

impl Word {
    pub fn identity() -> Word {
        Word(Vec::new())
    }

    pub fn generator(g: u32) -> Word {
        Word(vec![(g, 1)])
    }

    pub fn from_letter(l: i32) -> Word {
        Word(vec![(letter_gen(l), if l > 0 { 1 } else { -1 })])
    }

    pub fn is_identity(&self) -> bool {
        self.0.is_empty()
    }

    /// `len(w)`: the number of letters.
    pub fn len(&self) -> usize {
        self.0.iter().map(|s| s.1.unsigned_abs() as usize).sum()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// `letter_form`.
    pub fn letters(&self) -> Vec<i32> {
        let mut out = Vec::with_capacity(self.len());
        for &(g, e) in &self.0 {
            for _ in 0..e.unsigned_abs() {
                out.push(letter(g, e));
            }
        }
        out
    }

    /// Convert letters to a reduced word, including cancellations exposed
    /// by cyclic rotation or concatenation.
    pub fn from_letters(ls: &[i32]) -> Word {
        let mut out: Vec<Syllable> = Vec::new();
        for &l in ls {
            let g = letter_gen(l);
            let e = if l > 0 { 1 } else { -1 };
            if let Some(last) = out.last_mut().filter(|s| s.0 == g) {
                last.1 += e;
                if last.1 == 0 {
                    out.pop();
                }
            } else {
                out.push((g, e));
            }
        }
        Word(out)
    }

    /// `self*other`, cancelling at the junction.
    pub fn mul(&self, other: &Word) -> Word {
        if self.is_identity() {
            return other.clone();
        }
        if other.is_identity() {
            return self.clone();
        }
        let mut r = self.0.clone();
        r.extend_from_slice(&other.0);
        let mut index = self.0.len() as isize - 1;
        while index >= 0
            && (index as usize) + 1 < r.len()
            && r[index as usize].0 == r[index as usize + 1].0
        {
            let iu = index as usize;
            let exp = r[iu].1 + r[iu + 1].1;
            r[iu].1 = exp;
            r.remove(iu + 1);
            if exp == 0 {
                r.remove(iu);
                index -= 1;
            }
        }
        Word(r)
    }

    /// `inverse()`.
    pub fn inverse(&self) -> Word {
        Word(self.0.iter().rev().map(|&(g, e)| (g, -e)).collect())
    }

    /// `self**n`, by repeated squaring as SymPy computes it.
    pub fn pow(&self, n: i64) -> Word {
        let mut result = Word::identity();
        if n == 0 {
            return result;
        }
        let (mut n, mut x) = if n < 0 {
            (n.unsigned_abs(), self.inverse())
        } else {
            (n as u64, self.clone())
        };
        loop {
            if n % 2 == 1 {
                result = result.mul(&x);
            }
            n >>= 1;
            if n == 0 {
                break;
            }
            x = x.mul(&x);
        }
        result
    }

    /// `self[i]` as a word (Python indexing; `None` out of range).
    pub fn letter_word(&self, i: i64) -> Option<Word> {
        let ls = self.letters();
        let n = ls.len() as i64;
        let j = if i < 0 { n + i } else { i };
        if j < 0 || j >= n {
            return None;
        }
        Some(Word::from_letter(ls[j as usize]))
    }

    /// The order SymPy's `__lt__` defines: shorter first, then letter by
    /// letter by generator index and then exponent sign.
    pub fn cmp_sympy(&self, other: &Word) -> Ordering {
        let (l, m) = (self.len(), other.len());
        if l != m {
            return l.cmp(&m);
        }
        for (a, b) in self.letters().iter().zip(other.letters()) {
            let (p, q) = (letter_gen(*a), letter_gen(b));
            if p != q {
                return p.cmp(&q);
            }
            if a.signum() != b.signum() {
                return a.signum().cmp(&b.signum());
            }
        }
        Ordering::Equal
    }

    pub fn lt(&self, other: &Word) -> bool {
        self.cmp_sympy(other) == Ordering::Less
    }

    /// `exponent_sum(gen)` for a generator or inverse letter word.
    pub fn exponent_sum(&self, g: &Word) -> Result<i64> {
        if g.len() != 1 {
            return Err(Error::value(
                "gen must be a generator or inverse of a generator",
            ));
        }
        let (sg, se) = g.0[0];
        Ok(se
            * self
                .0
                .iter()
                .filter(|s| s.0 == sg)
                .map(|s| s.1)
                .sum::<i64>())
    }

    /// `generator_count(gen)`.
    pub fn generator_count(&self, g: &Word) -> Result<i64> {
        if g.len() != 1 || g.0[0].1 < 0 {
            return Err(Error::value("gen must be a generator"));
        }
        let (sg, se) = g.0[0];
        Ok(se
            * self
                .0
                .iter()
                .filter(|s| s.0 == sg)
                .map(|s| s.1.abs())
                .sum::<i64>())
    }

    /// The generators occurring in the word, in order of appearance.
    pub fn contains_generators(&self) -> Vec<u32> {
        let mut out: Vec<u32> = Vec::new();
        for s in &self.0 {
            if !out.contains(&s.0) {
                out.push(s.0);
            }
        }
        out
    }
}
