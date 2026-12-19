//! Knuth-Bendix completion (`make_confluent`) and the confluence check.

use super::{RewritingSystem, TOO_MANY_RULES};
use crate::Result;
use crate::free_groups::Word;

/// The words in which `r1` and `r2` overlap (`_overlaps`).
fn overlaps(r1: &Word, r2: &Word) -> Vec<Word> {
    let (l1, l2) = (r1.len() as i64, r2.len() as i64);
    let mut out = Vec::new();
    for j in 1..l1 + l2 {
        let s = |w: &Word, a: i64, b: i64| w.subword(a, b, false).unwrap();
        if s(r1, l1 - j, l1 + l2 - j) == s(r2, j - l1, j) {
            let a = s(r1, 0, l1 - j).mul(&s(r2, 0, j - l1));
            let b = s(r2, j - l1, j);
            let c = s(r2, j, l2).mul(&s(r1, l1 + l2 - j, l1));
            out.push(a.mul(&b).mul(&c));
        }
    }
    out
}

/// The outcome of `_process_overlap`.
enum Outcome {
    Keys(Vec<Word>),
    CheckFailed,
    TooMany,
    Nothing,
}

impl RewritingSystem {
    fn process_overlap(&mut self, w: &Word, r1: &Word, r2: &Word, check: bool) -> Result<Outcome> {
        let s = w.eliminate_nonempty_word(r1, self.rules.get(r1), false, true);
        let s = self.reduce(&s, None);
        let t = w.eliminate_nonempty_word(r2, self.rules.get(r2), false, true);
        let t = self.reduce(&t, None);
        if s == t {
            return Ok(Outcome::Nothing);
        }
        if check {
            return Ok(Outcome::CheckFailed);
        }
        match self.add_rule(&t, &s, check) {
            Ok(k) => Ok(Outcome::Keys(k)),
            Err(e) if e.message == TOO_MANY_RULES => Ok(Outcome::TooMany),
            Err(e) => Err(e),
        }
    }

    /// `make_confluent(check)`: run Knuth-Bendix completion (or, with
    /// `check`, only test for confluence).
    pub fn make_confluent(&mut self, check: bool) -> Result<Option<bool>> {
        if self.max_exceeded {
            return Ok(self.is_confluent);
        }
        let mut lhs: Vec<Word> = self.rules.0.iter().map(|e| e.0.clone()).collect();
        let mut added = 0usize;
        let mut i = 0;
        while i < lhs.len() {
            let r1 = lhs[i].clone();
            i += 1;
            let mut j = 0;
            while j < lhs.len() {
                let r2 = lhs[j].clone();
                j += 1;
                if r1 == r2 {
                    continue;
                }
                let mut ovs = overlaps(&r1, &r2);
                ovs.extend(overlaps(&r1.inverse(), &r2));
                if ovs.is_empty() {
                    continue;
                }
                for w in &ovs {
                    match self.process_overlap(w, &r1, &r2, check)? {
                        Outcome::CheckFailed => return Ok(Some(false)),
                        Outcome::Keys(k) if !k.is_empty() => {
                            added += k.len();
                            lhs.extend(k);
                        }
                        Outcome::TooMany => return Ok(self.is_confluent),
                        _ => {}
                    }
                }
                if added > self.tidyint && !check {
                    let (r, a) = self.remove_redundancies();
                    added = 0;
                    if !r.is_empty() {
                        i = r
                            .iter()
                            .filter_map(|s| lhs.iter().position(|l| l == s))
                            .min()
                            .unwrap_or(i);
                    }
                    lhs.retain(|l| !r.contains(l));
                    lhs.extend(a);
                    if r.contains(&r1) {
                        break;
                    }
                }
            }
        }
        self.is_confluent = Some(true);
        if !check {
            self.remove_redundancies();
        }
        Ok(Some(true))
    }

    /// `_check_confluence()`.
    pub fn check_confluence(&mut self) -> Result<bool> {
        Ok(self.make_confluent(true)?.unwrap_or(false))
    }
}
