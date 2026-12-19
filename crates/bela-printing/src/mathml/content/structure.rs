//! Calculus, `Piecewise`, matrices and `Lambda` (`_print_Limit`,
//! `_print_Integral`, `_print_Sum`, `_print_Derivative`,
//! `_print_Piecewise`, `_print_MatrixBase`, `_print_Lambda`).

use crate::conventions::requires_partial;
use crate::expr::{Expr, Node, Special};

use super::super::{MathmlError, MathmlPrinter, Xml};

/// The rows and columns of an explicit matrix, and its entries row by
/// row.
pub(in crate::mathml) fn matrix_entries(m: &Expr) -> Option<(usize, usize, Vec<Expr>)> {
    let a = m.args();
    let as_int = bela_matrices::expressions::as_int;
    let (rows, cols) = (as_int(a.first()?)? as usize, as_int(a.get(1)?)? as usize);
    let flat = a.get(2)?.args().to_vec();
    (flat.len() == rows * cols).then_some((rows, cols, flat))
}

impl MathmlPrinter<'_> {
    /// `_print_Piecewise`: a `piece` per pair, the last (whose condition
    /// must be true) `otherwise`.
    pub(super) fn c_piecewise(&mut self, e: &Expr) -> Xml {
        let pairs = e.args();
        let is_true = |c: &Expr| matches!(c.node(), Node::Special(Special::True));
        if !pairs.last().is_some_and(|p| is_true(&p.args()[1])) {
            self.fail(MathmlError::Value(
                "All Piecewise expressions must contain an (expr, True) statement to be used \
                 as a default condition. Without one, the generated expression may not \
                 evaluate to anything under some condition."
                    .into(),
            ));
            return Xml::el("piecewise");
        }
        let mut root = Xml::el("piecewise");
        for (i, pair) in pairs.iter().enumerate() {
            let (x, c) = (&pair.args()[0], &pair.args()[1]);
            let piece = if i + 1 == pairs.len() && is_true(c) {
                let px = self.print(x);
                Xml::el("otherwise").with(px)
            } else {
                let (px, pc) = (self.print(x), self.print(c));
                Xml::el("piece").with(px).with(pc)
            };
            root.push(piece);
        }
        root
    }

    /// `_print_MatrixBase`: a `matrixrow` per row.
    pub(super) fn c_matrix(&mut self, m: &Expr) -> Xml {
        let Some((rows, cols, flat)) = matrix_entries(m) else {
            return self.c_basic(m);
        };
        let mut x = Xml::el("matrix");
        for i in 0..rows {
            let mut row = Xml::el("matrixrow");
            for entry in &flat[i * cols..(i + 1) * cols] {
                let p = self.print(entry);
                row.push(p);
            }
            x.push(row);
        }
        x
    }

    /// `_print_Limit`.
    pub(super) fn c_limit(&mut self, e: &Expr) -> Xml {
        let a = e.args();
        let tag = self.tag(e);
        let (z, z0) = (self.print(&a[1]), self.print(&a[2]));
        let f = self.print(&a[0]);
        Xml::el("apply")
            .with(Xml::el(&tag))
            .with(Xml::el("bvar").with(z))
            .with(Xml::el("lowlimit").with(z0))
            .with(f)
    }

    /// `_print_Integral` (and `_print_Sum`): one `apply` per limit, the
    /// last limit outermost.
    pub(super) fn c_integral(&mut self, e: &Expr) -> Xml {
        let a = e.args();
        let mut limits: Vec<Expr> = a[1..].to_vec();
        limits.reverse();
        let tag = self.tag(e);
        self.c_limits(&tag, &a[0], &limits)
    }

    /// `lime_recur(limits)` of `_print_Integral`.
    fn c_limits(&mut self, tag: &str, function: &Expr, limits: &[Expr]) -> Xml {
        let lim = limits[0].args();
        let var = self.print(&lim[0]);
        let mut x = Xml::el("apply")
            .with(Xml::el(tag))
            .with(Xml::el("bvar").with(var));
        if lim.len() == 3 {
            let low = self.print(&lim[1]);
            x.push(Xml::el("lowlimit").with(low));
            let up = self.print(&lim[2]);
            x.push(Xml::el("uplimit").with(up));
        }
        if lim.len() == 2 {
            let up = self.print(&lim[1]);
            x.push(Xml::el("uplimit").with(up));
        }
        let inner = if limits.len() == 1 {
            self.print(function)
        } else {
            self.c_limits(tag, function, &limits[1..])
        };
        x.with(inner)
    }

    /// `_print_Derivative`: `diff`, or `partialdiff` of a function of
    /// several variables.
    pub(super) fn c_derivative(&mut self, e: &Expr) -> Xml {
        let a = e.args();
        let op = if requires_partial(&a[0]) {
            "partialdiff".to_string()
        } else {
            self.tag(e)
        };
        let mut bvar = Xml::el("bvar");
        for vc in a[1..].iter().rev() {
            let (sym, times) = (&vc.args()[0], &vc.args()[1]);
            let p = self.print(sym);
            bvar.push(p);
            match times.as_number() {
                Some(n) if n.is_exact() => {
                    if n.cmp_value(&crate::number::Number::int(1)).is_gt() {
                        let d = self.print(times);
                        bvar.push(Xml::el("degree").with(d));
                    }
                }
                _ => self.fail(MathmlError::Type(
                    "cannot determine truth value of Relational".into(),
                )),
            }
        }
        let f = self.print(&a[0]);
        Xml::el("apply").with(Xml::el(&op)).with(bvar).with(f)
    }

    /// `_print_Lambda`: a `bvar` per variable, then the body.
    pub(super) fn c_lambda(&mut self, e: &Expr) -> Xml {
        let c = e.context();
        let Ok((sig, body)) = c.lambda_parts(e) else {
            return self.c_basic(e);
        };
        let tag = self.tag(e);
        let mut x = Xml::el(&tag);
        for v in sig.args() {
            let p = self.print(v);
            x.push(Xml::el("bvar").with(p));
        }
        let b = self.print(&body);
        x.with(b)
    }
}
