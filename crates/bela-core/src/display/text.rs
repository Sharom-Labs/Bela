//! `str(e)` of an expression with many shared parts, without writing it out.
//!
//! The text of such an expression can be longer than any memory although the
//! expression has a few hundred nodes. A [`Text`] keeps the long text of a
//! subexpression once and refers to it, which is enough to compare two texts,
//! as the order of polynomial generators does.

use super::str::StrPrinter;
use super::{StrSettings, to_str};
use crate::expr::{Expr, Node};
use std::cmp::Ordering;
use std::collections::HashMap;
use std::sync::Arc;

/// Subexpressions with a longer text (in bytes) are kept apart.
const LONG: usize = 1024;

/// Encloses the number of a kept text in a printed one. No character.
const MARK: char = '\u{10FFFF}';

/// A printed text.
#[derive(Clone, Debug, Default)]
pub struct Text(Vec<Part>);

#[derive(Clone, Debug)]
enum Part {
    Plain(String),
    /// Never empty.
    Shared(Arc<Text>),
}

/// The long texts of a printer's run.
#[derive(Default)]
pub(super) struct LongTexts {
    texts: Vec<Arc<Text>>,
    /// By node, print level, and indent level.
    known: HashMap<(usize, i64, i64), (Expr, String), crate::hash::MixBuildHasher>,
    /// Whether the length of a text was asked for.
    pub(super) measured: bool,
}

impl LongTexts {
    fn parse(&self, s: &str) -> Text {
        let parts = s.split(MARK).enumerate().filter(|(_, p)| !p.is_empty());
        Text(
            parts
                .map(|(i, p)| match i % 2 {
                    0 => Part::Plain(p.to_string()),
                    _ => Part::Shared(self.texts[p.parse::<usize>().expect("a number")].clone()),
                })
                .collect(),
        )
    }
}

impl StrPrinter<'_> {
    /// `print_inner(e)`, with a short form in place of a long text. It
    /// begins with the same character: a sum looks for the minus sign.
    pub(super) fn print_apart(&mut self, e: &Expr) -> String {
        if e.args().is_empty() {
            return self.print_inner(e);
        }
        let key = (e.id(), self.level.min(2), self.indent_level);
        if let Some((_, s)) = self.long_texts.as_ref().and_then(|l| l.known.get(&key)) {
            return s.clone();
        }
        let s = self.print_inner(e);
        let Some(texts) = self.long_texts.as_mut().filter(|_| s.len() > LONG) else {
            return s;
        };
        let first = s.chars().next().expect("a long text");
        let rest = texts.parse(&s[first.len_utf8()..]);
        let short = format!("{first}{MARK}{}{MARK}", texts.texts.len());
        texts.texts.push(Arc::new(rest));
        texts.known.insert(key, (e.clone(), short.clone()));
        short
    }
}

/// Whether a name in `e` could be taken for a kept text.
fn has_mark(e: &Expr) -> bool {
    crate::traverse::has_where(e, |n| match n.node() {
        Node::Symbol(s) => s.name().contains(MARK),
        Node::Apply(h, _) => h.name().contains(MARK),
        Node::Str(s) => s.contains(MARK),
        Node::Opaque(..) => true,
        _ => false,
    })
}

/// `str(e)`.
pub fn to_text(e: &Expr) -> Text {
    if has_mark(e) {
        return Text(vec![Part::Plain(to_str(e))]);
    }
    let mut p = StrPrinter::new(StrSettings::default());
    p.long_texts = Some(LongTexts::default());
    let s = p.print_at(e, 0, false);
    let texts = p.long_texts.take().expect("the kept texts");
    if texts.texts.is_empty() {
        return Text(vec![Part::Plain(s)]);
    }
    if texts.measured {
        return Text(vec![Part::Plain(to_str(e))]);
    }
    texts.parse(&s)
}

/// The error of `str(e)`, if printing fails.
pub fn check_str(e: &Expr) -> crate::Result<()> {
    if has_mark(e) {
        return super::to_str_checked(e).map(|_| ());
    }
    let mut p = StrPrinter::new(StrSettings::default());
    p.long_texts = Some(LongTexts::default());
    p.print_checked_at(e, 0, false).map(|_| ())
}

impl Text {
    /// The text, if nothing of it is kept apart.
    pub fn as_plain(&self) -> Option<&str> {
        match self.0.as_slice() {
            [] => Some(""),
            [Part::Plain(s)] => Some(s),
            _ => None,
        }
    }

    fn has_line_break(&self, known: &mut HashMap<*const Text, bool>) -> bool {
        self.0.iter().any(|p| match p {
            Part::Plain(s) => s.contains('\n'),
            Part::Shared(t) => {
                if let Some(&found) = known.get(&Arc::as_ptr(t)) {
                    return found;
                }
                let found = t.has_line_break(known);
                known.insert(Arc::as_ptr(t), found);
                found
            }
        })
    }

    /// The text up to its first line break.
    pub fn first_line(self) -> Text {
        let mut known = HashMap::new();
        if !self.has_line_break(&mut known) {
            return self;
        }
        let mut out = vec![];
        let mut rest: Vec<Part> = self.0.into_iter().rev().collect();
        while let Some(part) = rest.pop() {
            match part {
                Part::Plain(mut s) => {
                    if let Some(i) = s.find('\n') {
                        s.truncate(i);
                        out.push(Part::Plain(s));
                        break;
                    }
                    out.push(Part::Plain(s));
                }
                Part::Shared(t) if t.has_line_break(&mut known) => {
                    rest.extend(t.0.iter().rev().cloned());
                }
                shared => out.push(shared),
            }
        }
        Text(out)
    }

    /// Take the ASCII digits off the end.
    pub fn split_digits(&mut self) -> String {
        let mut digits = String::new();
        while let Some(part) = self.0.pop() {
            match part {
                Part::Plain(mut s) => {
                    let kept = s.trim_end_matches(|c: char| c.is_ascii_digit()).len();
                    digits.insert_str(0, &s[kept..]);
                    s.truncate(kept);
                    if !s.is_empty() {
                        self.0.push(Part::Plain(s));
                        break;
                    }
                }
                Part::Shared(t) => {
                    // A text that doesn't end with a digit stays whole.
                    if !t.ends_with_digit() {
                        self.0.push(Part::Shared(t));
                        break;
                    }
                    self.0.extend(t.0.iter().cloned());
                }
            }
        }
        digits
    }

    fn ends_with_digit(&self) -> bool {
        match self.0.last() {
            Some(Part::Plain(s)) => s.ends_with(|c: char| c.is_ascii_digit()),
            Some(Part::Shared(t)) => t.ends_with_digit(),
            None => false,
        }
    }
}

/// The rest of a text that is being compared.
struct Rest<'a> {
    /// The bytes before the parts in `open`.
    bytes: &'a [u8],
    /// Innermost last.
    open: Vec<std::slice::Iter<'a, Part>>,
}

impl<'a> Rest<'a> {
    fn new(t: &'a Text) -> Self {
        Rest {
            bytes: &[],
            open: vec![t.0.iter()],
        }
    }

    /// Move on to the next part, which is returned if it is a shared one,
    /// where `bytes` is empty.
    fn next_part(&mut self) -> Option<&'a Arc<Text>> {
        while self.bytes.is_empty() {
            match self.open.last_mut()?.next() {
                Some(Part::Plain(s)) => self.bytes = s.as_bytes(),
                Some(Part::Shared(t)) => return Some(t),
                None => {
                    self.open.pop();
                }
            }
        }
        None
    }
}

/// Whether two texts consist of the same parts, by pairs already compared.
fn same_parts(
    a: &Arc<Text>,
    b: &Arc<Text>,
    known: &mut HashMap<(*const Text, *const Text), bool>,
) -> bool {
    if Arc::ptr_eq(a, b) {
        return true;
    }
    let key = (Arc::as_ptr(a), Arc::as_ptr(b));
    if let Some(&same) = known.get(&key) {
        return same;
    }
    let same = a.0.len() == b.0.len()
        && a.0.iter().zip(&b.0).all(|parts| match parts {
            (Part::Plain(s), Part::Plain(t)) => s == t,
            (Part::Shared(s), Part::Shared(t)) => same_parts(s, t, known),
            _ => false,
        });
    known.insert(key, same);
    same
}

impl Ord for Text {
    fn cmp(&self, other: &Self) -> Ordering {
        if let (Some(a), Some(b)) = (self.as_plain(), other.as_plain()) {
            return a.cmp(b);
        }
        let mut known = HashMap::new();
        let (mut a, mut b) = (Rest::new(self), Rest::new(other));
        loop {
            let (s, t) = (a.next_part(), b.next_part());
            if let (Some(s), Some(t)) = (s, t)
                && same_parts(s, t, &mut known)
            {
                continue;
            }
            if s.is_some() || t.is_some() {
                a.open.extend(s.map(|s| s.0.iter()));
                b.open.extend(t.map(|t| t.0.iter()));
                continue;
            }
            let n = a.bytes.len().min(b.bytes.len());
            if n == 0 {
                return a.bytes.len().cmp(&b.bytes.len());
            }
            match a.bytes[..n].cmp(&b.bytes[..n]) {
                Ordering::Equal => {}
                order => return order,
            }
            (a.bytes, b.bytes) = (&a.bytes[n..], &b.bytes[n..]);
        }
    }
}

impl PartialOrd for Text {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl PartialEq for Text {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for Text {}

#[cfg(test)]
#[path = "text_tests.rs"]
mod tests;
