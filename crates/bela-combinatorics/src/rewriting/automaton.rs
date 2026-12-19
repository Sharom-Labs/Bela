//! The reduction automaton of a rewriting system (SymPy's
//! `StateMachine`): a state per proper prefix of a left-hand side
//! (`'a'`), per left-hand side (`'d'`, with its right-hand side), and the
//! start state (`'s'`).

use std::collections::HashMap;

use super::{RewritingSystem, Rules};
use crate::free_groups::Word;
use crate::{Error, Result};

/// A state's name: `'start'` or a word.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Name {
    Start,
    Word(Word),
}

#[derive(Clone, Debug)]
pub struct State {
    pub kind: char,
    pub transitions: HashMap<Word, Name>,
    pub rh_rule: Option<Word>,
}

#[derive(Clone, Debug)]
pub struct Automaton {
    pub alphabet: Vec<Word>,
    /// The states in insertion order.
    pub states: Vec<(Name, State)>,
    index: HashMap<Name, usize>,
}

impl Automaton {
    pub fn new(alphabet: Vec<Word>) -> Automaton {
        let mut a = Automaton {
            alphabet,
            states: Vec::new(),
            index: HashMap::new(),
        };
        a.add_state(Name::Start, 's', None);
        a
    }

    pub fn add_state(&mut self, name: Name, kind: char, rh_rule: Option<Word>) {
        let st = State {
            kind,
            transitions: HashMap::new(),
            rh_rule,
        };
        match self.index.get(&name) {
            Some(&i) => self.states[i].1 = st,
            None => {
                self.index.insert(name.clone(), self.states.len());
                self.states.push((name, st));
            }
        }
    }

    pub fn has(&self, name: &Name) -> bool {
        self.index.contains_key(name)
    }

    pub fn state_mut(&mut self, name: &Name) -> &mut State {
        let i = self.index[name];
        &mut self.states[i].1
    }

    pub fn state(&self, name: &Name) -> &State {
        &self.states[self.index[name]].1
    }

    fn has_word(&self, w: &Word) -> bool {
        self.has(&Name::Word(w.clone()))
    }

    /// The state reached from the prefix `name` by `letter`: the longest
    /// suffix of `name*letter` that is a state, else the start.
    fn next_from(&self, name: &Word, letter: &Word) -> Name {
        let mut next = name.mul(letter);
        while !next.is_empty() && !self.has_word(&next) {
            let n = next.len() as i64;
            next = next.subword(1, n, true).unwrap();
        }
        if next.is_empty() {
            Name::Start
        } else {
            Name::Word(next)
        }
    }
}

impl RewritingSystem {
    /// `_compute_inverse_rules(rules)`.
    fn inverse_rules(rules: &Rules) -> Rules {
        let mut inv = Rules::default();
        for (r, v) in &rules.0 {
            let (ki, vi) = (r.inverse(), v.inverse());
            if vi.lt(&ki) {
                inv.insert(ki, vi);
            } else {
                inv.insert(vi, ki);
            }
        }
        inv
    }

    /// `_add_to_automaton(rules)`; like SymPy's, it adds the inverse rules
    /// to `rules` itself.
    pub fn add_to_automaton(&mut self, rules: &mut Rules) {
        let inverse = Self::inverse_rules(rules);
        rules.update(&inverse);
        let aut = self.automaton.as_mut().unwrap();
        let mut alphabet: Vec<Word> = Vec::new();
        let mut accept: Vec<Word> = Vec::new();
        for (rule, rhs) in &rules.0 {
            let letters: Vec<Word> = rule.letters().into_iter().map(Word::from_letter).collect();
            for l in &letters {
                if !alphabet.contains(l) {
                    alphabet.push(l.clone());
                }
            }
            let mut prefix = letters.first().cloned().unwrap_or_default();
            for l in letters.iter().skip(1) {
                if !aut.has_word(&prefix) {
                    aut.add_state(Name::Word(prefix.clone()), 'a', None);
                    accept.push(prefix.clone());
                }
                prefix = prefix.mul(l);
            }
            if let Some(p) = accept.iter().position(|w| w == rule) {
                let st = aut.state_mut(&Name::Word(rule.clone()));
                st.kind = 'd';
                st.rh_rule = Some(rhs.clone());
                accept.remove(p);
            }
            if !aut.has_word(rule) {
                aut.add_state(Name::Word(rule.clone()), 'd', Some(rhs.clone()));
            }
        }
        let names: Vec<Name> = aut.states.iter().map(|s| s.0.clone()).collect();
        for name in &names {
            let kind = aut.state(name).kind;
            if kind == 's' {
                for l in &alphabet {
                    let target = if aut.has_word(l) {
                        Name::Word(l.clone())
                    } else {
                        name.clone()
                    };
                    aut.state_mut(name).transitions.insert(l.clone(), target);
                }
            } else if kind == 'a' {
                let Name::Word(w) = name else { continue };
                for l in &alphabet {
                    let next = aut.next_from(w, l);
                    aut.state_mut(name).transitions.insert(l.clone(), next);
                }
            }
        }
        if aut.alphabet.len() != alphabet.len() {
            let full = aut.alphabet.clone();
            for w in &accept {
                for l in &full {
                    let next = aut.next_from(w, l);
                    aut.state_mut(&Name::Word(w.clone()))
                        .transitions
                        .insert(l.clone(), next);
                }
            }
        }
    }

    /// `reduce_using_automaton(word)`.
    pub fn reduce_using_automaton(&mut self, word: &Word) -> Result<Word> {
        if !self.new_rules.is_empty() {
            let mut rules = std::mem::take(&mut self.new_rules);
            self.add_to_automaton(&mut rules);
        }
        let aut = self.automaton.as_ref().unwrap();
        let mut word = word.clone();
        loop {
            let mut changed = false;
            let mut current = Name::Start;
            let letters: Vec<Word> = word.letters().into_iter().map(Word::from_letter).collect();
            for (i, s) in letters.iter().enumerate() {
                let next = aut
                    .state(&current)
                    .transitions
                    .get(s)
                    .cloned()
                    .ok_or_else(|| Error::value(format!("KeyError: {s:?}")))?;
                let st = aut.state(&next);
                if st.kind == 'd' {
                    let Name::Word(nw) = &next else {
                        unreachable!()
                    };
                    let subst = st.rh_rule.clone().unwrap_or_default();
                    let i = i as i64;
                    word = word.substituted_word(i - nw.len() as i64 + 1, i + 1, &subst)?;
                    changed = true;
                    break;
                }
                current = next;
            }
            if !changed {
                return Ok(word);
            }
        }
    }
}
