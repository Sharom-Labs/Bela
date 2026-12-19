//! Floats, sums, products (with their fractions) and powers
//! (`_print_Float`, `_print_Add`, `_print_Mul`, `_print_Pow`).

use crate::display::PrintOrder;
use crate::display::precedence::POW;
use crate::display::precedence::is_number_class;
use crate::expr::{Compound, Expr, Node};
use crate::number::{Float, Integer, Number};
use crate::order::sympy_args;
use bela_mp::mpf as mp;

use super::kinds::{is_function, needs_add_brackets, needs_mul_brackets};
use super::settings::DecimalSeparator;
use super::{LatexPrinter, add_parens};
use crate::display::order::ordered_factors;

/// Whether `s` ends in a digit followed only by braces and spaces (the
/// regular expression `[0-9][} ]*$`).
fn ends_in_number(s: &str) -> bool {
    let t = s.trim_end_matches(['}', ' ']);
    t.ends_with(|c: char| c.is_ascii_digit())
}

/// Whether `s` starts with a digit or `\frac{digits}{digits}` (the
/// regular expression `(\d|\\frac{\d+}{\d+})`, matched at the start).
fn starts_with_number(s: &str) -> bool {
    let digit = crate::conventions::is_decimal;
    if s.starts_with(digit) {
        return true;
    }
    let Some(rest) = s.strip_prefix("\\frac{") else {
        return false;
    };
    let digits = |r: &str| -> Option<usize> {
        let n = r
            .chars()
            .take_while(|&c| digit(c))
            .map(char::len_utf8)
            .sum::<usize>();
        (n > 0).then_some(n)
    };
    let Some(n) = digits(rest) else { return false };
    let Some(rest) = rest[n..].strip_prefix("}{") else {
        return false;
    };
    let Some(n) = digits(rest) else { return false };
    rest[n..].starts_with('}')
}

/// The number of words in `s` (`len(s.split())`).
fn words(s: &str) -> usize {
    s.split_whitespace().count()
}

impl LatexPrinter<'_> {
    /// `_print_Float`.
    pub(super) fn print_float(&self, f: &Float) -> String {
        let dps = mp::prec_to_dps(f.prec());
        let s = mp::to_str(
            f.mpf(),
            dps,
            !self.s.full_prec,
            self.s.min_fixed,
            self.s.max_fixed,
            false,
        );
        let comma = self.s.decimal_separator == DecimalSeparator::Comma;
        if let Some((mant, exp)) = s.split_once('e') {
            let exp = exp.strip_prefix('+').unwrap_or(exp);
            let mant = if comma {
                mant.replace('.', "{,}")
            } else {
                mant.to_string()
            };
            return format!("{mant}{}10^{{{exp}}}", self.s.mul_symbol_numbers);
        }
        match s.as_str() {
            "+inf" => r"\infty".into(),
            "-inf" => r"- \infty".into(),
            _ if comma => s.replace('.', "{,}"),
            _ => s,
        }
    }

    /// `_print_Add(expr, order)`.
    pub fn print_add(&mut self, e: &Expr, order: Option<PrintOrder>) -> String {
        let c = e.context();
        let terms = self.terms(e, order);
        let mut tex = String::new();
        for (i, term) in terms.iter().enumerate() {
            let mut term = term.clone();
            if i > 0 {
                if c.could_extract_minus_sign(&term) {
                    tex += " - ";
                    // `-term`; of a matrix, `MatMul(-1, term).doit()`.
                    term = if bela_matrices::is_matrix(&term) {
                        bela_matrices::expressions::ops::neg(&term)
                            .unwrap_or_else(|_| c.neg_(&term))
                    } else {
                        c.neg_(&term)
                    };
                } else {
                    tex += " + ";
                }
            }
            let t = self.print(&term);
            if needs_add_brackets(&term) {
                tex += &add_parens(&t);
            } else {
                tex += &t;
            }
        }
        tex
    }

    /// `convert_args` of `_print_Mul`: the factors joined by the
    /// multiplication symbol (a visible one between two numbers).
    fn mul_args(&mut self, args: &[Expr]) -> String {
        let (sep, numbersep) = (self.s.mul_symbol.clone(), self.s.mul_symbol_numbers.clone());
        let mut tex = String::new();
        let mut last = String::new();
        for (i, term) in args.iter().enumerate() {
            let mut t = self.print(term);
            if needs_mul_brackets(term, i == 0, i + 1 == args.len()) {
                t = add_parens(&t);
            }
            if ends_in_number(&last) && starts_with_number(&t) {
                tex += &numbersep;
            } else if !tex.is_empty() {
                let unit = bela_core::dimension::units::unit_label;
                if term.has_units()
                    && (unit(term).is_some()
                        || matches!(term.node(), Node::Pow([base, _]) if unit(base).is_some()))
                {
                    tex += r"\,";
                } else {
                    tex += &sep;
                }
            }
            tex += &t;
            last = t;
        }
        tex
    }

    /// `convert` of `_print_Mul`: a product's factors in order, or any
    /// other expression printed.
    fn mul_convert(&mut self, e: &Expr) -> String {
        if !matches!(e.node(), Node::Mul(_))
            && !matches!(e.node(), Node::Compound(Compound::UnevaluatedExpr, a) if matches!(a[0].node(), Node::Mul(_)))
        {
            return self.print(e);
        }
        let mut args = if self.s.order.args_factors() {
            sympy_args(e)
        } else {
            ordered_factors(e)
        };
        let flagged = |e: &Expr, flag: u32| matches!(e.node(), Node::Compound(crate::Compound::Ext(h), _) if h.has(flag));
        args.sort_by_key(|e| {
            if flagged(e, bela_core::ext::flags::MUL_PRINT_PREFIX) {
                1
            } else if flagged(e, bela_core::ext::flags::MUL_PRINT_LAST)
                || matches!(e.node(), Node::Pow([b, _]) if flagged(b, bela_core::ext::flags::MUL_PRINT_LAST))
            {
                2
            } else {
                0
            }
        });
        self.mul_args(&args)
    }

    /// `_print_Mul` (also of a power with a negative exponent).
    pub(super) fn print_mul(&mut self, e: &Expr) -> String {
        let c = e.context();
        if matches!(e.node(), Node::Mul(_)) {
            let args = sympy_args(e);
            let exact_one = matches!(args[0].as_number(), Some(Number::Integer(i)) if i.is_one());
            if exact_one || args[1..].iter().any(is_number_class) {
                return self.mul_args(&args);
            }
        }
        let mut tex = String::new();
        let mut include_parens = false;
        let mut expr = e.clone();
        if c.could_extract_minus_sign(&expr) {
            expr = c.neg_(&expr);
            tex += "- ";
            if matches!(expr.node(), Node::Add(_))
                || matches!(expr.node(), Node::Compound(Compound::UnevaluatedExpr, a)
                    if matches!(a[0].node(), Node::Add(_))
                        || a[0].as_number().is_some_and(Number::is_negative))
            {
                tex += r"\left(";
                include_parens = true;
            }
        }
        let (numer, denom) = fraction_exact(&expr);
        let unit_inverse = c.raw_pow(&c.one(), &c.int(-1));
        let exact_one = matches!(denom.as_number(), Some(Number::Integer(i)) if i.is_one());
        if exact_one && !sympy_args(&expr).contains(&unit_inverse) {
            tex += &self.mul_convert(&expr);
        } else {
            tex += &self.print_fraction(&numer, &denom);
        }
        if include_parens {
            tex += r"\right)";
        }
        tex
    }

    /// The fraction branch of `_print_Mul`: `\frac`, a short `p / q`, or a
    /// long numerator split off (`long_frac_ratio`).
    fn print_fraction(&mut self, numer: &Expr, denom: &Expr) -> String {
        let sep = self.s.mul_symbol.clone();
        let snumer = self.mul_convert(numer);
        let sdenom = self.mul_convert(denom);
        let ldenom = words(&sdenom);
        if self.s.fold_short_frac && ldenom <= 2 && !sdenom.contains('^') {
            return if needs_mul_brackets(numer, false, false) {
                format!("\\left({snumer}\\right) / {sdenom}")
            } else {
                format!("{snumer} / {sdenom}")
            };
        }
        let Some(ratio) = self.s.long_frac_ratio else {
            return format!("\\frac{{{snumer}}}{{{sdenom}}}");
        };
        let limit = ratio * ldenom as f64;
        if words(&snumer) as f64 <= limit {
            return format!("\\frac{{{snumer}}}{{{sdenom}}}");
        }
        if needs_mul_brackets(numer, false, true) {
            return format!("\\frac{{1}}{{{sdenom}}}{sep}\\left({snumer}\\right)");
        }
        if !matches!(numer.node(), Node::Mul(_)) {
            return format!("\\frac{{1}}{{{sdenom}}}{sep}{snumer}");
        }
        let c = numer.context();
        let (mut a, mut b) = (c.one(), c.one());
        for x in sympy_args(numer) {
            let ax = c.mul_(vec![a.clone(), x.clone()]);
            let both_nc = !crate::assume::commutes(&b) && !crate::assume::commutes(&x);
            if needs_mul_brackets(&x, false, false)
                || words(&self.mul_convert(&ax)) as f64 > limit
                || both_nc
            {
                b = c.mul_(vec![b, x]);
            } else {
                a = ax;
            }
        }
        let (sa, sb) = (self.mul_convert(&a), self.mul_convert(&b));
        if needs_mul_brackets(&b, false, true) {
            format!("\\frac{{{sa}}}{{{sdenom}}}{sep}\\left({sb}\\right)")
        } else {
            format!("\\frac{{{sa}}}{{{sdenom}}}{sep}{sb}")
        }
    }

    /// `_print_Pow`.
    pub(super) fn print_pow(&mut self, e: &Expr, b: &Expr, x: &Expr) -> String {
        if let Some((p, q)) = x.as_number().and_then(rational_parts) {
            let p_abs_one = p.abs().is_one();
            if p_abs_one && !q.is_one() && self.s.root_notation {
                let base = self.print(b);
                let tex = if q == Integer::Small(2) {
                    format!("\\sqrt{{{base}}}")
                } else if self.s.itex {
                    format!("\\root{{{q}}}{{{base}}}")
                } else {
                    format!("\\sqrt[{q}]{{{base}}}")
                };
                return if p.is_negative() {
                    format!("\\frac{{1}}{{{tex}}}")
                } else {
                    tex
                };
            }
            if self.s.fold_frac_powers && !q.is_one() {
                let mut base = self.parenthesize(b, POW);
                if matches!(b.node(), Node::Symbol(_)) {
                    base = self.parenthesize_super(&base);
                }
                if is_function(b) {
                    return self.print_exp(b, Some(&format!("{p}/{q}")));
                }
                return format!("{base}^{{{p}/{q}}}");
            }
            if p.is_negative() && crate::assume::commutes(b) {
                if let Some(n) = b.as_number()
                    && n.is_one()
                {
                    // `"%s^{%s}" % (expr.base, expr.exp)`, with `str`.
                    return format!(
                        "{}^{{{}}}",
                        crate::display::to_str(b),
                        crate::display::to_str(x)
                    );
                }
                if let Some((bp, bq)) = b.as_number().and_then(rational_parts)
                    && bp.mul(&bq) == bq.abs()
                {
                    if x.as_number().is_some_and(Number::is_minus_one) {
                        return format!("\\frac{{1}}{{\\frac{{{bp}}}{{{bq}}}}}");
                    }
                    let c = e.context();
                    let ax = crate::display::to_str(&c.neg_(x));
                    return format!("\\frac{{1}}{{(\\frac{{{bp}}}{{{bq}}})^{{{ax}}}}}");
                }
                if x.as_number().is_some_and(Number::is_minus_one) {
                    if self.s.fold_short_frac {
                        let base = self.parenthesize(b, POW);
                        return format!("1 / {base}");
                    }
                    let base = self.print(b);
                    return format!("\\frac{{1}}{{{base}}}");
                }
                // Format the positive power without evaluating its base.
                // Sending this back through Mul can recreate the same
                // unevaluated negative power and recurse indefinitely.
                let exponent = self.print(&e.context().neg_(x));
                let denominator = if is_function(b) {
                    self.print_exp(b, Some(&exponent))
                } else {
                    let base = self.power_base(b);
                    format!("{base}^{{{exponent}}}")
                };
                return format!("\\frac{{1}}{{{denominator}}}");
            }
        }
        if is_function(b) {
            let ex = self.print(x);
            return self.print_exp(b, Some(&ex));
        }
        let ex = self.print(x);
        format!("{}^{{{ex}}}", self.power_base(b))
    }

    /// The base of `_helper_print_standard_power`: parenthesized as a
    /// power's operand, a superscripted symbol protected, a float braced.
    pub(super) fn power_base(&mut self, b: &Expr) -> String {
        let base = self.parenthesize(b, POW);
        match b.node() {
            Node::Symbol(_) => self.parenthesize_super(&base),
            Node::Number(Number::Float(_)) => format!("{{{base}}}"),
            Node::Compound(crate::expr::Compound::Derivative, _)
                if [r"\left(\dot", r"\left(\ddot", r"\left(\dddot"]
                    .iter()
                    .any(|prefix| base.starts_with(prefix))
                    && base.ends_with(r"\right)") =>
            {
                base[6..base.len() - 7].to_owned()
            }
            _ => base,
        }
    }
}

/// `(p, q)` of an Integer or Rational.
fn rational_parts(n: &Number) -> Option<(Integer, Integer)> {
    match n {
        Number::Integer(_) | Number::Rational(_) => n.as_fraction(),
        Number::Float(_) => None,
    }
}

/// `fraction(e, exact=True)`: the numerator and denominator of a product,
/// built unevaluated.
pub(super) fn fraction_exact(e: &Expr) -> (Expr, Expr) {
    let c = e.context();
    let (mut numer, mut denom) = (Vec::new(), Vec::new());
    for term in c.make_mul_args(e) {
        let pow_like = matches!(term.node(), Node::Pow(_) | Node::Func(crate::Func::Exp, _));
        if pow_like && crate::assume::commutes(&term) {
            let (b, ex) = c.as_base_exp(&term);
            if crate::assume::facts(&ex).negative() == Some(true) {
                if ex
                    .as_number()
                    .is_some_and(|n| n.is_minus_one() && n.is_exact())
                {
                    denom.push(b);
                } else if crate::assume::is_number(&ex) {
                    denom.push(c.pow_(&b, &c.neg_(&ex)));
                } else {
                    numer.push(term);
                }
            } else {
                numer.push(term);
            }
        } else if let Some(Number::Rational(r)) = term.as_number() {
            if !r.numer().is_one() {
                numer.push(c.number(Number::Integer(r.numer().clone())));
            }
            denom.push(c.number(Number::Integer(r.denom().clone())));
        } else {
            numer.push(term);
        }
    }
    let mul = |v: Vec<Expr>| c.mul_unevaluated(v).unwrap_or_else(|_| c.one());
    (mul(numer), mul(denom))
}
