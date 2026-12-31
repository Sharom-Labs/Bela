//! `nsimplify` and `_real_to_rational` from `sympy/simplify/simplify.py`.
//!
//! `nsimplify` of a number evaluates it to 30 digits and asks mpmath's
//! `identify` (ported in `bela_mp::identification`) for a formula, which
//! SymPy then parses with `sympify`: [`Context::parse_identified`] parses
//! the same strings with Python's operator precedence and SymPy's
//! evaluation. Constants whose printed form the parser can't read raise
//! `NotImplementedError`.
#[allow(unused_imports)]
use crate::prelude::*;

use bela_mp::identification as ident;
use bela_mp::mpf::{self as mp, MpError, Rnd};
use bela_mp::{Mpf, elefun as ef};
use num_bigint::BigInt;
use num_traits::{One, Zero};

use crate::Result;
use crate::assume::facts;
use crate::build::evalf::{Chop, EvalfError, EvalfOptions};
use crate::error::Error;
use crate::expr::{Context, Expr, Func, Node, Special};
use crate::number::{Float, Integer, Number};
use crate::traverse::post_order;

fn unsupported(m: &str) -> Error {
    Error::Unsupported(format!("nsimplify: {m}"))
}

fn evalf_err(e: EvalfError) -> Error {
    match e {
        EvalfError::PrecisionExhausted(m) | EvalfError::NotImplemented(m) => Error::Unsupported(m),
        EvalfError::Value(m) => Error::InvalidArgument(m),
        EvalfError::Type(m) => Error::Type(m),
        EvalfError::Unsupported(m) => Error::Unsupported(m),
    }
}

pub use crate::build::simplification_options::NsimplifyOpts;

/// A failure inside `nsimplify_real`: SymPy's `ValueError` (caught by
/// `nsimplify`), or an error that propagates.
pub(crate) enum RealFail {
    Value,
    Err(Error),
}

impl From<Error> for RealFail {
    fn from(e: Error) -> RealFail {
        RealFail::Err(e)
    }
}

fn mp_fail(e: MpError) -> RealFail {
    match e {
        MpError::Value(_) => RealFail::Value,
        MpError::Type(message) => RealFail::Err(Error::Type(message.into())),
        MpError::UnboundLocal(message) => RealFail::Err(Error::UnboundLocal(message.into())),
        MpError::NoConvergence(message) => RealFail::Err(Error::NoConvergence(message.into())),
        MpError::Memory => RealFail::Err(crate::Error::Memory),
        MpError::Overflow => {
            RealFail::Err(crate::Error::Overflow("too many digits in integer".into()))
        }
        MpError::OverflowMessage(message) => RealFail::Err(crate::Error::Overflow(message.into())),
        MpError::ShiftOverflow => RealFail::Err(crate::Error::ShiftOverflow),
        MpError::ZeroDivision => RealFail::Err(Error::ZeroDivision(String::new())),
        MpError::ZeroDivisionMessage(message) => RealFail::Err(Error::ZeroDivision(message.into())),
        MpError::ComplexResult => RealFail::Err(unsupported("complex value inside identify")),
    }
}

pub use bela_ntheory::rational::limit_denominator;

/// `Rational(s)` for a decimal string such as `"1.25"` or `"-3.0e-5"`.
fn rational_from_decimal(s: &str) -> Option<(BigInt, BigInt)> {
    let (mant, exp) = match s.find(['e', 'E']) {
        Some(i) => (&s[..i], s[i + 1..].parse::<i64>().ok()?),
        None => (s, 0),
    };
    let (neg, mant) = match mant.strip_prefix('-') {
        Some(m) => (true, m),
        None => (false, mant.strip_prefix('+').unwrap_or(mant)),
    };
    let (ip, fp) = match mant.find('.') {
        Some(i) => (&mant[..i], &mant[i + 1..]),
        None => (mant, ""),
    };
    if ip.is_empty() && fp.is_empty() {
        return None;
    }
    let digits = format!("{ip}{fp}");
    let mut num: BigInt = if digits.is_empty() {
        BigInt::zero()
    } else {
        digits.parse().ok()?
    };
    if neg {
        num = -num;
    }
    let e = exp - fp.len() as i64;
    let ten = BigInt::from(10);
    Some(if e >= 0 {
        (num * num_traits::pow(ten, e as usize), BigInt::one())
    } else {
        (num, num_traits::pow(ten, (-e) as usize))
    })
}

/// A token of an `identify` formula.
#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Int(BigInt),
    Name(String),
    Op(&'static str),
}

fn tokenize(s: &str) -> Option<Vec<Tok>> {
    let b = s.as_bytes();
    let mut out = vec![];
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        if c == b' ' {
            i += 1;
        } else if c.is_ascii_digit() {
            let j = i + b[i..].iter().take_while(|c| c.is_ascii_digit()).count();
            if j < b.len() && (b[j] == b'.' || b[j].is_ascii_alphabetic() || b[j] == b'_') {
                return None;
            }
            out.push(Tok::Int(s[i..j].parse().ok()?));
            i = j;
        } else if c.is_ascii_alphabetic() || c == b'_' {
            let j = i + b[i..]
                .iter()
                .take_while(|c| c.is_ascii_alphanumeric() || **c == b'_')
                .count();
            out.push(Tok::Name(s[i..j].to_string()));
            i = j;
        } else if s[i..].starts_with("**") {
            out.push(Tok::Op("**"));
            i += 2;
        } else {
            let op = match c {
                b'+' => "+",
                b'-' => "-",
                b'*' => "*",
                b'/' => "/",
                b'(' => "(",
                b')' => ")",
                _ => return None,
            };
            out.push(Tok::Op(op));
            i += 1;
        }
    }
    Some(out)
}

/// A recursive-descent parser for Python's arithmetic grammar, building
/// with SymPy's operators (what `sympify` of the string evaluates).
struct Parser<'a> {
    c: &'a Context,
    toks: Vec<Tok>,
    pos: usize,
}

impl Parser<'_> {
    fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.pos)
    }

    fn eat(&mut self, op: &str) -> bool {
        if matches!(self.peek(), Some(Tok::Op(o)) if *o == op) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    fn expr(&mut self) -> Option<Expr> {
        let mut a = self.term()?;
        loop {
            if self.eat("+") {
                let b = self.term()?;
                a = self.c.add_(vec![a, b]);
            } else if self.eat("-") {
                let b = self.term()?;
                a = self.c.sub_(&a, &b);
            } else {
                return Some(a);
            }
        }
    }

    fn term(&mut self) -> Option<Expr> {
        let mut a = self.factor()?;
        loop {
            if self.eat("*") {
                let b = self.factor()?;
                a = self.c.mul_(vec![a, b]);
            } else if self.eat("/") {
                let b = self.factor()?;
                a = self.c.div_(&a, &b);
            } else {
                return Some(a);
            }
        }
    }

    fn factor(&mut self) -> Option<Expr> {
        if self.eat("-") {
            let a = self.factor()?;
            return Some(self.c.neg_(&a));
        }
        if self.eat("+") {
            return self.factor();
        }
        let base = self.primary()?;
        if self.eat("**") {
            let e = self.factor()?;
            return Some(self.c.pow_(&base, &e));
        }
        Some(base)
    }

    fn primary(&mut self) -> Option<Expr> {
        let t = self.peek()?.clone();
        self.pos += 1;
        match t {
            Tok::Int(n) => Some(self.c.number(Number::Integer(Integer::from_big(n)))),
            Tok::Op("(") => {
                let e = self.expr()?;
                self.eat(")").then_some(e)
            }
            Tok::Op(_) => None,
            Tok::Name(name) => {
                if self.eat("(") {
                    let arg = self.expr()?;
                    if !self.eat(")") {
                        return None;
                    }
                    if name == "sqrt" {
                        return Some(self.c.pow_(&arg, &self.c.half()));
                    }
                    let f = Func::from_name(&name)?;
                    (f.arity() == 1).then(|| self.c.func_(f, vec![arg]))
                } else {
                    let s = Special::from_name(&name)?;
                    (!s.is_boolean()).then(|| self.c.special(s))
                }
            }
        }
    }
}

#[cfg(test)]
#[path = "nsimplify/tests.rs"]
mod tests;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait NsimplifyContext {
    /// `nsimplify(expr, constants, tolerance, full, rational,
    /// rational_conversion)`.
    fn nsimplify_run(&self, expr: &Expr, opts: &NsimplifyOpts) -> Result<Expr>;
}

impl NsimplifyContext for crate::Context {
    fn nsimplify_run(&self, expr: &Expr, opts: &NsimplifyOpts) -> Result<Expr> {
        self.check(expr)?;
        self.check_all(&opts.constants)?;
        if let Some(Number::Integer(_)) = expr.as_number() {
            return Ok(expr.clone());
        }
        // `as_int(expr)` raises `ValueError('%s is not an integer' % (n,))`
        // (caught): formatting the message prints `expr`, whose other
        // errors (e.g. from `complex()` of a term) propagate.
        let previous = crate::build::take_deferred_error();
        let printed = crate::display::text::check_str(expr);
        let deferred = crate::build::take_deferred_error();
        if let Some(error) = previous {
            crate::build::defer_error(error);
        }
        match printed.and_then(|()| deferred.map_or(Ok(()), Err)) {
            Ok(())
            | Err(Error::Type(_) | Error::InvalidArgument(_) | Error::RelationalTruth(_)) => {}
            Err(e) => return Err(e),
        }
        if matches!(
            expr.node(),
            Node::Special(Special::Infinity | Special::NegativeInfinity)
        ) {
            return Ok(expr.clone());
        }
        if opts.rational == Some(true) || !self.free_symbols(expr).is_empty() {
            return self.real_to_rational(expr, opts.tolerance, opts.exact);
        }
        let tolerance = match opts.tolerance {
            Some(t) => t,
            None => {
                let d = Self::float_atoms(expr)
                    .iter()
                    .map(|f| mp::prec_to_dps(Self::float_of(f).prec()))
                    .fold(15, i64::min);
                10f64.powf(-(d as f64))
            }
        };
        let prec = 30;
        let bprec = 99;
        let mut constants: Vec<(String, Mpf)> = vec![];
        for c in &opts.constants {
            let v = self
                .evalf(c, prec, &EvalfOptions::default())
                .map_err(evalf_err)?;
            let Some(Number::Float(_)) = v.as_number() else {
                return Err(Error::InvalidArgument(
                    "constants must be real-valued".into(),
                ));
            };
            let name = c.to_string();
            let m = v.as_number().unwrap().to_mpf(bprec);
            match constants.iter_mut().find(|(n, _)| *n == name) {
                Some(slot) => slot.1 = m,
                None => constants.push((name, m)),
            }
        }
        // The identification path evaluates and chops at 30 decimal digits.
        // For a tighter explicit budget it can erase a meaningful component
        // before PSLQ ever sees it (and extreme tolerances underflow PSLQ's
        // fixed-point scale). Decline recognition at unsupported precision.
        if opts.tolerance.is_some_and(|t| t > 0.0 && t < 1e-30) {
            return Ok(expr.clone());
        }
        let eo = EvalfOptions {
            chop: Chop::On,
            ..EvalfOptions::default()
        };
        let exprval = self.evalf(expr, prec, &eo).map_err(evalf_err)?;
        let (re, im) = self.as_real_imag_full(&exprval, true);
        let is_num = |e: &Expr| {
            e.as_number().is_some()
                || matches!(
                    e.node(),
                    Node::Special(
                        Special::Infinity
                            | Special::NegativeInfinity
                            | Special::NaN
                            | Special::ComplexInfinity
                    )
                )
        };
        if !(is_num(&re) && is_num(&im)) {
            return Ok(expr.clone());
        }
        if re.as_number().is_none() || im.as_number().is_none() {
            // mpmath can't identify an infinity or nan (ValueError).
            if opts.rational.is_none() {
                return self.real_to_rational(expr, None, opts.exact);
            }
            return Ok(expr.clone());
        }
        let real = |x: &Expr| -> std::result::Result<Expr, RealFail> {
            self.nsimplify_real(x, tolerance, opts.full, &constants, bprec)
        };
        let parts = (|| -> std::result::Result<(Expr, Expr), RealFail> {
            let re2 = if re.is_zero() || Self::is_zero_number(&re) {
                re.clone()
            } else {
                real(&re)?
            };
            let im2 = if im.is_zero() || Self::is_zero_number(&im) {
                im.clone()
            } else {
                real(&im)?
            };
            Ok((re2, im2))
        })();
        let (re, im) = match parts {
            Ok(p) => p,
            Err(RealFail::Err(e)) => return Err(e),
            Err(RealFail::Value) => {
                if opts.rational.is_none() {
                    return self.real_to_rational(expr, None, opts.exact);
                }
                return Ok(expr.clone());
            }
        };
        let rv = self.add_(vec![
            re,
            self.mul_(vec![im, self.special(Special::ImaginaryUnit)]),
        ]);
        if rv != *expr || opts.rational == Some(false) {
            return Ok(rv);
        }
        self.real_to_rational(expr, None, opts.exact)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait NsimplifyContextInternal {
    /// `sympify(s)` for a formula from mpmath's `identify`.
    fn parse_identified(&self, s: &str) -> Result<Expr>;
    fn float_atoms(e: &Expr) -> Vec<Expr>;
    fn float_of(e: &Expr) -> &Float;
    fn rational_of_float(&self, f: &Float) -> Option<Expr>;
    fn is_zero_number(e: &Expr) -> bool;
    /// `nsimplify_real(x)` inside `nsimplify`.
    fn nsimplify_real(
        &self,
        x: &Expr,
        tolerance: f64,
        full: bool,
        constants: &[(String, Mpf)],
        bprec: i64,
    ) -> std::result::Result<Expr, RealFail>;
    /// `expr` with the rational degree of an orthogonal polynomial already in
    /// place where a symbolic one would reflect the argument: `(-1)**n` does
    /// that for an integer degree only.
    fn exact_orthogonal_degrees(
        &self,
        expr: &Expr,
        rationals: &crate::hash::ExprMap<Expr>,
    ) -> Result<Expr>;
    /// `_real_to_rational(expr, tolerance, rational_conversion)`.
    fn real_to_rational(&self, expr: &Expr, tolerance: Option<f64>, exact: bool) -> Result<Expr>;
}

impl NsimplifyContextInternal for crate::Context {
    fn parse_identified(&self, s: &str) -> Result<Expr> {
        let fail = || unsupported(&format!("cannot parse the formula {s:?}"));
        let toks = tokenize(s).ok_or_else(fail)?;
        let mut p = Parser {
            c: self,
            toks,
            pos: 0,
        };
        let e = p.expr().ok_or_else(fail)?;
        if p.pos != p.toks.len() {
            return Err(fail());
        }
        Ok(e)
    }
    fn float_atoms(e: &Expr) -> Vec<Expr> {
        let mut seen = crate::hash::ExprSet::default();
        post_order(std::slice::from_ref(e))
            .into_iter()
            .filter(|n| matches!(n.as_number(), Some(Number::Float(_))))
            .filter(|n| seen.insert(n.clone()))
            .collect()
    }
    fn float_of(e: &Expr) -> &Float {
        match e.as_number() {
            Some(Number::Float(f)) => f,
            _ => unreachable!("a Float"),
        }
    }
    fn rational_of_float(&self, f: &Float) -> Option<Expr> {
        f.to_big_rational()
            .map(|r| self.number(Number::from_big_rational(r)))
    }
    fn is_zero_number(e: &Expr) -> bool {
        e.as_number().is_some_and(Number::is_zero)
    }
    fn nsimplify_real(
        &self,
        x: &Expr,
        tolerance: f64,
        full: bool,
        constants: &[(String, Mpf)],
        bprec: i64,
    ) -> std::result::Result<Expr, RealFail> {
        let n = x.as_number().expect("a number");
        if n.exact_value().is_none() {
            // Too large or too small to be recognized.
            return Err(RealFail::Value);
        }
        // `x._to_mpmath(bprec)`: an Integer stays a Python int.
        let xv = match n {
            Number::Integer(i) => mp::from_int(i.to_big(), 0, Rnd::Nearest),
            _ => n.to_mpf(bprec),
        };
        if !(tolerance != 0.0 || full) {
            let rat = ident::pslq_default(&[xv.clone(), Mpf::one()], 53, None).map_err(mp_fail)?;
            if let Some(rat) = rat {
                let q = Integer::from_big(rat[0].clone());
                if q.is_zero() {
                    return Err(RealFail::Err(unsupported("a zero denominator")));
                }
                let p = Integer::from_big(-rat[1].clone());
                return Ok(self.number(Number::rational(p, q).expect("nonzero")));
            }
        }
        let prec = mp::dps_to_prec(30);
        let tol = mp::from_float(tolerance, 53, Rnd::Down);
        let found =
            ident::identify(&xv, constants, Some(&tol), 1000, full, prec).map_err(mp_fail)?;
        let Some(s) = found.first() else {
            return Err(RealFail::Value);
        };
        let expr = self.parse_identified(s)?;
        if !n.is_zero() && expr.is_zero() {
            return Err(RealFail::Value);
        }
        if facts(&expr).finite() == Some(false) && !xv.is_inf() && !xv.is_ninf() {
            return Err(RealFail::Value);
        }
        Ok(expr)
    }
    fn exact_orthogonal_degrees(
        &self,
        expr: &Expr,
        rationals: &crate::hash::ExprMap<Expr>,
    ) -> Result<Expr> {
        let mut out = expr.clone();
        // Each step removes a Float degree.
        while let Some((from, to)) = post_order(std::slice::from_ref(&out)).iter().find_map(|e| {
            let Node::Func(
                f @ (Func::Jacobi
                | Func::Gegenbauer
                | Func::ChebyshevU
                | Func::Legendre
                | Func::Hermite
                | Func::HermiteProb),
                args,
            ) = e.node()
            else {
                return None;
            };
            let degree = rationals.get(&args[0])?;
            (facts(degree).integer() == Some(false) && self.could_extract_minus_sign(args.last()?))
                .then(|| {
                    let mut args = args.to_vec();
                    args[0] = degree.clone();
                    (e.clone(), (*f, args))
                })
        }) {
            let to = self.func(to.0, &to.1)?;
            out = self.xreplace1(&out, &from, &to);
        }
        Ok(out)
    }
    fn real_to_rational(&self, expr: &Expr, tolerance: Option<f64>, exact: bool) -> Result<Expr> {
        let reduce_num = match tolerance {
            Some(t) if t < 1.0 => {
                if t == 0.0 {
                    return Err(Error::ZeroDivision("division by zero".into()));
                }
                let v = (1.0 / t).ceil();
                Some(BigInt::from(v as i128))
            }
            _ => None,
        };
        let mut reps = crate::hash::ExprMap::default();
        for fl in Self::float_atoms(expr) {
            let f = Self::float_of(&fl).clone();
            // A Float whose rational is too large to store stays as it is.
            let Some(value) = self.rational_of_float(&f) else {
                continue;
            };
            let r = if let Some(rn) = &reduce_num {
                let q = value
                    .as_number()
                    .and_then(Number::exact_value)
                    .expect("exact");
                let (p, q) = limit_denominator(q.numer(), q.denom(), rn);
                self.number(Number::from_big_rational(num_rational::BigRational::new(
                    p, q,
                )))
            } else if let Some(t) = tolerance {
                // Rational(tolerance*round(fl/tolerance)).limit_denominator(int(tolerance))
                let m = t * (f.value() / t).round_ties_even();
                let q = match num_rational::BigRational::from_float(m) {
                    Some(q) => q,
                    None => return Err(unsupported("rational conversion of a non-finite value")),
                };
                let (p, q) =
                    limit_denominator(q.numer(), q.denom(), &BigInt::from(t.trunc() as i128));
                self.number(Number::from_big_rational(num_rational::BigRational::new(
                    p, q,
                )))
            } else if exact {
                value
            } else {
                let r = self.nsimplify(
                    &fl,
                    &NsimplifyOpts {
                        rational: Some(false),
                        ..NsimplifyOpts::default()
                    },
                )?;
                if !f.is_zero() && r.is_zero() {
                    value
                } else if matches!(
                    r.as_number(),
                    Some(Number::Integer(_) | Number::Rational(_))
                ) {
                    r
                } else if f.is_zero() {
                    self.zero()
                } else {
                    let neg = f.is_negative();
                    let fl = if neg { self.neg_(&fl) } else { fl.clone() };
                    let m = Self::float_of(&fl).mpf().clone();
                    let lf = ef::mpf_log(&m, 53, Rnd::Nearest)
                        .map_err(|_| unsupported("log of the Float"))?;
                    let l10 = ef::mpf_log(&Mpf::ten(), 53, Rnd::Nearest).expect("log 10");
                    let q = mp::mpf_div(&lf, &l10, 53, Rnd::Nearest).expect("nonzero");
                    let k = mp::to_int(&q, None).expect("finite");
                    let d = self.pow_(
                        &self.int(10),
                        &self.number(Number::Integer(Integer::from_big(k))),
                    );
                    let s = self.div_(&fl, &d).to_string();
                    let (p, q) = rational_from_decimal(&s)
                        .ok_or_else(|| unsupported(&format!("Rational({s:?})")))?;
                    let r = self.number(Number::from_big_rational(num_rational::BigRational::new(
                        p, q,
                    )));
                    let r = if neg { self.neg_(&r) } else { r };
                    self.mul_(vec![r, d])
                }
            };
            reps.insert(fl, r);
        }
        // _real_to_rational uses subs(..., simultaneous=True), not a
        // literal xreplace. The symbolic placeholders can trigger eval
        // before their rational values are installed (e.g. T_n(0)).
        let expr = &self.exact_orthogonal_degrees(expr, &reps)?;
        let mut atoms: Vec<_> = reps.keys().cloned().collect();
        crate::order::ordered(&mut atoms);
        let pairs: Vec<_> = atoms
            .into_iter()
            .map(|old| {
                let new = reps.remove(&old).expect("a Float replacement");
                (old, new)
            })
            .collect();
        self.subs_simultaneous_pairs(expr, &pairs)
    }
}
