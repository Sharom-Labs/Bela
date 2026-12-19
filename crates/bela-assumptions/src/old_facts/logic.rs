//! The formulas of `sympy.core.logic` (`Logic`, `And`, `Or`, `Not`): the
//! lightweight propositional language of the assumption rules, over fact
//! names rather than expressions.
//!
//! Ported from SymPy 1.14, Copyright (c) SymPy Development Team,
//! BSD-3-Clause.

use std::fmt;

use crate::Error;

/// A formula of `sympy.core.logic`, kept canonical as SymPy's constructors
/// keep it: `And`/`Or` are flattened, deduplicated and never hold a
/// constant, a single argument, or both `x` and `Not(x)`; `Not` only wraps
/// an atom (De Morgan pushes it inwards).
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Logic {
    /// Python's `True` / `False`.
    Bool(bool),
    /// A fact name (a `str` in SymPy).
    Atom(String),
    /// `Not(name)`.
    Not(String),
    /// `And(...)`, its arguments sorted.
    And(Vec<Logic>),
    /// `Or(...)`, its arguments sorted.
    Or(Vec<Logic>),
}

impl fmt::Display for Logic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let join = |f: &mut fmt::Formatter<'_>, name: &str, args: &[Logic]| {
            write!(f, "{name}(")?;
            for (i, a) in args.iter().enumerate() {
                if i > 0 {
                    write!(f, ", ")?;
                }
                write!(f, "{a}")?;
            }
            write!(f, ")")
        };
        match self {
            Logic::Bool(b) => write!(f, "{}", if *b { "True" } else { "False" }),
            Logic::Atom(s) => write!(f, "{s}"),
            Logic::Not(s) => write!(f, "Not({s})"),
            Logic::And(args) => join(f, "And", args),
            Logic::Or(args) => join(f, "Or", args),
        }
    }
}

/// Sort as SymPy's prover does (`sorted(args, key=str)`), ties broken
/// structurally so the order is total.
pub(crate) fn sort_by_str(args: &mut [Logic]) {
    args.sort_by_cached_key(|a| (a.to_string(), a.clone()));
}

impl Logic {
    /// An atom.
    pub fn atom(name: impl Into<String>) -> Logic {
        Logic::Atom(name.into())
    }

    /// `Not(self)`.
    pub fn not(&self) -> Logic {
        match self {
            Logic::Bool(b) => Logic::Bool(!b),
            Logic::Atom(s) => Logic::Not(s.clone()),
            Logic::Not(s) => Logic::Atom(s.clone()),
            // !(a & b & ...) == !a | !b | ...
            Logic::And(args) => Logic::or(args.iter().map(Logic::not).collect()),
            // !(a | b | ...) == !a & !b & ...
            Logic::Or(args) => Logic::and(args.iter().map(Logic::not).collect()),
        }
    }

    /// `And(*args)`.
    pub fn and(args: Vec<Logic>) -> Logic {
        Logic::junction(true, args)
    }

    /// `Or(*args)`.
    pub fn or(args: Vec<Logic>) -> Logic {
        Logic::junction(false, args)
    }

    /// `AndOr_Base.__new__`: `op_x_notx` is false for And, true for Or.
    fn junction(is_and: bool, args: Vec<Logic>) -> Logic {
        let op_x_notx = !is_and;
        let mut queue = std::collections::VecDeque::new();
        for a in args {
            match a {
                Logic::Bool(b) if b == op_x_notx => return Logic::Bool(b),
                Logic::Bool(_) => continue,
                a => queue.push_back(a),
            }
        }
        // Flatten nested Ands into an And (Ors into an Or).
        let mut unique: Vec<Logic> = Vec::new();
        while let Some(a) = queue.pop_front() {
            match a {
                Logic::And(inner) if is_and => queue.extend(inner),
                Logic::Or(inner) if !is_and => queue.extend(inner),
                a => {
                    if !unique.contains(&a) {
                        unique.push(a);
                    }
                }
            }
        }
        if unique.iter().any(|a| unique.contains(&a.not())) {
            return Logic::Bool(op_x_notx);
        }
        match unique.len() {
            0 => Logic::Bool(!op_x_notx),
            1 => unique.pop().unwrap(),
            _ => {
                sort_by_str(&mut unique);
                if is_and {
                    Logic::And(unique)
                } else {
                    Logic::Or(unique)
                }
            }
        }
    }

    /// The arguments of an And or Or.
    pub fn args(&self) -> &[Logic] {
        match self {
            Logic::And(a) | Logic::Or(a) => a,
            _ => &[],
        }
    }

    /// `(name, value)` of a literal (SymPy's `_as_pair`).
    pub fn as_pair(&self) -> Option<(String, bool)> {
        match self {
            Logic::Atom(s) => Some((s.clone(), true)),
            Logic::Not(s) => Some((s.clone(), false)),
            _ => None,
        }
    }

    /// The literal of `(name, value)`.
    pub fn from_pair(name: &str, value: bool) -> Logic {
        if value {
            Logic::Atom(name.to_string())
        } else {
            Logic::Not(name.to_string())
        }
    }

    /// `Logic.fromstring`: a formula from text with spaces around `&` and
    /// `|` and none after `!`, read left to right (`!a & b | c` is
    /// `Or(And(Not(a), b), c)`).
    pub fn fromstring(text: &str) -> crate::Result<Logic> {
        let mut lexpr: Option<Logic> = None;
        let mut schedop: Option<&str> = None;
        for term in text.split_whitespace() {
            // `term in '&|'`
            if "&|".contains(term) {
                if let Some(op) = schedop {
                    return Err(Error::InvalidArgument(format!(
                        "double op forbidden: \"{term} {op}\""
                    )));
                }
                if lexpr.is_none() {
                    return Err(Error::InvalidArgument(format!(
                        "{term} cannot be in the beginning of expression"
                    )));
                }
                schedop = Some(term);
                continue;
            }
            if term.contains('&') || term.contains('|') {
                return Err(Error::InvalidArgument(
                    "& and | must have space around them".into(),
                ));
            }
            let t = match term.strip_prefix('!') {
                Some("") => {
                    return Err(Error::InvalidArgument(
                        "do not include space after \"!\"".into(),
                    ));
                }
                Some(rest) => Logic::Not(rest.to_string()),
                None => Logic::Atom(term.to_string()),
            };
            if let Some(op) = schedop.take() {
                let l = lexpr.take().unwrap();
                lexpr = Some(match op {
                    "&" => Logic::and(vec![l, t]),
                    "|" => Logic::or(vec![l, t]),
                    _ => return Err(Error::Key(format!("'{op}'"))),
                });
                continue;
            }
            if let Some(l) = &lexpr {
                return Err(Error::InvalidArgument(format!(
                    "missing op between \"{l}\" and \"{t}\""
                )));
            }
            lexpr = Some(t);
        }
        if schedop.is_some() {
            return Err(Error::InvalidArgument(format!(
                "premature end-of-expression in \"{text}\""
            )));
        }
        lexpr.ok_or_else(|| Error::InvalidArgument(format!("\"{text}\" is empty")))
    }
}

#[cfg(test)]
#[path = "logic/tests.rs"]
mod tests;
