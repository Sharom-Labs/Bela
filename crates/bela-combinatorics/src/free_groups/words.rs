//! Subwords, searching and substitution in words.

use super::Word;
use crate::{Error, Result};

impl Word {
    /// `subword(from_i, to_j, strict)`.
    pub fn subword(&self, from_i: i64, to_j: i64, strict: bool) -> Result<Word> {
        let n = self.len() as i64;
        let (mut f, mut t) = (from_i, to_j);
        if !strict {
            f = f.max(0);
            t = t.min(n);
        }
        if f < 0 || t > n {
            return Err(Error::value(
                "`from_i`, `to_j` must be positive and no greater than the length of associative word",
            ));
        }
        if t <= f {
            return Ok(Word::identity());
        }
        Ok(Word::from_letters(&self.letters()[f as usize..t as usize]))
    }

    /// `subword_index(word, start)`: the first position of `word`.
    pub fn subword_index(&self, word: &Word, start: usize) -> Option<usize> {
        let s = self.letters();
        let w = word.letters();
        let l = w.len();
        if s.len() < l {
            return None;
        }
        (start..=s.len() - l).find(|&i| s[i..i + l] == w[..])
    }

    /// `is_dependent(word)`: `word` or its inverse is a subword.
    pub fn is_dependent(&self, word: &Word) -> bool {
        self.subword_index(word, 0).is_some() || self.subword_index(&word.inverse(), 0).is_some()
    }

    /// `index(gen)`: the position of the letter `gen`.
    pub fn index_of(&self, g: &Word) -> Result<usize> {
        if g.len() != 1 {
            return Err(Error::value(""));
        }
        let l = g.letters()[0];
        self.letters()
            .iter()
            .position(|&x| x == l)
            .ok_or_else(|| Error::value("tuple.index(x): x not in tuple"))
    }

    /// `eliminate_word(gen, by, _all, inverse)`.
    pub fn eliminate_word(
        &self,
        g: &Word,
        by: Option<&Word>,
        all: bool,
        inverse: bool,
    ) -> Result<Word> {
        if g.is_identity() {
            return Err(Error::value("gen must be a non-empty word"));
        }
        Ok(self.eliminate_nonempty_word(g, by, all, inverse))
    }

    /// Internal substitution when the caller constructs a nonempty pattern.
    pub(crate) fn eliminate_nonempty_word(
        &self,
        g: &Word,
        by: Option<&Word>,
        all: bool,
        inverse: bool,
    ) -> Word {
        assert!(!g.is_identity(), "elimination pattern must be nonempty");
        let id = Word::identity();
        let by = by.unwrap_or(&id);
        if !self.is_dependent(g) || g == by {
            return self.clone();
        }
        if g == self {
            return by.clone();
        }
        let all = all && g.inverse() != *by;
        let l = g.len() as i64;
        let (i, k) = match self.subword_index(g, 0) {
            Some(i) => (i, 1),
            None => {
                if !inverse {
                    return self.clone();
                }
                match self.subword_index(&g.inverse(), 0) {
                    Some(i) => (i, -1),
                    None => return self.clone(),
                }
            }
        };
        let i = i as i64;
        let n = self.len() as i64;
        let head = self.subword(0, i, true).unwrap();
        let tail = self
            .subword(i + l, n, true)
            .unwrap()
            .eliminate_nonempty_word(g, Some(by), false, true);
        let word = head.mul(&by.pow(k)).mul(&tail);
        if all {
            word.eliminate_nonempty_word(g, Some(by), true, inverse)
        } else {
            word
        }
    }

    /// `eliminate_words(words, _all, inverse)` for `(word, by)` pairs (a
    /// dict) or words replaced by the identity (a list).
    pub fn eliminate_words(
        &self,
        words: &[(Word, Option<Word>)],
        all: bool,
        inverse: bool,
    ) -> Result<Word> {
        if words.iter().any(|(sub, _)| sub.is_identity()) {
            return Err(Error::value("gen must be a non-empty word"));
        }
        Ok(self.eliminate_nonempty_words(words, all, inverse))
    }

    pub(crate) fn eliminate_nonempty_words(
        &self,
        words: &[(Word, Option<Word>)],
        all: bool,
        inverse: bool,
    ) -> Word {
        let mut new = self.clone();
        loop {
            let mut again = false;
            for (sub, by) in words {
                let prev = new.clone();
                new = new.eliminate_nonempty_word(sub, by.as_ref(), all, inverse);
                if new != prev {
                    again = true;
                }
            }
            if !again {
                return new;
            }
        }
    }

    /// `sub_syllables(from_i, to_j)`.
    pub fn sub_syllables(&self, from_i: i64, to_j: i64) -> Word {
        if to_j <= from_i {
            return Word::identity();
        }
        let n = self.0.len() as i64;
        let norm = |i: i64| -> usize {
            let j = if i < 0 { (n + i).max(0) } else { i.min(n) };
            j as usize
        };
        let (f, t) = (norm(from_i), norm(to_j));
        if t <= f {
            return Word::identity();
        }
        Word(self.0[f..t].to_vec())
    }

    /// `substituted_word(from_i, to_j, by)`.
    pub fn substituted_word(&self, from_i: i64, to_j: i64, by: &Word) -> Result<Word> {
        let lw = self.len() as i64;
        if from_i >= to_j || from_i > lw || to_j > lw {
            return Err(Error::value("values should be within bounds"));
        }
        if from_i == 0 && to_j == lw {
            return Ok(by.clone());
        }
        if from_i == 0 {
            return Ok(by.mul(&self.subword(to_j, lw, true)?));
        }
        if to_j == lw {
            return Ok(self.subword(0, from_i, true)?.mul(by));
        }
        Ok(self
            .subword(0, from_i, true)?
            .mul(by)
            .mul(&self.subword(to_j, lw, true)?))
    }
}
