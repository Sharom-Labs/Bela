//! Sets: the number sets, intervals, finite sets, ranges, the set
//! operations and `Contains` (`_print_Interval`, `_print_SetOp`,
//! `_print_set`, `_print_Range`, `_print_Reals`, ...).
use bela_sets::prelude::RangeContext as _;
#[allow(unused_imports)]
use bela_sets::prelude::*;

use crate::display::precedence::XOR;
use crate::expr::{Expr, Node, Special};
use crate::number::Number;
use crate::order::sort_key;

use super::super::{MathmlPrinter, Xml};
use super::{mi, mo, mrow};

/// `<mi mathvariant="normal">` of a number set's letter.
fn number_set(letter: &str) -> Xml {
    mi(letter).attr("mathvariant", "normal")
}

/// An element of a printed range.
enum Item {
    E(Expr),
    Int(i64),
    Dots,
}

impl MathmlPrinter<'_> {
    /// The set methods; None for another method.
    pub(super) fn p_sets(&mut self, e: &Expr, method: &str) -> Option<Xml> {
        let a = e.args();
        Some(match method {
            "Interval" => {
                let is_true = |x: &Expr| matches!(x.node(), Node::Special(Special::True));
                let right = if is_true(&a[3]) { ")" } else { "]" };
                let left = if is_true(&a[2]) { "(" } else { "[" };
                let (start, end) = (self.print(&a[0]), self.print(&a[1]));
                mrow([mo(left), start, mo(","), end, mo(right)])
            }
            "Union" => self.set_op(a, "&#x222A;"),
            "Intersection" => self.set_op(a, "&#x2229;"),
            "Complement" => self.set_op(a, "&#x2216;"),
            "SymmetricDifference" => self.set_op(a, "&#x2206;"),
            "ProductSet" => self.set_op(a, "&#x00d7;"),
            "FiniteSet" => self.print_set(a),
            "Range" => self.p_range(e),
            "Integers" => number_set("&#x2124;"),
            "Complexes" => number_set("&#x2102;"),
            "Reals" => number_set("&#x211D;"),
            "Naturals" => number_set("&#x2115;"),
            "Naturals0" => Xml::el("msub")
                .with(number_set("&#x2115;"))
                .with(self.print_int(0)),
            "EmptySet" => mo("&#x2205;"),
            "UniversalSet" => mo("&#x1D54C;"),
            "Contains" => {
                let (x, s) = (self.print(&a[0]), self.print(&a[1]));
                mrow([x, mo("&#x2208;"), s])
            }
            _ => return None,
        })
    }

    /// `_print_SetOp(expr, symbol, prec)`: the sets joined by the symbol,
    /// those that bind no tighter in parentheses.
    fn set_op(&mut self, args: &[Expr], symbol: &str) -> Xml {
        let first = self.parenthesize(&args[0], XOR, false);
        let mut row = mrow([first]);
        for a in &args[1..] {
            let y = self.parenthesize(a, XOR, false);
            row.push(mo(symbol));
            row.push(y);
        }
        row
    }

    /// `_print_set(items)`: the items sorted, in braces.
    pub(super) fn print_set(&mut self, items: &[Expr]) -> Xml {
        let mut items = items.to_vec();
        crate::order::sort_by_key(&mut items, sort_key);
        let mut brac = Xml::el("mrow").with(mo("{"));
        for (i, x) in items.iter().enumerate() {
            if i > 0 {
                brac.push(mo(","));
            }
            let p = self.print(x);
            brac.push(p);
        }
        brac.with(mo("}"))
    }

    /// `_print_Range`: the elements, or the first and last ones around
    /// `…`.
    fn p_range(&mut self, r: &Expr) -> Xml {
        let c = r.context();
        let (start, stop, step) = (&r.args()[0], &r.args()[1], &r.args()[2]);
        let inf = |x: &Expr| crate::assume::facts(x).infinite() == Some(true);
        let last = || {
            c.range_getitem(r, -1)
                .unwrap_or_else(|_| c.sub_(stop, step))
        };
        let items: Vec<Item> = if inf(start) && inf(stop) {
            let ints = if crate::assume::facts(step).positive() == Some(true) {
                [-1, 0, 1]
            } else {
                [1, 0, -1]
            };
            let mut v = vec![Item::Dots];
            v.extend(ints.iter().map(|&i| Item::Int(i)));
            v.push(Item::Dots);
            v
        } else if inf(start) {
            let l = last();
            vec![Item::Dots, Item::E(c.sub_(&l, step)), Item::E(l)]
        } else if inf(stop) {
            vec![
                Item::E(start.clone()),
                Item::E(c.add_(vec![start.clone(), step.clone()])),
                Item::Dots,
            ]
        } else {
            let size = c.range_size(r).ok();
            let n = size.as_ref().and_then(|s| s.as_number().cloned());
            match n {
                Some(n) if n.cmp_value(&Number::int(4)).is_gt() => vec![
                    Item::E(start.clone()),
                    Item::E(c.add_(vec![start.clone(), step.clone()])),
                    Item::Dots,
                    Item::E(last()),
                ],
                Some(_) => match c.range_elements(r) {
                    Ok(els) => els.into_iter().map(Item::E).collect(),
                    Err(_) => return self.p_basic(r),
                },
                None => return self.p_basic(r),
            }
        };
        let mut brac = Xml::el("mrow").with(mo("{"));
        for (i, item) in items.iter().enumerate() {
            if i > 0 {
                brac.push(mo(","));
            }
            let p = match item {
                Item::E(x) => self.print(x),
                Item::Int(n) => self.print_int(n),
                Item::Dots => mi("\u{2026}"),
            };
            brac.push(p);
        }
        brac.with(mo("}"))
    }
}
