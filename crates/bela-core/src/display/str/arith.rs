//! Sums, products and powers (`_print_Add`, `_print_Mul`, `_print_Pow`).

use crate::display::precedence::{POW, is_number_class, precedence};
use crate::expr::{Expr, Node};
use crate::number::{Integer, Number};
use crate::order::sympy_args;

use super::StrPrinter;

impl StrPrinter<'_> {
    pub fn print_add(&mut self, e: &Expr) -> String {
        let terms = self.terms(e);
        self.print_add_terms(e, &terms)
    }

    /// `_print_Add(expr, order=order)`: the terms in that order, each
    /// printed under the printer's own order.
    pub(super) fn print_add_in(&mut self, e: &Expr, order: crate::display::PrintOrder) -> String {
        let saved = std::mem::replace(&mut self.s.order, order);
        let terms = self.terms(e);
        self.s.order = saved;
        self.print_add_terms(e, &terms)
    }

    fn print_add_terms(&mut self, e: &Expr, terms: &[Expr]) -> String {
        let prec = precedence(e);
        let mut l: Vec<String> = Vec::new();
        for term in terms {
            let mut t = self.print(term);
            // A held sum is still a sum for sign extraction: removing only
            // its first '-' changes every other term's mathematical sign.
            let is_add = matches!(term.node(), Node::Add(_))
                || matches!(term.node(), Node::Compound(crate::Compound::UnevaluatedExpr, a)
                    if matches!(a[0].node(), Node::Add(_)))
                || crate::ext::operations::is_add(term);
            let sign = if t.starts_with('-') && !is_add {
                t.remove(0);
                "-"
            } else {
                "+"
            };
            l.push(sign.to_string());
            if precedence(term) < prec || is_add {
                l.push(format!("({t})"));
            } else {
                l.push(t);
            }
        }
        let sign = l.remove(0);
        let sign = if sign == "+" { String::new() } else { sign };
        sign + &l.join(" ")
    }

    pub(super) fn print_pow(&mut self, b: &Expr, x: &Expr) -> String {
        let rational = std::mem::take(&mut self.rational);
        let c = b.context();
        let half = |n: &Expr| {
            matches!(n.as_number(), Some(Number::Rational(r))
                if r.denom() == &Integer::Small(2) && r.numer().is_one())
        };
        if half(x) && !rational {
            return format!("sqrt({})", self.print(b));
        }
        let commutative = crate::assume::commutes(b) && crate::assume::commutes(x);
        if commutative && half(&c.neg_(x)) && !rational {
            return format!("{}/sqrt({})", self.integer(&Integer::ONE), self.print(b));
        }
        if commutative && x.as_number().is_some_and(Number::is_minus_one) {
            return format!(
                "{}/{}",
                self.integer(&Integer::ONE),
                self.parenthesize(b, POW)
            );
        }
        let ex = self.parenthesize(x, POW);
        if self.s.sympyrepr && ex.starts_with("(Rational") {
            return format!("{}**{}", self.parenthesize(b, POW), &ex[1..ex.len() - 1]);
        }
        format!("{}**{}", self.parenthesize(b, POW), ex)
    }

    pub fn print_mul(&mut self, e: &Expr) -> String {
        let c = e.context();
        let prec = precedence(e);
        let args = sympy_args(e);
        let unevaluated = args[0].is_one()
            || args[1..].iter().any(|a| {
                is_number_class(a)
                    || matches!(a.node(), Node::Pow([b, x])
                        if matches!(b.as_number(), Some(Number::Integer(_)))
                            && matches!(x.as_number(), Some(Number::Integer(_))))
            });
        if unevaluated {
            return self.print_mul_unevaluated(&args, prec);
        }
        let (coeff, rest) = c.as_coeff_mul(e);
        // Source's `if c < 0` raises for NaN, including held products.
        if self.checking && matches!(coeff, crate::build::num::Coeff::NaN) {
            self.error = Some(crate::Error::Type("Invalid NaN comparison".into()));
            return String::new();
        }
        let (sign, expr) = if coeff.is_negative() {
            ("-", c.keep_coeff(&coeff.neg().expr(&c), &rest))
        } else {
            ("", e.clone())
        };
        let factors = if self.s.order.args_factors() {
            // Mul.make_args
            match expr.node() {
                Node::Mul(_) => sympy_args(&expr),
                _ => vec![expr.clone()],
            }
        } else {
            // as_ordered_factors
            let mut factors = c.make_mul_args(&expr);
            crate::order::sort_factors(&mut factors);
            factors
        };
        let mut a: Vec<Expr> = Vec::new();
        let mut b: Vec<Expr> = Vec::new();
        let mut pow_paren: Vec<Expr> = Vec::new();
        for item in &factors {
            let neg_exp = match item.node() {
                Node::Pow([_, x]) => {
                    crate::assume::commutes(item) && c.as_coeff_mul(x).0.is_negative()
                }
                _ => false,
            };
            if neg_exp {
                let Node::Pow([base, x]) = item.node() else {
                    unreachable!()
                };
                if !x.as_number().is_some_and(Number::is_minus_one) {
                    b.push(self.apow(item));
                } else {
                    if base.args().len() != 1 && matches!(base.node(), Node::Mul(_) | Node::Pow(_))
                    {
                        pow_paren.push(item.clone());
                    }
                    b.push(base.clone());
                }
            } else if item.as_number().is_some_and(Number::is_exact) {
                let (p, q) = item.as_number().unwrap().as_fraction().unwrap();
                if !p.is_one() {
                    a.push(c.number(Number::Integer(p)));
                }
                if !q.is_one() {
                    b.push(c.number(Number::Integer(q)));
                }
            } else {
                a.push(item.clone());
            }
        }
        if a.is_empty() {
            a.push(c.one());
        }
        let a_str: Vec<String> = a.iter().map(|x| self.parenthesize(x, prec)).collect();
        let mut b_str: Vec<String> = b.iter().map(|x| self.parenthesize(x, prec)).collect();
        for item in &pow_paren {
            let base = &item.args()[0];
            if let Some(i) = b.iter().position(|x| x == base) {
                b_str[i] = format!("({})", b_str[i]);
            }
        }
        match b.len() {
            0 => format!("{sign}{}", a_str.join("*")),
            1 => format!("{sign}{}/{}", a_str.join("*"), b_str[0]),
            _ => format!("{sign}{}/({})", a_str.join("*"), b_str.join("*")),
        }
    }

    /// `apow(i)` in `_print_Mul`: the power with its exponent negated.
    fn apow(&self, item: &Expr) -> Expr {
        let c = item.context();
        let (b, e) = c.as_base_exp(item);
        let mut eargs = c.make_mul_args(&e);
        if eargs[0].as_number().is_some_and(Number::is_minus_one) {
            eargs.remove(0);
        } else {
            eargs[0] = c.neg_(&eargs[0]);
        }
        let e = c.raw_mul(eargs);
        c.raw_pow(&b, &e)
    }

    /// The first branch of `_print_Mul`, for unevaluated products.
    fn print_mul_unevaluated(&mut self, args: &[Expr], prec: u32) -> String {
        let c = args[0].context();
        let neg_pow = |x: &Expr| match x.node() {
            Node::Pow([_, ex]) => c.as_coeff_mul(ex).0.is_negative(),
            _ => false,
        };
        let (d, n): (Vec<Expr>, Vec<Expr>) = args.iter().cloned().partition(neg_pow);
        let mut d: Vec<Expr> = d
            .into_iter()
            .map(|di| {
                let Node::Pow([base, ex]) = di.node() else {
                    unreachable!()
                };
                let e = if is_number_class(ex) {
                    c.neg_(ex)
                } else {
                    let mut dargs = sympy_args(ex);
                    dargs[0] = c.neg_(&dargs[0]);
                    c.raw_mul(dargs)
                };
                // SymPy's printer computes `e - 1` under the caller's
                // evaluation policy: under evaluate(False) even 1 - 1 is
                // held, so the visible denominator keeps its **1.
                if crate::parameters::evaluate() && c.sub_(&e, &c.one()).is_zero() {
                    base.clone()
                } else {
                    c.raw_pow(base, &e)
                }
            })
            .collect();
        let mut n = n;
        let mut nfactors = Vec::new();
        if !n.is_empty()
            && !matches!(n[0].node(), Node::Add(_))
            && c.could_extract_minus_sign(&n[0])
        {
            let first = n.remove(0);
            nfactors.push(self.print(&first));
        }
        for a in &n {
            nfactors.push(self.parenthesize(a, prec));
        }
        if nfactors.is_empty() {
            nfactors.push("1".into());
        }
        let mut dfactors = Vec::new();
        if d.len() > 1 && c.could_extract_minus_sign(&d[0]) {
            let first = d.remove(0);
            dfactors.push(self.print(&first));
        }
        for a in &d {
            dfactors.push(self.parenthesize(a, prec));
        }
        let n = nfactors.join("*");
        let ds = dfactors.join("*");
        match dfactors.len() {
            0 => n,
            1 => format!("{n}/{ds}"),
            _ => format!("{n}/({ds})"),
        }
    }
}
