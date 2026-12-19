//! Numbers, the named constants, symbols, sums, products and powers
//! (`_print_Mul`, `_print_Add`, `_print_Rational`, `_print_Pow`,
//! `_print_Float`, `_print_Symbol`, `_print_Pi`, ...).

use crate::display::PrintOrder;
use crate::display::precedence::MUL;
use crate::display::precedence::POW;
use crate::expr::{Expr, Node};
use crate::number::{Integer, Number};
use bela_mp::mpf as mp;

use super::super::content::{coeff_mul, fraction, join, order_factors};
use super::super::{MathmlError, MathmlPrinter, Root, Xml, name_of};
use super::{mi, mo, mrow};

/// `<mi>` holding an entity or a name.
fn constant(s: &str) -> Xml {
    mi(s)
}

/// `_print_Infinity`.
fn infinity() -> Xml {
    mi("&#x221E;")
}

/// `_print_NegativeInfinity`.
fn negative_infinity() -> Xml {
    mrow([mo("-"), infinity()])
}

impl MathmlPrinter<'_> {
    /// The arithmetic methods; None for another method.
    pub(super) fn p_arith(&mut self, e: &Expr, method: &str, root: &Root) -> Option<Xml> {
        Some(match method {
            "Mul" => self.p_mul(e),
            "Add" => self.p_add(e, root.order),
            "Rational" => self.p_rational(e),
            "Number" => {
                let tag = self.tag(e);
                Xml::leaf(&tag, &crate::display::to_str(e))
            }
            "Float" => self.p_float(e),
            "Pow" => self.p_pow(e),
            "Symbol" | "RandomSymbol" => self.p_symbol(e, root.bold),
            "MatrixSymbol" => {
                let bold = self.s.mat_symbol_bold;
                self.p_symbol(e, bold)
            }
            "ImaginaryUnit" => constant("&ImaginaryI;"),
            "GoldenRatio" => constant("&#x3A6;"),
            "Exp1" => constant("&ExponentialE;"),
            "Pi" => constant("&pi;"),
            "Infinity" => infinity(),
            "NegativeInfinity" => negative_infinity(),
            "HBar" => constant("&#x210F;"),
            "EulerGamma" => constant("&#x3B3;"),
            "TribonacciConstant" => constant("TribonacciConstant"),
            "NaN" => constant("NaN"),
            "ComplexInfinity" => Xml::el("mover").with(mo("&#x221E;")).with(mo("~")),
            _ => return None,
        })
    }

    /// `_print_Mul`: a leading minus sign, then the fraction or the
    /// factors joined by the multiplication symbol.
    fn p_mul(&mut self, e: &Expr) -> Xml {
        let c = e.context();
        let mut row = Xml::el("mrow");
        if c.could_extract_minus_sign(e) {
            row.push(mo("-"));
            self.p_multiply(&c.neg_(e), &mut row);
        } else {
            self.p_multiply(e, &mut row);
        }
        row
    }

    /// `multiply(expr, mrow)` of `_print_Mul`.
    fn p_multiply(&mut self, e: &Expr, row: &mut Xml) {
        let (numer, denom) = fraction(e);
        if !denom.is_one() {
            let mut frac = Xml::el("mfrac");
            if self.s.fold_short_frac && crate::display::to_str(e).chars().count() < 7 {
                frac.set_attr("bevelled", "true");
            }
            let (n, d) = (self.print(&numer), self.print(&denom));
            row.push(frac.with(n).with(d));
            return;
        }
        let (coeff, mut terms) = coeff_mul(e);
        if coeff.is_none() && terms.len() == 1 {
            let p = if &terms[0] == e && self.dispatches_to_mul(e) {
                self.p_basic(e)
            } else {
                self.print(&terms[0])
            };
            row.push(p);
            return;
        }
        order_factors(self, &mut terms);
        if let Some(k) = &coeff {
            let x = self.print(k);
            let sym = self.tag(e);
            row.push(x);
            row.push(mo(&sym));
        }
        let last = terms.last().cloned();
        for t in &terms {
            let p = self.parenthesize(t, MUL, false);
            row.push(p);
            if Some(t) != last.as_ref() {
                let sym = self.tag(e);
                row.push(mo(&sym));
            }
        }
    }

    /// `_print_Add(expr, order)`: the terms joined by `+` and `-`.
    fn p_add(&mut self, e: &Expr, order: Option<PrintOrder>) -> Xml {
        let c = e.context();
        let args = self.terms(e, order);
        let first = self.print(&args[0]);
        let mut row = Xml::el("mrow").with(first);
        for arg in &args[1..] {
            let (sign, y) = if c.could_extract_minus_sign(arg) {
                ("-", self.print(&c.neg_(arg)))
            } else {
                ("+", self.print(arg))
            };
            row.push(mo(sign));
            row.push(y);
        }
        row
    }

    /// `_get_printed_Rational(e, folded)`: a fraction of the absolute
    /// value, after `-` if negative.
    pub(super) fn printed_rational(&self, p: &Integer, q: &Integer, folded: bool) -> Xml {
        let mut frac = Xml::el("mfrac");
        if folded || self.s.fold_short_frac {
            frac.set_attr("bevelled", "true");
        }
        let frac = frac.with(self.print_int(p.abs())).with(self.print_int(q));
        if p.is_negative() {
            mrow([mo("-"), frac])
        } else {
            frac
        }
    }

    /// `_print_Rational`.
    fn p_rational(&mut self, e: &Expr) -> Xml {
        let Some((p, q)) = e.as_number().and_then(Number::as_fraction) else {
            return self.p_basic(e);
        };
        if q.is_one() {
            return self.print_int(p);
        }
        let fold = self.s.fold_short_frac;
        self.printed_rational(&p, &q, fold)
    }

    /// `_print_Float`: the digits, with a power of ten after the
    /// `mul_symbol_mathml_numbers` separator.
    fn p_float(&mut self, e: &Expr) -> Xml {
        let Some(Number::Float(f)) = e.as_number() else {
            return self.p_basic(e);
        };
        let dps = mp::prec_to_dps(f.prec());
        let s = mp::to_str(f.mpf(), dps, true, None, None, false);
        if let Some((mant, exp)) = s.split_once('e') {
            let exp = exp.strip_prefix('+').unwrap_or(exp);
            let sup = Xml::el("msup")
                .with(Xml::leaf("mn", "10"))
                .with(Xml::leaf("mn", exp));
            let sep = self.s.mul_symbol_numbers.clone();
            return mrow([Xml::leaf("mn", mant), mo(&sep), sup]);
        }
        match s.as_str() {
            "+inf" => infinity(),
            "-inf" => negative_infinity(),
            _ => Xml::leaf("mn", &s),
        }
    }

    /// `_print_Pow`: roots, fractions for negative exponents, else a
    /// superscript.
    fn p_pow(&mut self, e: &Expr) -> Xml {
        let (base, exp) = (&e.args()[0], &e.args()[1]);
        let frac = exp
            .as_number()
            .and_then(Number::as_fraction)
            .filter(|(_, q)| !q.is_one());
        if let Some((p, q)) = &frac
            && p.abs().is_one()
            && self.s.root_notation
        {
            let b = self.print(base);
            let root = if q.to_i64() == Some(2) {
                Xml::el("msqrt").with(b)
            } else {
                Xml::el("mroot").with(b).with(self.print_int(q))
            };
            if p.is_negative() {
                return Xml::el("mfrac").with(self.print_int(1)).with(root);
            }
            return root;
        }
        if let Some((p, q)) = &frac {
            let fold = self.s.fold_frac_powers;
            let b = self.parenthesize(base, POW, false);
            let r = self.printed_rational(&p.abs(), q, fold);
            let sup = Xml::el("msup").with(b).with(r);
            if p.is_negative() {
                return Xml::el("mfrac").with(self.print_int(1)).with(sup);
            }
            return sup;
        }
        if crate::assume::facts(exp).negative() == Some(true) {
            let c = e.context();
            let mut top = Xml::el("mfrac").with(self.print_int(1));
            if exp.as_number().is_some_and(|n| n.is_minus_one()) {
                let b = self.print(base);
                top.push(b);
            } else {
                let b = self.parenthesize(base, POW, false);
                let x = self.print(&c.neg_(exp));
                top.push(Xml::el("msup").with(b).with(x));
            }
            return top;
        }
        let b = self.parenthesize(base, POW, false);
        let x = self.print(exp);
        Xml::el("msup").with(b).with(x)
    }

    /// `_print_Symbol(sym, style)`: the name with its super- and
    /// subscripts, bold with `style='bold'`.
    pub(super) fn p_symbol(&mut self, e: &Expr, bold: bool) -> Xml {
        if let Node::Symbol(s) = e.node()
            && let Some(name) = s.scripted_name()
        {
            let label = |value: &str| {
                let tag = if value.bytes().all(|ch| ch.is_ascii_digit()) {
                    "mn"
                } else {
                    "mi"
                };
                Xml::el(tag).with(Xml::Text {
                    data: value.into(),
                    escaped: true,
                })
            };
            let slot = |i: usize| {
                name.scripts[i]
                    .as_deref()
                    .map_or_else(|| Xml::el("none"), label)
            };
            let mut out = Xml::el("mmultiscripts").with(label(&name.base));
            if name.scripts[2..].iter().any(Option::is_some) {
                out = out.with(slot(3)).with(slot(2));
            }
            if name.scripts[..2].iter().any(Option::is_some) {
                out = out.with(Xml::el("mprescripts")).with(slot(1)).with(slot(0));
            }
            return out;
        }
        let (name, supers, subs) = self.split_name(&name_of(e));
        let mname = mi(&name);
        let mut x = match (supers.is_empty(), subs.is_empty()) {
            (true, true) => mname,
            (true, false) => Xml::el("msub").with(mname).with(join("", &subs)),
            (false, true) => Xml::el("msup").with(mname).with(join("", &supers)),
            (false, false) => Xml::el("msubsup")
                .with(mname)
                .with(join("", &subs))
                .with(join("", &supers)),
        };
        if bold {
            x.set_attr("mathvariant", "bold");
        }
        x
    }

    /// Records the `TypeError` of comparing a symbolic value.
    pub(super) fn fail_truth(&mut self) {
        self.fail(MathmlError::Type(
            "cannot determine truth value of Relational".into(),
        ));
    }
}
