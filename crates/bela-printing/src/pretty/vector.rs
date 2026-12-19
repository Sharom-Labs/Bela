//! The classes of `sympy.vector`: base scalars, vectors and dyadics
//! (`_print_BasisDependent`) and the vector operators (`_print_Cross`,
//! `_print_Dot`, `_print_Curl`, ...).
#[allow(unused_imports)]
use bela_vector::prelude::*;

use crate::expr::{Compound, Expr};
use crate::number::Number;
use crate::vector_class::{is_vector, is_zero_of};
use bela_vector::print::pretty_form;

use super::stringpict::Pict;
use super::{PrettyError, PrettyPrinter};

/// `(` and `)` around `p`, then the operator symbols to its left.
fn apply_op(p: Pict, ops: &[Pict]) -> Pict {
    let p = Pict::laid_atom(p.left1("("));
    let mut p = Pict::laid_atom(p.right1(")"));
    for o in ops {
        p = Pict::laid_atom(p.left1(o));
    }
    p
}

/// `x == 1` for a measure number (a float equal to 1 too).
/// SymPy's `v == 1` / `v == -1`: true for the Integer only, since
/// `Float(1.0) == 1` is False (SymPy >= 1.13).
fn equals(x: &Expr, v: i64) -> bool {
    x.as_number().is_some_and(|n| *n == Number::int(v))
}

/// `s[a..b]` by characters (Python slicing within bounds).
fn chars(s: &str) -> Vec<char> {
    s.chars().collect()
}

/// The newline fix of `_print_BasisDependent`: in a component drawn on
/// several lines, the base vector moves after the closing bracket.
fn place_vector(part: &str, vect: &str) -> (String, bool) {
    let temp = part.replace(vect, "");
    let c: Vec<char> = chars(&temp);
    let ext = '\u{239f}';
    let hook = '\u{23a0}';
    if c.contains(&ext) {
        for i in 0..c.len() {
            if c[i] == ext && c.get(i + 1) == Some(&'\n') {
                let head: String = c[..i].iter().collect();
                let tail: String = c[i + 1..].iter().collect();
                return (format!("{head}{ext} {vect}{tail}"), true);
            }
        }
        return (temp, true);
    }
    if let Some(i) = c.iter().rposition(|&x| x == hook) {
        let head: String = c[..i].iter().collect();
        let tail: String = c[i + 1..].iter().collect();
        return (format!("{head}{hook} {vect}{tail}"), true);
    }
    (temp, false)
}

impl PrettyPrinter<'_> {
    /// The vector classes; None for one drawn as `str`.
    pub(super) fn print_vector(&mut self, e: &Expr, k: Compound, a: &[Expr]) -> Option<Pict> {
        use Compound::*;
        let u = self.unicode;
        let nabla = || Pict::atom("\u{2207}");
        Some(match k {
            BaseScalar => Pict::atom(&pretty_form(e)?),
            Cross | Dot => {
                let op = Pict::atom(if k == Cross { "\u{d7}" } else { "\u{22c5}" });
                let p2 = self.print(&a[1]);
                let p = Pict::laid_atom(p2.left1("("));
                let p = Pict::laid_atom(p.right1(")"));
                let p = Pict::laid_atom(p.left1(&op));
                let p = Pict::laid_atom(p.left1(")"));
                let p1 = self.print(&a[0]);
                let p = Pict::laid_atom(p.left1(&p1));
                Pict::laid_atom(p.left1("("))
            }
            Curl => {
                let p = self.print(&a[0]);
                apply_op(p, &[Pict::atom("\u{d7}"), nabla()])
            }
            Divergence => {
                let p = self.print(&a[0]);
                apply_op(p, &[Pict::atom("\u{22c5}"), nabla()])
            }
            Gradient => {
                let p = self.print(&a[0]);
                apply_op(p, &[nabla()])
            }
            Laplacian => {
                let p = self.print(&a[0]);
                apply_op(p, &[Pict::atom("\u{2206}")])
            }
            BaseVector | VectorAdd | VectorMul | VectorZero | BaseDyadic | DyadicAdd
            | DyadicMul | DyadicZero => {
                if !u {
                    self.fail(PrettyError::NotImplemented(
                        "ASCII pretty printing of BasisDependent is not implemented".into(),
                    ));
                    return Some(Pict::atom(""));
                }
                self.basis_dependent(e)?
            }
            _ => return None,
        })
    }

    /// `_print_BasisDependent`: the components, `(coefficient) basis`,
    /// joined by `+` (with SymPy's handling of tall coefficients).
    fn basis_dependent(&mut self, e: &Expr) -> Option<Pict> {
        if is_zero_of(e) {
            return Some(Pict::atom(&pretty_form(e)?));
        }
        let c = e.context();
        let systems: Vec<Expr> = if is_vector(e) {
            c.separate(e).ok()?.into_iter().map(|(_, v)| v).collect()
        } else {
            vec![e.clone()]
        };
        let mut o1: Vec<String> = Vec::new();
        let mut vectstrs: Vec<String> = Vec::new();
        for vect in systems {
            let mut items: Vec<(String, Expr, Expr)> = c
                .components(&vect)
                .ok()?
                .into_iter()
                .map(|(k, v)| (crate::display::to_str(&k), k, v))
                .collect();
            items.sort_by(|x, y| x.0.cmp(&y.0));
            for (_, k, v) in items {
                let form = pretty_form(&k)?;
                if equals(&v, 1) {
                    o1.push(form.clone());
                } else if equals(&v, -1) {
                    o1.push(format!("(-1) {form}"));
                } else {
                    let arg = self.print(&v).parens().0;
                    o1.push(format!("{arg} {form}"));
                }
                vectstrs.push(form);
            }
        }
        if o1.is_empty() {
            return None;
        }
        if let Some(rest) = o1[0].strip_prefix(" + ") {
            o1[0] = rest.to_string();
        } else if let Some(rest) = o1[0].strip_prefix(' ') {
            o1[0] = rest.to_string();
        }
        let mut flag = vec![0usize; o1.len()];
        for (i, part) in o1.iter_mut().enumerate() {
            if part.contains('\n') {
                let (s, f) = place_vector(part, &vectstrs[i]);
                *part = s;
                if f {
                    flag[i] = 1;
                }
            }
        }
        let mut parts: Vec<Vec<String>> = o1
            .iter()
            .map(|x| x.split('\n').map(String::from).collect())
            .collect();
        let n_newlines = parts.iter().map(Vec::len).max().unwrap_or(0);
        if flag.contains(&1) {
            for (i, p) in parts.iter_mut().enumerate() {
                if p.len() == 1 {
                    let w = p[0].chars().count();
                    p.insert(0, " ".repeat(w));
                    flag[i] = 1;
                }
            }
        }
        let len = |s: &str| s.chars().count() as i64;
        let sp = |n: i64| " ".repeat(n.max(0) as usize);
        let mut lengths: Vec<i64> = Vec::new();
        let mut strs: Vec<String> = vec![String::new()];
        for (i, p) in parts.iter().enumerate() {
            lengths.push(len(&p[flag[i]]));
            let last = *lengths.last().unwrap_or(&0);
            let before: i64 = lengths[..lengths.len() - 1].iter().sum();
            let lead = before + 3 * (lengths.len() as i64 - 1);
            for j in 0..n_newlines {
                if j >= strs.len() {
                    strs.push(sp(lead));
                }
                if j < p.len() {
                    if j == flag[i] {
                        strs[flag[i]] += &format!("{} + ", p[flag[i]]);
                    } else {
                        strs[j] += &format!("{}{}", p[j], sp(last - len(&p[j]) + 3));
                    }
                } else {
                    strs[j] += &sp(last + 3);
                }
            }
        }
        let lines: Vec<String> = strs
            .iter()
            .map(|s| {
                let c = chars(s);
                c[..c.len().saturating_sub(3)].iter().collect()
            })
            .collect();
        Some(Pict::atom(&lines.join("\n")))
    }
}
