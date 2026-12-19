//! Limits, integrals, sums, derivatives, accumulation bounds and
//! singularity functions (`_print_Limit`, `_print_Integral`,
//! `_print_Sum`, `_print_Derivative`, `_print_AccumulationBounds`,
//! `_print_SingularityFunction`).

use crate::conventions::requires_partial;
use crate::display::precedence::MUL;
use crate::display::precedence::precedence_traditional;
use crate::expr::Expr;
use crate::number::Integer;

use super::super::{MathmlPrinter, Xml};
use super::{mi, mo, mrow};

/// The integral signs of up to three indefinite integrals.
fn int_symbol(n: usize) -> &'static str {
    match n {
        2 => "&#x222C;",
        3 => "&#x222D;",
        _ => "&#x222B;",
    }
}

impl MathmlPrinter<'_> {
    /// The calculus methods; None for another method.
    pub(super) fn p_calculus(&mut self, e: &Expr, method: &str) -> Option<Xml> {
        let a = e.args();
        Some(match method {
            "Limit" => {
                let lim = mi("lim");
                let z = self.print(&a[1]);
                let arrow = self.tag(e);
                let z0 = self.print(&a[2]);
                let under = Xml::el("munder").with(lim).with(mrow([z, mo(&arrow), z0]));
                let f = self.print(&a[0]);
                mrow([under, f])
            }
            "Integral" => self.p_integral(a),
            "Sum" => {
                let lim = a[1].args();
                let low = self.print(&lim[1]);
                let up = self.print(&lim[2]);
                let sym = self.tag(e);
                let var = self.print(&lim[0]);
                let under = Xml::el("munderover")
                    .with(mo(&sym))
                    .with(mrow([var, mo("="), low]))
                    .with(up);
                let f = self.parenthesize(&a[0], precedence_traditional(e), false);
                mrow([under, f])
            }
            "Derivative" => self.p_derivative(e),
            "AccumulationBounds" => {
                let (lo, hi) = (self.print(&a[0]), self.print(&a[1]));
                mrow([mo("\u{27e8}"), lo, mo(","), hi, mo("\u{27e9}")])
            }
            "SingularityFunction" => {
                let c = e.context();
                let shift = self.print(&c.sub_(&a[0], &a[1]));
                let power = self.print(&a[2]);
                let brac = mrow([mo("\u{27e8}"), shift, mo("\u{27e9}")]);
                Xml::el("msup").with(brac).with(power)
            }
            _ => return None,
        })
    }

    /// `_print_Integral`: one sign for up to three indefinite integrals,
    /// else a sign (with its limits) per variable.
    fn p_integral(&mut self, a: &[Expr]) -> Xml {
        let limits = &a[1..];
        let mut row = Xml::el("mrow");
        if limits.len() <= 3 && limits.iter().all(|l| l.args().len() == 1) {
            row.push(mo(int_symbol(limits.len())));
        } else {
            for lim in limits.iter().rev() {
                let l = lim.args();
                let sign = mo(int_symbol(1));
                match l.len() {
                    1 => row.push(sign),
                    2 => {
                        let up = self.print(&l[1]);
                        row.push(Xml::el("msup").with(sign).with(up));
                    }
                    3 => {
                        let (lo, up) = (self.print(&l[1]), self.print(&l[2]));
                        row.push(Xml::el("msubsup").with(sign).with(lo).with(up));
                    }
                    _ => {}
                }
            }
        }
        let f = self.parenthesize(&a[0], MUL, true);
        row.push(f);
        for lim in limits.iter().rev() {
            row.push(mo("&dd;"));
            let v = self.print(&lim.args()[0]);
            row.push(v);
        }
        row
    }

    /// `_print_Derivative`: `d^n / dx dy ...` as a fraction, then the
    /// function.
    fn p_derivative(&mut self, e: &Expr) -> Xml {
        let a = e.args();
        let d = if requires_partial(&a[0]) {
            "&#x2202;".to_string()
        } else {
            self.tag(e)
        };
        let power = |p: &Self, n: &Integer| -> Xml {
            if n.cmp(&Integer::Small(2)).is_ge() {
                Xml::el("msup").with(mo(&d)).with(p.print_int(n))
            } else {
                mo(&d)
            }
        };
        let mut den = Xml::el("mrow");
        let mut dim = Integer::Small(0);
        for vc in a[1..].iter().rev() {
            let (sym, num) = (&vc.args()[0], &vc.args()[1]);
            let Some(n) = num.as_number().and_then(|n| n.as_integer()).cloned() else {
                self.fail_truth();
                return Xml::el("mrow");
            };
            dim = dim.add(&n);
            den.push(power(self, &n));
            let y = self.print(sym);
            den.push(y);
        }
        let num = mrow([power(self, &dim)]);
        let frac = Xml::el("mfrac").with(num).with(den);
        let f = self.print(&a[0]);
        mrow([frac, f])
    }
}
