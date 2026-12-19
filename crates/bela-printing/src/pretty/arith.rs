//! Numbers, the named constants, symbols, sums, products, powers and
//! roots (`_print_Rational`, `_print_Float`, `_print_Atom`,
//! `_print_Symbol`, `_print_Add`, `_print_Mul`, `_print_Pow`,
//! `_print_nth_root`).

use crate::display::PrintOrder;
use crate::display::order::ordered_factors;
use crate::display::precedence::is_number_class;
use crate::expr::{Compound, Expr, Node, Special};
use crate::number::{Integer, Number};
use crate::order::sympy_args;

use super::PrettyPrinter;
use super::stringpict::Pict;
use super::stringpict::binding::{ADD, NEG};
use super::symbology::{self, XObj, hobj, pretty_atom, pretty_symbol, xobj};

/// `xobj(symb, 1)`: the single character of a known object.
pub(super) fn one(symb: &str) -> &'static str {
    match xobj(symb, 1) {
        Some(XObj::One(c)) => c,
        _ => "",
    }
}

/// The exact integer value of `e`, if it is an integer.
fn integer(e: &Expr) -> Option<&Integer> {
    match e.as_number() {
        Some(Number::Integer(i)) => Some(i),
        _ => None,
    }
}

/// `pretty_negative(pform, index)` of `_print_Add`: a minus sign before
/// the term (`- ` before a tall first term).
fn pretty_negative(p: &Pict, index: usize) -> Pict {
    let sign = if index > 0 {
        " - "
    } else if p.height() > 1 {
        "- "
    } else {
        "-"
    };
    let q = if p.bind() > NEG || p.binds(ADD) {
        Pict::laid(p.parens())
    } else {
        p.clone()
    };
    Pict::laid_form(q.left1(sign), NEG)
}

/// `__print_numer_denom(p, q)`: an integer, or a fraction of two numbers
/// of more than one digit; None for a short fraction.
fn numer_denom(p: &Integer, q: &Integer) -> Option<Pict> {
    let neg = p.is_negative();
    let num = if neg {
        Pict::form(&p.to_string(), 0, NEG)
    } else {
        Pict::atom(&p.to_string())
    };
    if q.is_one() {
        return Some(num);
    }
    let ten = Integer::Small(10);
    if p.abs() >= ten && q.abs() >= ten {
        return Some(num.div(&Pict::atom(&q.to_string())));
    }
    None
}

impl PrettyPrinter<'_> {
    /// An integer, a rational or a float.
    pub(super) fn print_number(&mut self, e: &Expr, n: &Number) -> Pict {
        match n {
            Number::Integer(i) => numer_denom(i, &Integer::ONE).unwrap_or_else(|| self.empty(e)),
            Number::Rational(r) => {
                numer_denom(r.numer(), r.denom()).unwrap_or_else(|| self.empty(e))
            }
            Number::Float(_) => {
                let full = self.s.full_prec.unwrap_or(self.level == 1);
                Pict::atom(&crate::display::to_str_with(e, 0, Some(full)))
            }
        }
    }

    /// `pretty_atom(name)` as a form, else `str(e)` (`_print_Atom`).
    fn atom_or_str(&self, name: &str, s: &str) -> Pict {
        match pretty_atom(name, None, self.s.imaginary_unit_j) {
            Some(a) => Pict::atom(&a),
            None => Pict::atom(s),
        }
    }

    /// The named constants and special values.
    pub(super) fn print_special(&mut self, s: Special) -> Pict {
        match s {
            Special::E => Pict::atom(&pretty_atom("Exp1", Some("e"), false).unwrap_or_default()),
            Special::EulerGamma => {
                if self.unicode {
                    Pict::atom(&pretty_symbol("gamma", false))
                } else {
                    self.print_symbol_named("EulerGamma")
                }
            }
            Special::GoldenRatio => {
                if self.unicode {
                    Pict::atom(&pretty_symbol("phi", false))
                } else {
                    self.print_symbol_named("GoldenRatio")
                }
            }
            Special::Catalan => self.print_symbol_named("G"),
            Special::True | Special::False => Pict::atom(s.name()),
            _ => self.atom_or_str(s.class_name(), s.name()),
        }
    }

    /// `_print_Atom` of any atom: its symbol by class name, else `str`.
    pub(super) fn print_atom(&mut self, e: &Expr) -> Pict {
        let name = crate::order::class_name(e).to_string();
        let s = crate::display::to_str(e);
        self.atom_or_str(&name, &s)
    }

    /// `_print_Symbol(e, bold_name)`.
    pub(super) fn print_symbol(&mut self, e: &Expr, bold: bool) -> Pict {
        match e.node() {
            Node::Symbol(s) if let Some(name) = s.scripted_name() => {
                Pict::atom(&name.unicode().unwrap_or_else(|| name.source(None)))
            }
            Node::Symbol(s) => Pict::atom(&pretty_symbol(s.name(), bold)),
            _ => self.empty(e),
        }
    }

    /// `_print_Add(expr, order)`.
    pub fn print_add(&mut self, e: &Expr, order: Option<PrintOrder>) -> Pict {
        let c = e.context();
        let terms = self.terms(e, order);
        let mut forms: Vec<Option<Pict>> = Vec::with_capacity(terms.len());
        let mut fractions = Vec::new();
        for (i, term) in terms.iter().enumerate() {
            let n = term.as_number();
            if matches!(term.node(), Node::Mul(_)) && c.could_extract_minus_sign(term) {
                let args = sympy_args(term);
                let (coeff, other) = if is_number_class(&args[0]) {
                    (Some(&args[0]), &args[1..])
                } else {
                    (None, &args[..])
                };
                let negterm = match coeff {
                    Some(k) if !is_minus_one_value(k) => {
                        let mut v = vec![c.neg_(k)];
                        v.extend_from_slice(other);
                        c.mul_unevaluated(v)
                    }
                    Some(_) => c.mul_unevaluated(other.to_vec()),
                    None => {
                        let mut v = vec![c.int(-1)];
                        v.extend_from_slice(other);
                        c.mul_unevaluated(v)
                    }
                }
                .unwrap_or_else(|_| term.clone());
                let p = self.print(&negterm);
                forms.push(Some(pretty_negative(&p, i)));
            } else if matches!(n, Some(Number::Rational(_))) {
                forms.push(None);
                fractions.push(i);
            } else if n.is_some_and(|n| n.is_negative()) || is_negative_infinity(term) {
                let p = self.print(&c.neg_(term));
                forms.push(Some(pretty_negative(&p, i)));
            } else if crate::latex::kinds::is_relational(term)
                || matches!(term.node(), Node::Compound(Compound::UnevaluatedExpr, a) if matches!(a[0].node(), Node::Add(_)))
            {
                let p = self.print(term);
                forms.push(Some(Pict::laid_atom(p.parens())));
            } else {
                forms.push(Some(self.print(term)));
            }
        }
        if !fractions.is_empty() {
            let large = forms.iter().flatten().any(|p| p.height() > 1);
            for i in fractions {
                let Some(Number::Rational(r)) = terms[i].as_number() else {
                    continue;
                };
                let negative = r.numer().is_negative();
                let p = if large {
                    Pict::atom(&r.numer().abs().to_string())
                        .div(&Pict::atom(&r.denom().to_string()))
                } else if negative {
                    self.print(&c.neg_(&terms[i]))
                } else {
                    self.print(&terms[i])
                };
                forms[i] = Some(if negative { pretty_negative(&p, i) } else { p });
            }
        }
        let forms: Vec<Pict> = forms.into_iter().flatten().collect();
        match forms.split_first() {
            Some((first, rest)) => first.add(rest),
            None => Pict::atom(""),
        }
    }

    /// `_print_Mul(product)`: the factors with negative powers below a
    /// fraction bar.
    pub fn print_mul(&mut self, e: &Expr) -> Pict {
        let c = e.context();
        let args = sympy_args(e);
        let exact_one = integer(&args[0]).is_some_and(Integer::is_one);
        if exact_one || args[1..].iter().any(is_number_class) {
            let mut forms: Vec<Pict> = args.iter().map(|a| self.print(a)).collect();
            let negone = forms[0].is("-1");
            if negone {
                forms[0] = Pict::form("1", 0, 0);
            }
            let obj = forms[0].mul(&forms[1..]);
            if negone {
                return Pict::form(&format!("-{}", obj.s), obj.baseline, obj.bind());
            }
            return obj;
        }
        let mut factors = if self.s.order.args_factors() {
            args
        } else {
            ordered_factors(e)
        };
        let last = |e: &Expr| {
            matches!(e.node(), Node::Compound(crate::Compound::Ext(h), _)
                if h.has(bela_core::ext::flags::MUL_PRINT_LAST))
        };
        factors.sort_by_key(|e| last(e) || matches!(e.node(), Node::Pow([b, _]) if last(b)));
        let (mut num, mut den) = (Vec::new(), Vec::new());
        for item in factors {
            if let Node::Pow([b, x]) = item.node()
                && crate::assume::commutes(&item)
                && let Some(xn) = x.as_number()
                && xn.is_exact()
                && xn.is_negative()
            {
                if xn.is_minus_one() {
                    den.push(b.clone());
                } else {
                    den.push(c.raw_pow(b, &c.neg_(x)));
                }
            } else if let Some(Number::Rational(r)) = item.as_number() {
                if !r.numer().is_one() {
                    num.push(c.number(Number::Integer(r.numer().clone())));
                }
                den.push(c.number(Number::Integer(r.denom().clone())));
            } else if let Some(Number::Integer(i)) = item.as_number() {
                if !i.is_one() {
                    num.push(item.clone());
                }
            } else {
                num.push(item);
            }
        }
        let mut a: Vec<Pict> = num.iter().map(|x| self.print_mul_factor(x)).collect();
        let b: Vec<Pict> = den.iter().map(|x| self.print_mul_factor(x)).collect();
        if b.is_empty() {
            return match a.split_first() {
                Some((first, rest)) => first.mul(rest),
                None => Pict::atom(""),
            };
        }
        if a.is_empty() {
            a.push(self.print(&c.one()));
        }
        a[0].mul(&a[1..]).div(&b[0].mul(&b[1..]))
    }

    /// A held negative coefficient must remain visibly grouped as a factor.
    fn print_mul_factor(&mut self, e: &Expr) -> Pict {
        let p = self.print(e);
        if let Node::Compound(Compound::UnevaluatedExpr, a) = e.node()
            && e.context().as_coeff_mul(&a[0]).0.is_negative()
        {
            Pict::laid_atom(p.parens())
        } else {
            p
        }
    }

    /// `_print_Pow(power)`: a root, a fraction for a negative rational
    /// power, else the exponent raised.
    pub(super) fn print_pow(&mut self, e: &Expr) -> Pict {
        let c = e.context();
        let (b, x) = c.as_base_exp(e);
        if crate::assume::commutes(e) {
            if x.as_number()
                .is_some_and(|n| n.is_minus_one() && n.is_exact())
            {
                return Pict::atom("1").div(&self.print(&b));
            }
            let (n, d) = c.fraction(&x, false);
            let n_one = integer(&n).is_some_and(Integer::is_one);
            let xn = x.as_number();
            let x_int = matches!(xn, Some(Number::Integer(_)));
            let x_rat = matches!(xn, Some(Number::Integer(_) | Number::Rational(_)));
            if n_one
                && crate::latex::kinds::is_atom(&d)
                && !x_int
                && (x_rat || matches!(d.node(), Node::Symbol(_)))
                && self.s.root_notation
            {
                return self.nth_root(&b, &d);
            }
            if x_rat && xn.is_some_and(Number::is_negative) {
                let p = self.print(&c.raw_pow(&b, &c.neg_(&x)));
                return Pict::atom("1").div(&p);
            }
        }
        if crate::latex::kinds::is_relational(&b) {
            let pb = Pict::laid_atom(self.print(&b).parens());
            return pb.pow(&self.print(&x));
        }
        let pb = self.print(&b);
        pb.pow(&self.print(&x))
    }

    /// `_print_nth_root(base, root)`: the radical sign over the base, with
    /// the root's index.
    fn nth_root(&mut self, base: &Expr, root: &Expr) -> Pict {
        let c = base.context();
        let bpretty = self.print(base);
        let two = integer(root).is_some_and(|i| *i == Integer::Small(2));
        let nonneg_int = integer(base).is_some_and(|i| !i.is_negative());
        if self.s.use_unicode_sqrt_char
            && self.unicode
            && two
            && bpretty.height() == 1
            && (bpretty.width() == 1 || nonneg_int)
        {
            let sqrt = symbology::tables::ROOT[0].1;
            return Pict::laid_atom(bpretty.left1(sqrt));
        }
        let zz = one("/");
        let mut rootsign = format!("{}{zz}", one("\\"));
        let rpretty = self.print(root);
        if rpretty.height() != 1 {
            let pb = self.print(base);
            return pb.pow(&self.print(&c.div_(&c.one(), root)));
        }
        let exp = if two {
            String::new()
        } else {
            let s = rpretty.joined();
            let n = s.chars().count();
            if n < 2 {
                format!("{s}{}", " ".repeat(2 - n))
            } else {
                s
            }
        };
        let len = exp.chars().count();
        if len > 2 {
            rootsign = format!("{}{rootsign}", " ".repeat(len - 2));
        }
        let rootsign = Pict::new(&format!("{exp}\n{rootsign}"), 0);
        let linelength = bpretty.height() - 1;
        let diag: Vec<String> = (0..linelength.max(0))
            .map(|i| {
                format!(
                    "{}{zz}{}",
                    " ".repeat((linelength - i - 1) as usize),
                    " ".repeat(i as usize)
                )
            })
            .collect();
        let diagonal = Pict::new(&diag.join("\n"), linelength - 1);
        let mut sign = Pict::laid_atom(rootsign.right1(&diagonal));
        sign.baseline = bpretty.baseline.max(1);
        let bar = Pict::atom(&hobj("_", 2 + bpretty.width()));
        let s = Pict::laid_atom(bpretty.above1(&bar));
        Pict::laid_atom(s.left1(&sign))
    }
}

/// Whether `e` is `-oo` (a negative number for `_print_Add`).
fn is_negative_infinity(e: &Expr) -> bool {
    matches!(e.node(), Node::Special(Special::NegativeInfinity))
}

/// `e == -1` for a number: SymPy's Float(-1.0) is not equal to -1.
fn is_minus_one_value(e: &Expr) -> bool {
    e.as_number()
        .is_some_and(|n| n.is_minus_one() && n.is_exact())
}
