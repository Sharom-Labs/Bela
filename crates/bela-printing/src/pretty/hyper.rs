//! `_print_hyper` and `_print_meijerg`: the parameters in a table, a bar,
//! the argument, and the annotated `F` or `G`.

use super::PrettyPrinter;
use super::stringpict::Pict;
use super::symbology::annotated;
use crate::build::hyper_node::tuple_items;
use crate::expr::Expr;

impl PrettyPrinter<'_> {
    /// `_hprint_vec(v)`: the pictures separated by commas.
    fn hprint_vec(&mut self, v: &[Expr]) -> Pict {
        let mut d: Option<Pict> = None;
        for a in v {
            let p = self.print(a);
            d = Some(match d {
                None => p,
                Some(d) => {
                    let d = Pict::laid_atom(d.right1(", "));
                    Pict::laid_atom(d.right1(&p))
                }
            });
        }
        d.unwrap_or_else(|| Pict::new(" ", 0))
    }

    /// The argument, centred, and the table `d` with the bar between them,
    /// in parentheses.
    fn hyper_body(&mut self, d: Pict, z: &Expr) -> Pict {
        let mut p = self.print(z);
        p.baseline = p.height() / 2;
        let mut d = d;
        d.baseline = d.height() / 2;
        let p = Pict::laid_atom(p.left1(" "));
        let d = Pict::laid_atom(d.right1(" "));
        let d = self.vseparator(d, p, None, None, "", false);
        Pict::laid_atom(d.parens_of("(", ")"))
    }

    /// The letter of `annotated(letter)` sized for `d`, with its baseline
    /// and `add`.
    fn hyper_letter(&self, letter: char, d: &Pict) -> (Pict, i64, i64) {
        let above = d.height() / 2 - 1;
        let below = d.height() - above - 1;
        let (sz, t, b, add, img) = annotated(letter).expect("F or G");
        let s = format!(
            "{}{}{}",
            "\n".repeat((above - t).max(0) as usize),
            img,
            "\n".repeat((below - b).max(0) as usize)
        );
        (Pict::form(&s, above + sz, 0), above, add)
    }

    pub(super) fn print_hyper(&mut self, a: &[Expr]) -> Pict {
        let (ap, bq) = (tuple_items(&a[0]).to_vec(), tuple_items(&a[1]).to_vec());
        let top = self.hprint_vec(&ap);
        let bot = self.hprint_vec(&bq);
        let d = Pict::laid_atom(top.below1(" "));
        let d = Pict::laid_atom(d.below1(&bot));
        let d = self.hyper_body(d, &a[2]);
        let (f, above, _) = self.hyper_letter('F', &d);
        let add = (annotated('F').expect("F").0 + 1) / 2;
        let f = Pict::laid_atom(f.left1(&Pict::atom(&ap.len().to_string())));
        let mut f = Pict::laid_atom(f.right1(&Pict::atom(&bq.len().to_string())));
        f.baseline = above + add;
        Pict::laid_atom(f.right(&[" ".into(), (&d).into()]))
    }

    pub(super) fn print_meijerg(&mut self, a: &[Expr]) -> Pict {
        let (pa, pb) = (tuple_items(&a[0]), tuple_items(&a[1]));
        let v = [
            [tuple_items(&pa[0]).to_vec(), tuple_items(&pa[1]).to_vec()],
            [tuple_items(&pb[0]).to_vec(), tuple_items(&pb[1]).to_vec()],
        ];
        let mut vp: Vec<Vec<Pict>> = v
            .iter()
            .map(|row| row.iter().map(|c| self.hprint_vec(c)).collect())
            .collect();
        for i in 0..2 {
            let maxw = vp[0][i].width().max(vp[1][i].width());
            for row in vp.iter_mut() {
                let s = &row[i];
                let left = (maxw - s.width()) / 2;
                let right = maxw - left - s.width();
                let s = Pict::laid_atom(s.left1(" ".repeat(left as usize).as_str()));
                row[i] = Pict::laid_atom(s.right1(" ".repeat(right as usize).as_str()));
            }
        }
        let d1 = Pict::laid_atom(vp[0][0].right(&["  ".into(), (&vp[0][1]).into()]));
        let d1 = Pict::laid_atom(d1.below1(" "));
        let d2 = Pict::laid_atom(vp[1][0].right(&["  ".into(), (&vp[1][1]).into()]));
        let d = Pict::laid_atom(d1.below1(&d2));
        let d = self.hyper_body(d, &a[2]);
        let (mut f, above, add) = self.hyper_letter('G', &d);
        let n = |k: usize| Pict::atom(&k.to_string());
        let (np, nq) = (v[0][0].len() + v[0][1].len(), v[1][0].len() + v[1][1].len());
        let (mut pp, mut pq, mut pm, mut pn) = (n(np), n(nq), n(v[1][0].len()), n(v[0][0].len()));
        let adjust = |p1: Pict, p2: Pict| -> (Pict, Pict) {
            let diff = p1.width() - p2.width();
            if diff == 0 {
                (p1, p2)
            } else if diff > 0 {
                let p2 = Pict::laid_atom(p2.left1(" ".repeat(diff as usize).as_str()));
                (p1, p2)
            } else {
                let p1 = Pict::laid_atom(p1.left1(" ".repeat((-diff) as usize).as_str()));
                (p1, p2)
            }
        };
        (pp, pm) = adjust(pp, pm);
        (pq, pn) = adjust(pq, pn);
        let mut pu = Pict::laid_atom(pm.right(&[", ".into(), (&pn).into()]));
        let pl = Pict::laid_atom(pp.right(&[", ".into(), (&pq).into()]));
        let ht = f.baseline - above - 2;
        if ht > 0 {
            pu = Pict::laid_atom(pu.below1("\n".repeat(ht as usize).as_str()));
        }
        let p = Pict::laid_atom(pu.below1(&pl));
        f.baseline = above;
        let mut f = Pict::laid_atom(f.right1(&p));
        f.baseline = above + add;
        Pict::laid_atom(f.right(&[" ".into(), (&d).into()]))
    }
}
