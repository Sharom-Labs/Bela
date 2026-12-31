//! Tuples, dicts and grids: matrices, and the tables of other printers
//! (`_print_tuple`, `_print_dict`, `_print_matrix_contents`,
//! `_print_MatrixBase`).

use crate::expr::Expr;

use super::stringpict::{Part, Pict, next};
use super::symbology::center_pad;
use super::{Obj, PrettyPrinter};

/// `_print_matrix_contents`: the cells in rows and columns, each cell
/// centered in its column (the extra space after), two spaces between
/// columns and an empty line between rows.
pub fn matrix_contents(cells: &[Vec<Pict>]) -> Pict {
    let cols = cells.first().map_or(0, Vec::len);
    let maxw: Vec<i64> = (0..cols)
        .map(|j| cells.iter().map(|r| r[j].width()).max().unwrap_or(0))
        .collect();
    let mut d: Option<Pict> = None;
    for row in cells {
        let mut drow: Option<Pict> = None;
        for (j, s) in row.iter().enumerate() {
            let (l, r) = center_pad(s.width() as usize, maxw[j] as usize).unwrap_or((0, 0));
            let s = Pict::laid_atom(s.right1(" ".repeat(r).as_str()));
            let s = Pict::laid_atom(s.left1(" ".repeat(l).as_str()));
            drow = Some(match drow {
                None => s,
                Some(dr) => {
                    let dr = Pict::laid_atom(dr.right1("  "));
                    Pict::laid_atom(dr.right1(&s))
                }
            });
        }
        let Some(drow) = drow else { continue };
        d = Some(match d {
            None => drow,
            Some(dd) => {
                let dd = Pict::laid_atom(dd.below1(" "));
                Pict::laid_atom(dd.below1(&drow))
            }
        });
    }
    d.unwrap_or_else(|| Pict::atom(""))
}

/// `_print_MatrixBase(e, lparens, rparens)`: the grid, centered on its
/// middle line, between brackets.
pub fn matrix_form(cells: &[Vec<Pict>], left: &str, right: &str) -> Pict {
    let mut d = matrix_contents(cells);
    d.baseline = d.height() / 2;
    Pict::laid_atom(
        d.parens_with(Some(left), Some(right), false)
            .unwrap_or_else(|| d.parens()),
    )
}

impl PrettyPrinter<'_> {
    /// `_print_dict` of `(key, value)` pairs in order: `{k: v, ...}`.
    pub fn print_dict_items(&mut self, pairs: &[(Obj, Obj)]) -> Pict {
        let mut items = Vec::with_capacity(pairs.len());
        for (k, v) in pairs {
            let (kp, vp) = (self.print_obj(k), self.print_obj(v));
            items.push(Obj::Pict(Pict::laid_atom(next(&[
                Part::Pict(&kp),
                Part::Str(": "),
                Part::Pict(&vp),
            ]))));
        }
        self.seq(&items, Some("{"), Some("}"))
    }

    /// `_print_Dict` of `Tuple(key, value)` pairs, sorted by key.
    pub(super) fn print_dict_pairs(&mut self, pairs: &[Expr]) -> Pict {
        let mut pairs = pairs.to_vec();
        crate::order::sort_by_key(&mut pairs, |p| crate::order::sort_key(&p.args()[0]));
        let items: Vec<(Obj, Obj)> = pairs
            .iter()
            .map(|p| (Obj::from(&p.args()[0]), Obj::from(&p.args()[1])))
            .collect();
        self.print_dict_items(&items)
    }
}
