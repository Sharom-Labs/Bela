//! Relationals, logic and `Piecewise` (`_print_Relational`, `_print_Not`,
//! `_print_And`, ..., `_print_Piecewise`, `_print_ITE`).

use crate::expr::{Compound, Expr, Node, Special};
use crate::latex::kinds::is_boolean;
use crate::order::sort_key;

use super::PrettyPrinter;
use super::stringpict::binding::OPEN;
use super::stringpict::{Part, Pict, next};
use super::symbology::{atom, xs};

/// Whether `e` is drawn in brackets as an operand of a logic function (a
/// Boolean other than a negation).
fn bracketed(e: &Expr) -> bool {
    is_boolean(e) && !matches!(e.node(), Node::Compound(Compound::Not, _))
}

impl PrettyPrinter<'_> {
    /// `_print_Relational`: `lhs op rhs`, open.
    pub(super) fn print_relational(&mut self, k: Compound, a: &[Expr]) -> Pict {
        let op = Pict::atom(&format!(" {} ", xs(k.rel_op().unwrap_or("=="))));
        let (l, r) = (self.print(&a[0]), self.print(&a[1]));
        Pict::laid_form(
            next(&[Part::Pict(&l), Part::Pict(&op), Part::Pict(&r)]),
            OPEN,
        )
    }

    /// `__print_Boolean(e, char, sort)`: the arguments joined by `char`.
    fn boolean(&mut self, a: &[Expr], ch: &str, sort: bool) -> Pict {
        let mut args = a.to_vec();
        if sort {
            crate::order::sort_by_key(&mut args, sort_key);
        }
        let mut p = self.print(&args[0]);
        if bracketed(&args[0]) {
            p = Pict::laid_atom(p.parens());
        }
        let sep = format!(" {ch} ");
        for arg in &args[1..] {
            let mut q = self.print(arg);
            if bracketed(arg) {
                q = Pict::laid_atom(q.parens());
            }
            p = Pict::laid_atom(p.right1(sep.as_str()));
            p = Pict::laid_atom(p.right1(&q));
        }
        p
    }

    /// A logic function in ASCII: `_print_Function(e, sort=sort)`.
    fn logic_function(&mut self, k: Compound, a: &[Expr], sort: bool) -> Pict {
        let mut args = a.to_vec();
        if sort {
            crate::order::sort_by_key(&mut args, sort_key);
        }
        let func = self.print_symbol_named(k.name());
        let s = self.seq_exprs(&args, None, None);
        super::functions::applied(func, Pict::laid_atom(s.parens()))
    }

    /// The logic functions, `altchar` replacing the symbol of `Implies`
    /// and `Equivalent`; None for another kind.
    pub(super) fn print_logic(&mut self, k: Compound, a: &[Expr], altchar: Option<&str>) -> Pict {
        let u = self.unicode;
        match k {
            Compound::Not if u => {
                let arg = &a[0];
                let p = self.print(arg);
                match arg.node() {
                    Node::Compound(Compound::Equivalent, b) => {
                        return self.print_logic(Compound::Equivalent, b, Some(&atom("NotEquiv")));
                    }
                    Node::Compound(Compound::Implies, b) => {
                        return self.print_logic(Compound::Implies, b, Some(&atom("NotArrow")));
                    }
                    _ => {}
                }
                let p = if bracketed(arg) {
                    Pict::laid_atom(p.parens())
                } else {
                    p
                };
                Pict::laid_atom(p.left1(atom("Not").as_str()))
            }
            Compound::And | Compound::Or | Compound::Xor | Compound::Nand | Compound::Nor if u => {
                self.boolean(a, &atom(k.name()), true)
            }
            Compound::Implies if u => {
                let ch = altchar.map_or_else(|| atom("Arrow"), String::from);
                self.boolean(a, &ch, false)
            }
            Compound::Equivalent if u => {
                let ch = altchar.map_or_else(|| atom("Equiv"), String::from);
                self.boolean(a, &ch, true)
            }
            Compound::Not | Compound::Implies => self.logic_function(k, a, false),
            _ => self.logic_function(k, a, true),
        }
    }

    /// `_print_ITE`: as the `Piecewise` it rewrites to.
    pub(super) fn print_ite(&mut self, e: &Expr) -> Pict {
        let c = e.context();
        match c.rewrite(e, crate::rewrite::Target::Piecewise) {
            Ok(p) if p != *e => self.print(&p),
            Ok(_) => self.empty(e),
            Err(err) => {
                self.fail(super::PrettyError::Evaluation(err));
                self.empty(e)
            }
        }
    }

    /// `_print_Piecewise`: the pieces and their conditions in a table, with
    /// a brace on the left.
    pub(super) fn print_piecewise(&mut self, pairs: &[Expr]) -> Pict {
        if self.native
            && let [only] = pairs
            && let [body, guard] = only.args()
            && !matches!(guard.node(), Node::Special(Special::True))
        {
            let body = self.print(body);
            let guard = Pict::laid_atom(self.print(guard).parens());
            let body = Pict::laid_atom(body.right1("  "));
            return Pict::laid_atom(body.right1(&guard));
        }
        let mut cells: Vec<[Pict; 2]> = Vec::with_capacity(pairs.len());
        for ec in pairs {
            let (e, cond) = (&ec.args()[0], &ec.args()[1]);
            let p = self.print(e);
            let q = if matches!(cond.node(), Node::Special(Special::True)) {
                Pict::atom("otherwise")
            } else {
                let pc = self.print(cond);
                Pict::laid_atom(Pict::atom("for ").right1(&pc))
            };
            cells.push([p, q]);
        }
        let maxw: Vec<i64> = (0..2)
            .map(|j| cells.iter().map(|r| r[j].width()).max().unwrap_or(0))
            .collect();
        let mut d: Option<Pict> = None;
        for row in cells {
            let mut drow: Option<Pict> = None;
            for (j, p) in row.into_iter().enumerate() {
                let delta = maxw[j] - p.width();
                let (l, r) = (delta / 2, delta - delta / 2);
                let p = Pict::laid_atom(p.right1(" ".repeat(r.max(0) as usize).as_str()));
                let p = Pict::laid_atom(p.left1(" ".repeat(l.max(0) as usize).as_str()));
                drow = Some(match drow {
                    None => p,
                    Some(dr) => {
                        let dr = Pict::laid_atom(dr.right1("  "));
                        Pict::laid_atom(dr.right1(&p))
                    }
                });
            }
            let drow = drow.unwrap_or_else(|| Pict::atom(""));
            d = Some(match d {
                None => drow,
                Some(dd) => {
                    let dd = Pict::laid_atom(dd.below1(" "));
                    Pict::laid_atom(dd.below1(&drow))
                }
            });
        }
        let d = d.unwrap_or_else(|| Pict::atom(""));
        let mut d = Pict::laid_atom(
            d.parens_with(Some("{"), Some(""), false)
                .unwrap_or_else(|| (d.joined(), d.baseline)),
        );
        d.baseline = d.height() / 2;
        d.binding = Some(OPEN);
        d
    }
}
