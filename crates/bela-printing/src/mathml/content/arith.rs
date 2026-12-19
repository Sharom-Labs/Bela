//! Numbers, symbols, sums, products and powers (`_print_Mul`,
//! `_print_Add`, `_print_Rational`, `_print_Pow`, `_print_Float`,
//! `_print_Symbol`).

use crate::display::PrintOrder;
use crate::expr::{Expr, Node};
use crate::number::Number;
use bela_mp::mpf as mp;

use super::super::{MathmlPrinter, Xml, name_of};

/// `e.as_coeff_mul()`: the leading number of a product (None for
/// `S.One`) and the other factors.
pub(in crate::mathml) fn coeff_mul(e: &Expr) -> (Option<Expr>, Vec<Expr>) {
    // `MatMul` and `VectorMul` are `Mul`s too.
    let mul_like = matches!(e.node(), Node::Mul(_))
        || (matches!(e.node(), Node::Compound(..)) && super::super::tags::mro(e).contains(&"Mul"));
    if !mul_like || e.args().is_empty() {
        return (None, vec![e.clone()]);
    }
    let args = crate::order::sympy_args(e);
    if crate::display::precedence::is_number_class(&args[0]) {
        let c = args[0].clone();
        let rest = args[1..].to_vec();
        if c.is_one() {
            return (None, rest);
        }
        return (Some(c), rest);
    }
    (None, args)
}

/// `Mul._from_args(terms).as_ordered_factors()` (unless the order is
/// `'old'`).
pub(in crate::mathml) fn order_factors(p: &MathmlPrinter<'_>, terms: &mut [Expr]) {
    if !p.s.old_order {
        crate::order::sort_factors(terms);
    }
}

/// `fraction(e)`.
pub(in crate::mathml) fn fraction(e: &Expr) -> (Expr, Expr) {
    e.context().fraction_pub(e, false)
}

impl MathmlPrinter<'_> {
    /// `_print_Mul`.
    pub(super) fn c_mul(&mut self, e: &Expr) -> Xml {
        let c = e.context();
        if c.could_extract_minus_sign(e) {
            let inner = self.c_mul(&c.neg_(e));
            return Xml::el("apply").with(Xml::el("minus")).with(inner);
        }
        let (numer, denom) = fraction(e);
        if !denom.is_one() {
            let (n, d) = (self.print(&numer), self.print(&denom));
            return Xml::el("apply").with(Xml::el("divide")).with(n).with(d);
        }
        let (coeff, mut terms) = coeff_mul(e);
        if coeff.is_none() && terms.len() == 1 {
            if &terms[0] == e && self.dispatches_to_mul(e) {
                return self.c_basic(e);
            }
            return self.print(&terms[0]);
        }
        order_factors(self, &mut terms);
        let mut x = Xml::el("apply").with(Xml::el("times"));
        if let Some(k) = &coeff {
            let p = self.print(k);
            x.push(p);
        }
        for t in &terms {
            let p = self.print(t);
            x.push(p);
        }
        x
    }

    /// `_print_Add(expr, order)`: differences nest as `minus` of what
    /// came before.
    pub(super) fn c_add(&mut self, e: &Expr, order: Option<PrintOrder>) -> Xml {
        let c = e.context();
        let args = self.terms(e, order);
        let mut last = self.print(&args[0]);
        let mut plus: Vec<Xml> = Vec::new();
        let final_arg = args.last().cloned();
        for arg in &args[1..] {
            let is_last = Some(arg) == final_arg.as_ref();
            if c.could_extract_minus_sign(arg) {
                let neg = self.print(&c.neg_(arg));
                last = Xml::el("apply").with(Xml::el("minus")).with(last).with(neg);
                if is_last {
                    plus.push(last.clone());
                }
            } else {
                plus.push(last);
                last = self.print(arg);
                if is_last {
                    let again = self.print(arg);
                    plus.push(again);
                }
            }
        }
        if plus.len() == 1 {
            return last;
        }
        let mut x = Xml::el("apply").with(Xml::el("plus"));
        for p in plus {
            x.push(p);
        }
        x
    }

    /// `_print_Rational`.
    pub(super) fn c_rational(&mut self, e: &Expr) -> Xml {
        let Some((p, q)) = e.as_number().and_then(Number::as_fraction) else {
            return self.c_basic(e);
        };
        if q.is_one() {
            return Xml::leaf("cn", &p.to_string());
        }
        Xml::el("apply")
            .with(Xml::el("divide"))
            .with(Xml::leaf("cn", &p.to_string()))
            .with(Xml::leaf("cn", &q.to_string()))
    }

    /// `_print_Pow`: `root` for the reciprocal of an integer exponent.
    pub(super) fn c_pow(&mut self, e: &Expr) -> Xml {
        let (base, exp) = (&e.args()[0], &e.args()[1]);
        let frac = exp.as_number().and_then(Number::as_fraction);
        if self.s.root_notation
            && let Some((p, q)) = &frac
            && p.is_one()
        {
            let mut x = Xml::el("apply").with(Xml::el("root"));
            if q.to_i64() != Some(2) {
                x.push(Xml::el("degree").with(Xml::leaf("cn", &q.to_string())));
            }
            let b = self.print(base);
            return x.with(b);
        }
        let tag = self.tag(e);
        let (b, x) = (self.print(base), self.print(exp));
        Xml::el("apply").with(Xml::el(&tag)).with(b).with(x)
    }

    /// `_print_Float`: the digits of `repr`.
    pub(super) fn c_float(&mut self, e: &Expr) -> Xml {
        let Some(Number::Float(f)) = e.as_number() else {
            return self.c_basic(e);
        };
        let s = mp::to_str(f.mpf(), mp::repr_dps(f.prec()), true, None, None, false);
        let tag = self.tag(e);
        Xml::leaf(&tag, &s)
    }

    /// `_print_Symbol`: `<ci>`, with the super- and subscripts of the name
    /// as presentation markup.
    pub(super) fn c_symbol(&mut self, e: &Expr) -> Xml {
        let tag = self.tag(e);
        let (name, supers, subs) = self.split_name(&name_of(e));
        let mname = Xml::leaf("mml:mi", &name);
        let inner = match (supers.is_empty(), subs.is_empty()) {
            (true, true) => Xml::text(&name),
            (true, false) => Xml::el("mml:msub").with(mname).with(join("mml:", &subs)),
            (false, true) => Xml::el("mml:msup").with(mname).with(join("mml:", &supers)),
            (false, false) => Xml::el("mml:msubsup")
                .with(mname)
                .with(join("mml:", &subs))
                .with(join("mml:", &supers)),
        };
        Xml::el(&tag).with(inner)
    }
}

/// `join(items)` of `_print_Symbol`: one `mi`, or an `mrow` of them
/// separated by spaces (the element names prefixed with `ns`).
pub(in crate::mathml) fn join(ns: &str, items: &[String]) -> Xml {
    let mi = format!("{ns}mi");
    if items.len() == 1 {
        return Xml::leaf(&mi, &items[0]);
    }
    let mut mrow = Xml::el(&format!("{ns}mrow"));
    for (i, item) in items.iter().enumerate() {
        if i > 0 {
            mrow.push(Xml::leaf(&format!("{ns}mo"), " "));
        }
        mrow.push(Xml::leaf(&mi, item));
    }
    mrow
}
