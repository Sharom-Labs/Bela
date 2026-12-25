//! Cyclic reductions, cyclic subwords and conjugates, powers.

use super::Word;

/// `seq[start:stop]` with Python's slice semantics.
fn py_slice<T: Clone>(seq: &[T], start: Option<i64>, stop: i64) -> Vec<T> {
    let n = seq.len() as i64;
    let norm = |i: i64| -> usize { (if i < 0 { (n + i).max(0) } else { i.min(n) }) as usize };
    let (a, b) = (norm(start.unwrap_or(0)), norm(stop));
    if b <= a {
        Vec::new()
    } else {
        seq[a..b].to_vec()
    }
}

impl Word {
    /// `cyclic_subword(from_i, to_j)`: letters `from_i..to_j` of the word
    /// repeated cyclically.
    pub fn cyclic_subword(&self, from_i: i64, to_j: i64) -> crate::Result<Word> {
        let l = self.len() as i64;
        if l == 0 {
            return Ok(Word::identity());
        }
        let lf = self.letters();
        let (mut f, mut t) = (from_i, to_j);
        let period1 = f / l;
        if f >= l {
            f -= l * period1;
            t -= l * period1;
        }
        let diff = t - f;
        let mut word = py_slice(&lf, Some(f), t);
        let period2 = t / l - 1;
        for _ in 0..period2.max(0) {
            word.extend_from_slice(&lf);
        }
        word.extend(py_slice(&lf, None, diff - l + f - l * period2));
        Ok(Word::from_letters(&word))
    }

    /// Cyclic rotations in order of first appearance, including the identity
    /// as its own rotation in the native word API.
    pub fn cyclic_conjugates(&self) -> Vec<Word> {
        let n = self.len() as i64;
        if n == 0 {
            return vec![self.clone()];
        }
        let mut out: Vec<Word> = Vec::new();
        for i in 0..n {
            let w = self.cyclic_subword(i, i + n).unwrap();
            if !out.contains(&w) {
                out.push(w);
            }
        }
        out
    }

    /// `is_cyclically_reduced()`.
    pub fn is_cyclically_reduced(&self) -> bool {
        if self.is_empty() {
            return true;
        }
        let ls = self.letters();
        ls[0] != -ls[ls.len() - 1]
    }

    /// `identity_cyclic_reduction()`.
    pub fn identity_cyclic_reduction(&self) -> Word {
        let mut w = self.clone();
        while !w.is_cyclically_reduced() {
            let n = w.0.len();
            let (g0, e1) = w.0[0];
            let e2 = w.0[n - 1].1;
            let mut rep = Vec::new();
            if e1 + e2 != 0 {
                rep.push((g0, e1 + e2));
            }
            if n >= 2 {
                rep.extend_from_slice(&w.0[1..n - 1]);
            }
            w = Word(rep);
        }
        w
    }

    /// `cyclic_reduction(removed=True)`: the reduced word and the removed
    /// prefix `g` with `self = g*w*g**-1`.
    pub fn cyclic_reduction(&self) -> (Word, Word) {
        let mut w = self.clone();
        let mut g = Word::identity();
        while !w.is_cyclically_reduced() {
            let n = w.0.len();
            let exp = w.0[0].1.abs().min(w.0[n - 1].1.abs());
            let start = w.letter_word(0).unwrap().pow(exp);
            let end = w.letter_word(-1).unwrap().pow(exp);
            w = start.inverse().mul(&w).mul(&end.inverse());
            g = g.mul(&start);
        }
        (w, g)
    }

    /// `is_cyclic_conjugate(w)`.
    pub fn is_cyclic_conjugate(&self, w: &Word) -> bool {
        if self.len() != w.len() {
            return false;
        }
        let l1 = self.identity_cyclic_reduction().letters();
        let l2 = w.identity_cyclic_reduction().letters();
        if l1.len() != l2.len() {
            return false;
        }
        if l1.is_empty() {
            return true;
        }
        let n = l2.len();
        (0..n).any(|s| (0..n).all(|i| l1[i] == l2[(s + i) % n]))
    }

    /// `power_of(other)`: whether the word is a power of `other`.
    pub fn power_of(&self, other: &Word) -> bool {
        if self.is_identity() {
            return true;
        }
        let l = other.len();
        if l == 0 {
            return false;
        }
        if l == 1 {
            let gens = self.contains_generators();
            let og = other.0[0].0;
            return gens.len() == 1 && gens[0] == og;
        }
        let (reduced, r1) = self.cyclic_reduction();
        if !r1.is_identity() {
            let (other, r2) = other.cyclic_reduction();
            if r1 == r2 {
                return reduced.power_of(&other);
            }
            return false;
        }
        let n = self.len();
        if n < l || n % l != 0 {
            return false;
        }
        let prefix = self.subword(0, l as i64, true).unwrap();
        if prefix == *other || prefix.inverse() == *other {
            let rest = self.subword(l as i64, n as i64, true).unwrap();
            return rest.power_of(other);
        }
        false
    }
}

#[cfg(test)]
#[path = "cyclic/tests.rs"]
mod tests;
