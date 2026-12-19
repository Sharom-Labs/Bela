//! Derivatives, integrals, sums and products, limits, `Order` and `Subs`
//! (`_print_Derivative`, `_print_Integral`, `_print_Sum`,
//! `_print_Product`, `_print_Limit`, `_print_Order`, `_print_Subs`).

use crate::conventions::requires_partial;
use crate::display::precedence::MUL as PREC_MUL;
use crate::display::precedence::precedence;
use crate::expr::{Expr, Node, Special};
use crate::number::Number;

use super::arith::one;
use super::stringpict::binding::{FUNC, MUL};
use super::stringpict::{Part, Pict, next, stack};
use super::symbology::{atom, vobj, xs};
use super::{Obj, PrettyPrinter};

/// `stringPict('').stack(*lines)`: the lines stacked (the empty picture
/// isn't one of them: `stack` is a static method).
fn stacked(lines: &[String]) -> Pict {
    let parts: Vec<Part<'_>> = lines.iter().map(Part::from).collect();
    Pict::laid_atom(stack(&parts))
}

/// `n` spaces.
fn sp(n: i64) -> String {
    " ".repeat(n.max(0) as usize)
}

/// The lines of the summation sign for a body `hrequired` lines high,
/// with the offset of its middle, its height and whether the height was
/// odd (SymPy's `asum`).
fn sum_sign(hrequired: i64, ascii: bool) -> (i64, i64, Vec<String>, i64) {
    let h = hrequired.max(2);
    let mut d = h / 2;
    let mut w = d + 1;
    let more = hrequired % 2;
    let mut lines = Vec::new();
    if ascii {
        lines.push(format!("{} ", "_".repeat(w as usize)));
        lines.push(format!("\\{}`", sp(w - 1)));
        for i in 1..d {
            lines.push(format!("{}\\{}", sp(i), sp(w - i)));
        }
        if more != 0 {
            lines.push(format!("{}){}", sp(d), sp(w - d)));
        }
        for i in (1..d).rev() {
            lines.push(format!("{}/{}", sp(i), sp(w - i)));
        }
        lines.push(format!("/{},", "_".repeat((w - 1).max(0) as usize)));
        return (d, h + more, lines, more);
    }
    w += more;
    d += more;
    let (down, up, over) = ("\u{2572}", "\u{2571}", "\u{203e}");
    lines.push("_".repeat(w as usize));
    for i in 0..d {
        lines.push(format!("{}{down}{}", sp(i), sp(w - i - 1)));
    }
    for i in (0..d).rev() {
        lines.push(format!("{}{up}{}", sp(i), sp(w - i - 1)));
    }
    lines.push(over.repeat(w as usize));
    (d, h + 2 * more, lines, more)
}

impl PrettyPrinter<'_> {
    /// `_print_Derivative`: `d/dx` (or `∂/∂x`) before the bracketed
    /// expression.
    pub(super) fn print_derivative(&mut self, a: &[Expr]) -> Pict {
        let c = a[0].context();
        let d = if requires_partial(&a[0]) && self.unicode {
            "\u{2202}"
        } else {
            "d"
        };
        let mut x: Option<Pict> = None;
        let mut total = c.zero();
        for vc in a[1..].iter().rev() {
            let (sym, num) = (&vc.args()[0], &vc.args()[1]);
            let s = self.print(sym);
            let mut ds = Pict::laid_atom(s.left1(d));
            total = c.add_(vec![total, num.clone()]);
            let int = matches!(num.as_number(), Some(Number::Integer(_)));
            let above_one = num
                .as_number()
                .is_some_and(|n| n.cmp_value(&Number::int(1)).is_gt());
            if !int || above_one {
                ds = ds.pow(&Pict::atom(&crate::display::to_str(num)));
            }
            x = Some(match x {
                None => ds,
                Some(p) => {
                    let p = Pict::laid_atom(p.right1(" "));
                    Pict::laid_atom(p.right1(&ds))
                }
            });
        }
        let f = Pict::laid_form(self.print(&a[0]).parens(), FUNC);
        let mut p = Pict::atom(d);
        let more = match total.as_number() {
            Some(n) => n.cmp_value(&Number::int(1)).is_gt(),
            None => true,
        };
        if more {
            p = p.pow(&Pict::atom(&crate::display::to_str(&total)));
        }
        let x = x.unwrap_or_else(|| Pict::atom(""));
        let mut p = Pict::laid_atom(p.below(&[Part::Line, Part::Pict(&x)]));
        p.baseline += 1;
        let mut p = Pict::laid_atom(next(&[Part::Pict(&p), Part::Pict(&f)]));
        p.binding = Some(MUL);
        p
    }

    /// `_print_Integral`: an integral sign per variable, with its limits.
    pub(super) fn print_integral(&mut self, a: &[Expr]) -> Pict {
        let f = &a[0];
        let limits = &a[1..];
        let mut pf = self.print(f);
        if matches!(f.node(), Node::Add(_)) {
            pf = Pict::laid_atom(pf.parens());
        }
        let mut arg = pf;
        for lim in limits {
            let mut pa = self.print(&lim.args()[0]);
            if pa.width() > 1 {
                pa = Pict::laid_atom(pa.parens());
            }
            arg = Pict::laid_atom(arg.right(&[Part::Str(" d"), Part::Pict(&pa)]));
        }
        let ascii = !self.unicode;
        let mut s: Option<Pict> = None;
        for lim in limits {
            let lim = lim.args();
            let h = arg.height();
            let mut big = h + 2;
            if ascii {
                big += 2;
            }
            let mut p = Pict::atom(&vobj("int", big).unwrap_or_default());
            p.baseline = arg.baseline + (big - h).div_euclid(2);
            if lim.len() > 1 {
                let (mut pa, mut pb) = if lim.len() == 2 {
                    (Pict::atom(""), self.print(&lim[1]))
                } else {
                    (self.print(&lim[1]), self.print(&lim[2]))
                };
                if ascii {
                    let spc = (3 - pb.width()).max(1);
                    pb = Pict::laid_atom(pb.left1(sp(spc).as_str()));
                    let spc = (4 - pa.width()).max(1);
                    pa = Pict::laid_atom(pa.right1(sp(spc).as_str()));
                }
                p = Pict::laid_atom(p.above1(&pb));
                p = Pict::laid_atom(p.below1(&pa));
            }
            if !ascii {
                p = Pict::laid_atom(p.right1(" "));
            }
            s = Some(match s {
                None => p,
                Some(s) => Pict::laid_atom(s.left1(&p)),
            });
        }
        let mut p = match &s {
            Some(s) => Pict::laid_atom(arg.left1(s)),
            None => arg,
        };
        p.binding = Some(MUL);
        p
    }

    /// `__print_SumProduct_Limits(lim)`: `i = a` below, `b` above.
    fn sum_limits(&mut self, lim: &Expr) -> (Pict, Pict) {
        let l = lim.args();
        let op = Pict::atom(&format!(" {} ", xs("==")));
        let (lo, v) = (self.print(&l[0]), self.print(&l[1]));
        let lower = Pict::laid_atom(next(&[Part::Pict(&lo), Part::Pict(&op), Part::Pict(&v)]));
        let upper = self.print(&l[2]);
        (lower, upper)
    }

    /// `_print_Product`: a product sign per limit.
    pub(super) fn print_product(&mut self, a: &[Expr]) -> Pict {
        let mut pfunc = self.print(&a[0]);
        let (mut hz, mut corner, vert) = (one("_"), one("_"), one("|"));
        if self.unicode {
            hz = one("-");
            corner = one("UpTack");
        }
        let fh = pfunc.height();
        let mut first = true;
        let (mut max_upper, mut sign_height) = (0, 0);
        for lim in &a[1..] {
            let (lower, upper) = self.sum_limits(lim);
            let width = (fh + 2) * 5 / 3 - 2;
            let mut lines = vec![format!(
                "{hz}{corner}{}{corner}{hz}",
                hz.repeat((width - 2).max(0) as usize)
            )];
            for _ in 0..fh + 1 {
                lines.push(format!(" {vert}{}{vert} ", sp(width - 2)));
            }
            let mut sign = stacked(&lines);
            max_upper = max_upper.max(upper.height());
            if first {
                sign_height = sign.height();
            }
            sign = Pict::laid_atom(sign.above1(&upper));
            sign = Pict::laid_atom(sign.below1(&lower));
            if first {
                pfunc.baseline = 0;
                first = false;
            }
            let pad = stacked(&vec![" ".to_string(); (sign.height() - 1).max(0) as usize]);
            sign = Pict::laid_atom(sign.right1(&pad));
            pfunc = Pict::laid_atom(sign.right1(&pfunc));
        }
        pfunc.baseline = max_upper + sign_height / 2;
        pfunc.binding = Some(MUL);
        pfunc
    }

    /// `_print_Sum`: a summation sign per limit, centered on the body.
    pub(super) fn print_sum(&mut self, a: &[Expr]) -> Pict {
        let ascii = !self.unicode;
        let f = &a[0];
        let mut pf = self.print(f);
        if matches!(f.node(), Node::Add(_)) {
            pf = Pict::laid_atom(pf.parens());
        }
        let big = pf.height() + 2;
        let mut first = true;
        let (mut max_upper, mut sign_height, mut adjustment) = (0, 0, 0);
        for lim in &a[1..] {
            let (lower, upper) = self.sum_limits(lim);
            max_upper = max_upper.max(upper.height());
            let (d, h, lines, more) = sum_sign(big, ascii);
            adjustment = more;
            let mut sign = stacked(&lines);
            if first {
                sign_height = sign.height();
            }
            sign = Pict::laid_atom(sign.above1(&upper));
            sign = Pict::laid_atom(sign.below1(&lower));
            if first {
                pf.baseline -= d - (pf.height().div_euclid(2) - pf.baseline);
                first = false;
            }
            let pad = stacked(&vec![" ".to_string(); h.max(0) as usize]);
            sign = Pict::laid_atom(sign.right1(&pad));
            pf = Pict::laid_atom(sign.right1(&pf));
        }
        let ascii_adjustment = if adjustment == 0 { i64::from(ascii) } else { 0 };
        pf.baseline = max_upper + sign_height.div_euclid(2) + ascii_adjustment;
        pf.binding = Some(MUL);
        pf
    }

    /// `_print_Limit`: `lim` over `z → z0`, before the expression.
    pub(super) fn print_limit(&mut self, a: &[Expr]) -> Pict {
        let (e, z, z0, dir) = (&a[0], &a[1], &a[2], &a[3]);
        let mut big_e = self.print(e);
        if precedence(e) <= PREC_MUL {
            big_e = Pict::laid_atom(big_e.parens_of("(", ")"));
        }
        let lim = Pict::atom("lim");
        let zp = self.print(z);
        let arrow = if self.unicode {
            format!("{}{}", one("-"), atom("Arrow"))
        } else {
            "->".into()
        };
        let la = Pict::laid_atom(zp.right1(arrow.as_str()));
        let la = Pict::laid_atom(la.right1(&self.print(z0)));
        let dir_name = crate::display::to_str(dir);
        let infinite = matches!(
            z0.node(),
            Node::Special(Special::Infinity | Special::NegativeInfinity)
        );
        let pd = if dir_name == "+-" || infinite {
            Pict::atom("")
        } else if self.unicode {
            Pict::atom(&atom(if dir_name == "+" {
                "SuperscriptPlus"
            } else {
                "SuperscriptMinus"
            }))
        } else {
            self.print(dir)
        };
        let la = Pict::laid_atom(la.right1(&pd));
        let lim = Pict::laid_atom(lim.below1(&la));
        Pict::laid_form(lim.right1(&big_e), MUL)
    }

    /// `_print_tuple` of a Python tuple of expressions.
    pub(super) fn print_tuple(&mut self, items: &[Expr]) -> Pict {
        if items.len() == 1 {
            let p = self.print(&items[0]);
            let p = Pict::laid_atom(p.right1(","));
            return Pict::laid_atom(
                p.parens_with(Some("("), Some(")"), true)
                    .unwrap_or_else(|| p.parens()),
            );
        }
        self.seq_exprs(items, Some("("), Some(")"))
    }

    /// `_print_Order`: `O(expr; x → point)`.
    pub(super) fn print_order(&mut self, a: &[Expr]) -> Pict {
        let mut p = self.print(&a[0]);
        let vars: Vec<Expr> = a[1..].iter().map(|t| t.args()[0].clone()).collect();
        let point: Vec<Expr> = a[1..].iter().map(|t| t.args()[1].clone()).collect();
        if (!point.is_empty() && point.iter().any(|q| !q.is_zero())) || vars.len() > 1 {
            p = Pict::laid_atom(p.right1("; "));
            if vars.len() > 1 {
                let t = self.print_tuple(&vars);
                p = Pict::laid_atom(p.right1(&t));
            } else if let Some(v) = vars.first() {
                let t = self.print(v);
                p = Pict::laid_atom(p.right1(&t));
            }
            let arrow = if self.unicode {
                format!(" {} ", atom("Arrow"))
            } else {
                " -> ".into()
            };
            p = Pict::laid_atom(p.right1(arrow.as_str()));
            let t = if point.len() > 1 {
                self.print_tuple(&point)
            } else {
                self.print(&point[0])
            };
            p = Pict::laid_atom(p.right1(&t));
        }
        let p = Pict::laid_atom(p.parens());
        Pict::laid_atom(p.left1("O"))
    }

    /// `_print_Subs`: the expression in brackets, a bar, and the
    /// substitutions at its foot.
    pub(super) fn print_subs(&mut self, a: &[Expr]) -> Pict {
        let p = Pict::laid_atom(self.print(&a[0]).parens());
        let h = if p.height() > 1 { p.height() } else { 2 };
        let bar = Pict::new(&vobj("|", h).unwrap_or_default(), p.baseline);
        let mut p = Pict::laid_atom(p.right1(&bar));
        let b = p.baseline;
        p.baseline = p.height() - 1;
        let mut pairs = Vec::new();
        for (v, q) in a[1].args().iter().zip(a[2].args()) {
            let items = [
                Obj::Pict(self.print(v)),
                Obj::Str(xs("==").into()),
                Obj::Pict(self.print(q)),
            ];
            pairs.push(Obj::Pict(self.seq_with(
                &items,
                None,
                None,
                "",
                &|_| false,
                true,
            )));
        }
        let s = self.seq(&pairs, None, None);
        let mut p = Pict::laid_atom(p.right1(&s));
        p.baseline = b;
        p
    }
}
