//! Sets: the number sets, intervals, finite sets, ranges, the set
//! operations, `Contains` and `ConditionSet`.
use bela_sets::prelude::FancysetsComplexRegionContext as _;
use bela_sets::prelude::RangeContext as _;
#[allow(unused_imports)]
use bela_sets::prelude::*;

use crate::display::precedence::precedence_traditional;
use crate::expr::{Compound, Expr, Node, Special};
use crate::number::Number;
use crate::order::sort_key;

use super::LatexPrinter;

/// An element of a printed range: an expression or `\ldots`.
enum Item {
    E(Expr),
    Dots,
}

impl LatexPrinter<'_> {
    /// `_print_set(items)`: `\left\{a, b\right\}`, sorted.
    pub(super) fn print_set_items(&mut self, items: &[Expr]) -> String {
        let mut items = items.to_vec();
        crate::order::sort_by_key(&mut items, sort_key);
        let sep = format!("{} ", self.list_sep());
        let parts: Vec<String> = items.iter().map(|x| self.print(x)).collect();
        format!("\\left\\{{{}\\right\\}}", parts.join(&sep))
    }

    /// The sets, by kind; None for those SymPy prints as `_print_Basic`.
    pub(super) fn print_set(&mut self, e: &Expr, k: Compound, a: &[Expr]) -> Option<String> {
        Some(match k {
            Compound::EmptySet => r"\emptyset".into(),
            Compound::UniversalSet => r"\mathbb{U}".into(),
            Compound::Naturals => r"\mathbb{N}".into(),
            Compound::Naturals0 => r"\mathbb{N}_0".into(),
            Compound::Integers => r"\mathbb{Z}".into(),
            Compound::Rationals => r"\mathbb{Q}".into(),
            Compound::Reals => r"\mathbb{R}".into(),
            Compound::Complexes => r"\mathbb{C}".into(),
            Compound::Interval => {
                if a[0] == a[1] {
                    return Some(format!("\\left\\{{{}\\right\\}}", self.print(&a[0])));
                }
                let t = |x: &Expr| matches!(x.node(), Node::Special(Special::True));
                let left = if t(&a[2]) { "(" } else { "[" };
                let right = if t(&a[3]) { ")" } else { "]" };
                format!(
                    "\\left{left}{}, {}\\right{right}",
                    self.print(&a[0]),
                    self.print(&a[1])
                )
            }
            Compound::FiniteSet => self.print_set_items(a),
            Compound::PowerSet => format!("\\mathcal{{P}}\\left({}\\right)", self.print(&a[0])),
            Compound::Union
            | Compound::Complement
            | Compound::Intersection
            | Compound::SymmetricDifference => {
                let op = match k {
                    Compound::Union => r" \cup ",
                    Compound::Complement => r" \setminus ",
                    Compound::Intersection => r" \cap ",
                    _ => r" \triangle ",
                };
                let prec = precedence_traditional(e);
                let parts: Vec<String> = a.iter().map(|x| self.parenthesize(x, prec)).collect();
                parts.join(op)
            }
            Compound::ProductSet => {
                let prec = precedence_traditional(e);
                if !a.is_empty() && a.iter().all(|s| s == &a[0]) {
                    return Some(format!(
                        "{}^{{{}}}",
                        self.parenthesize(&a[0], prec),
                        a.len()
                    ));
                }
                let parts: Vec<String> = a.iter().map(|x| self.parenthesize(x, prec)).collect();
                parts.join(r" \times ")
            }
            Compound::Contains => format!("{} \\in {}", self.print(&a[0]), self.print(&a[1])),
            Compound::ConditionSet => {
                let vars = self.print(&a[0]);
                let cond = self.print(&a[1]);
                if matches!(a[2].node(), Node::Compound(Compound::UniversalSet, _)) {
                    format!("\\left\\{{{vars}\\; \\middle|\\; {cond} \\right\\}}")
                } else {
                    let base = self.print(&a[2]);
                    format!(
                        "\\left\\{{{vars}\\; \\middle|\\; {vars} \\in {base} \\wedge {cond} \\right\\}}"
                    )
                }
            }
            Compound::Range => self.print_range(e, a),
            Compound::ImageSet => {
                // `_print_ImageSet`
                let c = e.context();
                let (sig, expr) = c.lambda_parts(&a[0]).ok()?;
                let xinys: Vec<String> = sig
                    .args()
                    .iter()
                    .zip(&a[1..])
                    .map(|(x, y)| format!("{} \\in {}", self.print(x), self.print(y)))
                    .collect();
                format!(
                    "\\left\\{{{}\\; \\middle|\\; {}\\right\\}}",
                    self.print(&expr),
                    xinys.join(", ")
                )
            }
            Compound::CartesianComplexRegion | Compound::PolarComplexRegion => {
                // `_print_ComplexRegion`
                let c = e.context();
                let vars: Vec<String> = c
                    .complex_region_variables(e)
                    .ok()?
                    .iter()
                    .map(|v| self.print(v))
                    .collect();
                let expr = c.complex_region_expr(e).ok()?;
                format!(
                    "\\left\\{{{}\\; \\middle|\\; {} \\in {} \\right\\}}",
                    self.print(&expr),
                    vars.join(", "),
                    self.print(&a[0])
                )
            }
            _ => return None,
        })
    }

    /// `_print_Range`: the first and last elements around `\ldots`, or
    /// `\text{Range}(...)` for a range that can't be listed.
    fn print_range(&mut self, r: &Expr, a: &[Expr]) -> String {
        let c = r.context();
        let inf = |x: &Expr| crate::assume::facts(x).infinite() == Some(true);
        let (start, stop, step) = (&a[0], &a[1], &a[2]);
        let items: Option<Vec<Item>> = if inf(start) && inf(stop) {
            let ints = if crate::assume::facts(step).positive() == Some(true) {
                [-1, 0, 1]
            } else {
                [1, 0, -1]
            };
            let mut v = vec![Item::Dots];
            v.extend(ints.iter().map(|&i| Item::E(c.int(i))));
            v.push(Item::Dots);
            Some(v)
        } else if inf(start) {
            let last = c.sub_(stop, step);
            Some(vec![
                Item::Dots,
                Item::E(c.sub_(&last, step)),
                Item::E(last),
            ])
        } else if inf(stop) {
            Some(vec![
                Item::E(start.clone()),
                Item::E(c.add_(vec![start.clone(), step.clone()])),
                Item::Dots,
            ])
        } else {
            self.finite_range(r)
        };
        let Some(items) = items else {
            return self.symbolic_range(a);
        };
        let parts: Vec<String> = items
            .iter()
            .map(|i| match i {
                Item::E(x) => self.print(x),
                Item::Dots => r"\ldots".into(),
            })
            .collect();
        format!("\\left\\{{{}\\right\\}}", parts.join(", "))
    }

    /// The listed elements of a range with finite ends, if it can be
    /// listed.
    fn finite_range(&mut self, r: &Expr) -> Option<Vec<Item>> {
        let c = r.context();
        let n = c.range_size(r).ok()?;
        let size = n.as_number()?;
        if size.cmp_value(&Number::int(4)).is_lt() {
            let els = c.range_elements(r).ok()?;
            return Some(els.into_iter().map(Item::E).collect());
        }
        let els_head = |k: i64| c.range_getitem(r, k).ok();
        Some(vec![
            Item::E(els_head(0)?),
            Item::E(els_head(1)?),
            Item::Dots,
            Item::E(els_head(-1)?),
        ])
    }

    /// `_print_symbolic_range`.
    fn symbolic_range(&mut self, a: &[Expr]) -> String {
        let all = |p: &mut Self, xs: &[Expr]| -> String {
            xs.iter().map(|x| p.print(x)).collect::<Vec<_>>().join(", ")
        };
        let cont = match (a[0].is_zero(), a[2].is_one()) {
            (true, true) => self.print(&a[1]),
            (false, true) => all(self, &a[..2]),
            _ => all(self, a),
        };
        format!("\\text{{Range}}\\left({cont}\\right)")
    }
}
