//! `_print_NDimArray`: an N-dimensional array as nested matrices of rows
//! and lists, alternating (SymPy 1.14's `sympy/printing/pretty/pretty.py`).

use crate::expr::Expr;

use super::containers::matrix_form;
use super::stringpict::Pict;
use super::{PrettyPrinter, seq_layout};

/// A block of the layout: an entry, a list, or the rows of a matrix
/// (SymPy's `ImmutableMatrix(rows, evaluate=False)`: a list of lists, or
/// of elements as one column).
enum Tree {
    Leaf(Expr),
    List(Vec<Tree>),
    Mat(Vec<Tree>),
}

impl PrettyPrinter<'_> {
    fn draw_tree(&mut self, t: &Tree) -> Pict {
        match t {
            Tree::Leaf(x) => self.print(x),
            Tree::List(xs) => {
                let forms: Vec<Pict> = xs.iter().map(|x| self.draw_tree(x)).collect();
                seq_layout(&forms, Some("["), Some("]"), ", ", true)
            }
            Tree::Mat(rows) => {
                let cells: Vec<Vec<Pict>> = rows
                    .iter()
                    .map(|r| match r {
                        Tree::List(xs) => xs.iter().map(|x| self.draw_tree(x)).collect(),
                        other => vec![self.draw_tree(other)],
                    })
                    .collect();
                matrix_form(&cells, "[", "]")
            }
        }
    }

    /// `_print_NDimArray`; a rank-0 array draws its element.
    pub(super) fn print_ndim_array(&mut self, e: &Expr) -> Option<Pict> {
        let (flat, shape) = crate::display::str::array_parts(e)?;
        let rank = shape.len();
        if rank == 0 {
            return Some(match flat.first() {
                Some(x) => self.print(x),
                None => Pict::atom(""),
            });
        }
        let mut level: Vec<Vec<Tree>> = (0..=rank).map(|_| Vec::new()).collect();
        for x in flat {
            level[rank].push(Tree::Leaf(x));
            let mut even = true;
            for back in (0..rank).rev() {
                if level[back + 1].len() < shape[back] {
                    break;
                }
                let inner = std::mem::take(&mut level[back + 1]);
                if even {
                    level[back].push(Tree::List(inner));
                } else {
                    let single = inner.len() == 1;
                    let m = Tree::Mat(inner);
                    level[back].push(if single {
                        Tree::Mat(vec![Tree::List(vec![m])])
                    } else {
                        m
                    });
                }
                even = !even;
            }
        }
        let Some(out) = level[0].pop() else {
            return Some(Pict::atom(""));
        };
        let out = if rank % 2 == 1 {
            Tree::Mat(vec![out])
        } else {
            out
        };
        Some(self.draw_tree(&out))
    }
}
