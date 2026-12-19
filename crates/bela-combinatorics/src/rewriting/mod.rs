//! Rewriting systems of finitely presented groups (SymPy's
//! `RewritingSystem`): rules `lhs -> rhs` with `rhs < lhs`, reduction,
//! Knuth-Bendix completion ([`confluence`]) and the reduction automaton
//! ([`automaton`]).

pub mod automaton;
pub mod confluence;

use std::collections::VecDeque;

use crate::free_groups::Word;
use crate::{Error, Result};
use automaton::Automaton;

/// The message of the error SymPy raises as `RuntimeError`.
pub const TOO_MANY_RULES: &str = "Too many rules were defined.";

/// Rules in insertion order, as SymPy's dict of them.
#[derive(Clone, Debug, Default)]
pub struct Rules(pub Vec<(Word, Word)>);

impl Rules {
    pub fn get(&self, k: &Word) -> Option<&Word> {
        self.0.iter().find(|e| e.0 == *k).map(|e| &e.1)
    }

    pub fn contains(&self, k: &Word) -> bool {
        self.0.iter().any(|e| e.0 == *k)
    }

    pub fn insert(&mut self, k: Word, v: Word) {
        match self.0.iter_mut().find(|e| e.0 == k) {
            Some(e) => e.1 = v,
            None => self.0.push((k, v)),
        }
    }

    pub fn remove(&mut self, k: &Word) {
        self.0.retain(|e| e.0 != *k);
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// `dict.update(other)`.
    pub fn update(&mut self, other: &Rules) {
        for (k, v) in &other.0 {
            self.insert(k.clone(), v.clone());
        }
    }
}

/// `w1 > w2` for words (SymPy's `__gt__`).
pub fn gt(a: &Word, b: &Word) -> bool {
    !(a == b || a.lt(b))
}

fn push_unique(v: &mut Vec<Word>, w: Word) {
    if !v.contains(&w) {
        v.push(w);
    }
}

#[derive(Clone, Debug)]
pub struct RewritingSystem {
    pub rank: usize,
    pub rules: Rules,
    pub maxeqns: usize,
    pub tidyint: usize,
    pub max_exceeded: bool,
    pub is_confluent: Option<bool>,
    pub new_rules: Rules,
    rules_cache: VecDeque<(Word, Word)>,
    pub automaton: Option<Automaton>,
}

impl RewritingSystem {
    /// `RewritingSystem(group)` for a group with `rank` generators and
    /// these relators.
    pub fn new(rank: usize, relators: &[Word]) -> Result<RewritingSystem> {
        let mut rs = RewritingSystem {
            rank,
            rules: Rules::default(),
            maxeqns: 32767,
            tidyint: 100,
            max_exceeded: false,
            is_confluent: None,
            new_rules: Rules::default(),
            rules_cache: VecDeque::new(),
            automaton: None,
        };
        for r in relators {
            rs.add_rule(r, &Word::identity(), false)?;
        }
        rs.remove_redundancies();
        let mut alphabet: Vec<Word> = (0..rank as u32).map(Word::generator).collect();
        alphabet.extend((0..rank as u32).map(|g| Word::generator(g).inverse()));
        rs.automaton = Some(Automaton::new(alphabet));
        let mut rules = std::mem::take(&mut rs.rules);
        rs.add_to_automaton(&mut rules);
        rs.rules = rules;
        Ok(rs)
    }

    /// `set_max(n)`.
    pub fn set_max(&mut self, n: usize) {
        if n > self.maxeqns {
            self.max_exceeded = false;
        }
        self.maxeqns = n;
    }

    /// `is_confluent`.
    pub fn is_confluent(&mut self) -> Result<bool> {
        if self.is_confluent.is_none() {
            let c = self.check_confluence()?;
            self.is_confluent = Some(c);
        }
        Ok(self.is_confluent.unwrap())
    }

    fn add_rule_raw(&mut self, r1: Word, r2: Word) -> Result<()> {
        if self.rules.len() + 1 > self.maxeqns {
            let c = self.check_confluence()?;
            self.is_confluent = Some(c);
            self.max_exceeded = true;
            return Err(Error::value(TOO_MANY_RULES));
        }
        self.rules.insert(r1.clone(), r2.clone());
        if self.automaton.is_some() {
            self.new_rules.insert(r1, r2);
        }
        Ok(())
    }

    /// `add_rule(w1, w2, check)`: the new left-hand sides.
    pub fn add_rule(&mut self, w1: &Word, w2: &Word, check: bool) -> Result<Vec<Word>> {
        let mut new_keys: Vec<Word> = Vec::new();
        if w1 == w2 {
            return Ok(new_keys);
        }
        let (mut w1, mut w2) = (w1.clone(), w2.clone());
        if w1.lt(&w2) {
            std::mem::swap(&mut w1, &mut w2);
        }
        if self.rules_cache.contains(&(w1.clone(), w2.clone())) {
            return Ok(new_keys);
        }
        if self.rules_cache.len() == 50 {
            self.rules_cache.pop_front();
        }
        self.rules_cache.push_back((w1.clone(), w2.clone()));
        let (mut s1, mut s2) = (w1.clone(), w2.clone());
        let ilen = |w: &Word| w.len() as i64;
        if ilen(&s1) - ilen(&s2) < 3 {
            if !self.rules.contains(&s1) {
                push_unique(&mut new_keys, s1.clone());
                if !check {
                    self.add_rule_raw(s1.clone(), s2.clone())?;
                }
            }
            let (i2, i1) = (s2.inverse(), s1.inverse());
            if gt(&i2, &i1) && !self.rules.contains(&i2) {
                push_unique(&mut new_keys, i2.clone());
                if !check {
                    self.add_rule_raw(i2, i1)?;
                }
            }
        }
        while ilen(&s1) - ilen(&s2) > -1 {
            let g = s1.letter_word(-1).unwrap();
            s1 = s1.subword(0, ilen(&s1) - 1, true)?;
            s2 = s2.mul(&g.inverse());
            if ilen(&s1) - ilen(&s2) < 0 {
                if !self.rules.contains(&s2) {
                    if !check {
                        self.add_rule_raw(s2.clone(), s1.clone())?;
                    }
                    push_unique(&mut new_keys, s2.clone());
                }
            } else if ilen(&s1) - ilen(&s2) < 3 {
                for k in self.add_rule(&s1, &s2, check)? {
                    push_unique(&mut new_keys, k);
                }
            }
        }
        while ilen(&w1) - ilen(&w2) > -1 {
            let g = w1.letter_word(0).unwrap();
            w1 = w1.subword(1, ilen(&w1), true)?;
            w2 = g.inverse().mul(&w2);
            if ilen(&w1) - ilen(&w2) < 0 {
                if !self.rules.contains(&w2) {
                    if !check {
                        self.add_rule_raw(w2.clone(), w1.clone())?;
                    }
                    push_unique(&mut new_keys, w2.clone());
                }
            } else if ilen(&w1) - ilen(&w2) < 3 {
                for k in self.add_rule(&w1, &w2, check)? {
                    push_unique(&mut new_keys, k);
                }
            }
        }
        Ok(new_keys)
    }

    /// `_remove_redundancies(changes=True)`: the removed and added
    /// left-hand sides.
    pub fn remove_redundancies(&mut self) -> (Vec<Word>, Vec<Word>) {
        let mut removed = Vec::new();
        let mut added = Vec::new();
        let rules = self.rules.clone();
        for (r, rv) in &rules.0 {
            let v = self.reduce(r, Some(r));
            let w = self.reduce(rv, None);
            if v != *r {
                self.rules.remove(r);
                push_unique(&mut removed, r.clone());
                if gt(&v, &w) {
                    push_unique(&mut added, v.clone());
                    self.rules.insert(v, w);
                } else if v.lt(&w) {
                    push_unique(&mut added, w.clone());
                    self.rules.insert(w, v);
                }
            } else {
                self.rules.insert(v, w);
            }
        }
        (removed, added)
    }

    /// `reduce(word, exclude)`.
    pub fn reduce(&self, word: &Word, exclude: Option<&Word>) -> Word {
        let rules: Vec<&(Word, Word)> = self
            .rules
            .0
            .iter()
            .filter(|e| Some(&e.0) != exclude)
            .collect();
        let mut new = word.clone();
        loop {
            let mut again = false;
            for (r, v) in rules.iter().map(|e| (&e.0, &e.1)) {
                let prev = new.clone();
                let inverse = !gt(&v.inverse(), &r.inverse());
                new = new.eliminate_nonempty_word(r, Some(v), true, inverse);
                if new != prev {
                    again = true;
                }
            }
            if !again {
                return new;
            }
        }
    }
}
