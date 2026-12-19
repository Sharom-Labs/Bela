//! Formulas: the densities, distribution functions and parameter checks
//! of the distributions, written as SymPy writes them and built with
//! SymPy's evaluation.
//!
//! A formula is an expression in Python syntax over SymPy names: numbers
//! (integers, their quotients being `Rational`s as `S(1)/2` is), the
//! operators `+ - * / **`, comparisons, `&`, `|`, `~`, tuples, the
//! constants (`pi`, `I`, `oo`, `E`, `nan`, `True`, ...), the functions of
//! [`Func`] by SymPy name and a few constructors (`Piecewise`, `Eq`,
//! `Interval`, `hyper`, `Sum`, `Lambda`, ...). Other names are looked up in
//! an environment: the distribution's parameters and the variable. Each
//! operation builds its result as the SymPy operator does
//! ([`Context::add`], [`Context::mul`], ...), so a formula evaluates to
//! what SymPy's own code builds.
#[allow(unused_imports)]
use crate::prelude::*;
#[allow(unused_imports)]
use bela_matrix::prelude::*;
use bela_sets::prelude::RootContext as _;
#[allow(unused_imports)]
use bela_sets::prelude::*;

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use crate::error::{Error, Result};
use crate::expr::{Compound, Context, Expr, Func, Special};
use crate::number::Integer;
use bela_matrices::expressions as mx;

#[derive(Debug, Clone)]
enum Ast {
    Int(Integer),
    Float(f64),
    Name(String),
    Call(String, Vec<Ast>),
    Tuple(Vec<Ast>),
    Bin(char, Box<Ast>, Box<Ast>),
    Pow(Box<Ast>, Box<Ast>),
    Neg(Box<Ast>),
    Not(Box<Ast>),
    Cmp(Compound, Box<Ast>, Box<Ast>),
}

/// A formula, parsed on first use.
#[derive(Clone, Copy)]
pub(crate) struct Formula {
    src: &'static str,
}

/// The parsed formulas, by source address and length. Two slices can start
/// at the same address, and neither component can be packed portably.
type Parsed = HashMap<(usize, usize), &'static Ast>;
static PARSED: OnceLock<Mutex<Parsed>> = OnceLock::new();

impl Formula {
    pub(crate) const fn new(src: &'static str) -> Formula {
        Formula { src }
    }

    fn ast(&self) -> &'static Ast {
        let map = PARSED.get_or_init(Default::default);
        let key = (self.src.as_ptr() as usize, self.src.len());
        if let Some(a) = map.lock().expect("formula cache").get(&key) {
            return a;
        }
        let ast: &'static Ast = Box::leak(Box::new(
            Parser::new(self.src)
                .parse()
                .unwrap_or_else(|e| panic!("bad formula {:?}: {e}", self.src)),
        ));
        map.lock().expect("formula cache").insert(key, ast);
        ast
    }

    /// The value of the formula, its other names bound by `env`.
    #[cfg(test)]
    pub(crate) fn eval(&self, c: &Context, env: &[(&str, Expr)]) -> Result<Expr> {
        eval(c, self.ast(), &|n| {
            env.iter().find(|(k, _)| *k == n).map(|(_, v)| v.clone())
        })
    }

    /// The value of the formula, its other names looked up by `env`.
    pub(crate) fn eval_with(&self, c: &Context, env: &Env<'_>) -> Result<Expr> {
        eval(c, self.ast(), env)
    }

    /// The source, as written.
    pub(crate) fn src(&self) -> &'static str {
        self.src
    }
}

/// A lookup of the names a formula doesn't know.
pub(crate) type Env<'a> = dyn Fn(&str) -> Option<Expr> + 'a;

/// The value of a three-valued fact in a check: `true`, `false`, or the
/// atom `None` for unknown.
pub(crate) fn fuzzy_value(c: &Context, v: Option<bool>) -> Expr {
    match v {
        Some(b) => c.boolean(b),
        None => c.str_atom("None"),
    }
}

/// `fuzzy_bool(x)`: `True`, `False`, or `None` for anything else.
pub(crate) fn fuzzy_bool(e: &Expr) -> Option<bool> {
    match e.node() {
        crate::Node::Special(Special::True) => Some(true),
        crate::Node::Special(Special::False) => Some(false),
        _ => None,
    }
}

/// Evaluate a formula given as a string (parsed every time).
pub(crate) fn eval_str(c: &Context, src: &str, env: &[(&str, Expr)]) -> Result<Expr> {
    let ast = Parser::new(src)
        .parse()
        .map_err(|e| Error::InvalidArgument(format!("bad formula {src:?}: {e}")))?;
    eval(c, &ast, &|n| {
        env.iter().find(|(k, _)| *k == n).map(|(_, v)| v.clone())
    })
}

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Int(String),
    Float(String),
    Name(String),
    Op(&'static str),
}

struct Parser {
    toks: Vec<Tok>,
    pos: usize,
}

const OPS: [&str; 18] = [
    "**", "<=", ">=", "==", "!=", "+", "-", "*", "/", "(", ")", ",", "<", ">", "&", "|", "~", ".",
];

impl Parser {
    fn new(src: &str) -> Parser {
        let mut toks = vec![];
        let b = src.as_bytes();
        let mut i = 0;
        while i < b.len() {
            let ch = b[i] as char;
            if ch.is_whitespace() {
                i += 1;
            } else if ch.is_ascii_digit() {
                let s = i;
                while i < b.len() && (b[i] as char).is_ascii_digit() {
                    i += 1;
                }
                if i + 1 < b.len() && b[i] == b'.' && (b[i + 1] as char).is_ascii_digit() {
                    i += 1;
                    while i < b.len() && (b[i] as char).is_ascii_digit() {
                        i += 1;
                    }
                    toks.push(Tok::Float(src[s..i].to_string()));
                } else {
                    toks.push(Tok::Int(src[s..i].to_string()));
                }
            } else if ch.is_alphabetic() || ch == '_' {
                let s = i;
                while i < b.len() && ((b[i] as char).is_alphanumeric() || b[i] == b'_') {
                    i += 1;
                }
                toks.push(Tok::Name(src[s..i].to_string()));
            } else {
                let op = OPS
                    .iter()
                    .find(|o| src[i..].starts_with(**o))
                    .unwrap_or_else(|| panic!("bad character {ch:?} in formula {src:?}"));
                toks.push(Tok::Op(op));
                i += op.len();
            }
        }
        Parser { toks, pos: 0 }
    }

    fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.pos)
    }

    fn eat(&mut self, op: &str) -> bool {
        if self.peek() == Some(&Tok::Op(OPS.iter().find(|o| **o == op).unwrap())) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    fn expect(&mut self, op: &str) -> std::result::Result<(), String> {
        if self.eat(op) {
            Ok(())
        } else {
            Err(format!("expected {op:?} at token {}", self.pos))
        }
    }

    fn parse(mut self) -> std::result::Result<Ast, String> {
        let e = self.or()?;
        if self.pos != self.toks.len() {
            return Err(format!("trailing input at token {}", self.pos));
        }
        Ok(e)
    }

    fn or(&mut self) -> std::result::Result<Ast, String> {
        let mut l = self.and()?;
        while self.eat("|") {
            let r = self.and()?;
            l = Ast::Bin('|', Box::new(l), Box::new(r));
        }
        Ok(l)
    }

    fn and(&mut self) -> std::result::Result<Ast, String> {
        let mut l = self.not()?;
        while self.eat("&") {
            let r = self.not()?;
            l = Ast::Bin('&', Box::new(l), Box::new(r));
        }
        Ok(l)
    }

    fn not(&mut self) -> std::result::Result<Ast, String> {
        if self.eat("~") {
            return Ok(Ast::Not(Box::new(self.not()?)));
        }
        self.cmp()
    }

    fn cmp(&mut self) -> std::result::Result<Ast, String> {
        let l = self.arith()?;
        for (op, k) in [
            ("<=", Compound::LessThan),
            (">=", Compound::GreaterThan),
            ("<", Compound::StrictLessThan),
            (">", Compound::StrictGreaterThan),
        ] {
            if self.eat(op) {
                let r = self.arith()?;
                return Ok(Ast::Cmp(k, Box::new(l), Box::new(r)));
            }
        }
        Ok(l)
    }

    fn arith(&mut self) -> std::result::Result<Ast, String> {
        let mut l = self.term()?;
        loop {
            if self.eat("+") {
                l = Ast::Bin('+', Box::new(l), Box::new(self.term()?));
            } else if self.eat("-") {
                l = Ast::Bin('-', Box::new(l), Box::new(self.term()?));
            } else {
                return Ok(l);
            }
        }
    }

    fn term(&mut self) -> std::result::Result<Ast, String> {
        let mut l = self.unary()?;
        loop {
            if self.eat("*") {
                l = Ast::Bin('*', Box::new(l), Box::new(self.unary()?));
            } else if self.eat("/") {
                l = Ast::Bin('/', Box::new(l), Box::new(self.unary()?));
            } else {
                return Ok(l);
            }
        }
    }

    fn unary(&mut self) -> std::result::Result<Ast, String> {
        if self.eat("-") {
            return Ok(Ast::Neg(Box::new(self.unary()?)));
        }
        if self.eat("+") {
            return self.unary();
        }
        self.power()
    }

    fn power(&mut self) -> std::result::Result<Ast, String> {
        let base = self.atom()?;
        if self.eat("**") {
            let exp = self.unary()?;
            return Ok(Ast::Pow(Box::new(base), Box::new(exp)));
        }
        Ok(base)
    }

    fn atom(&mut self) -> std::result::Result<Ast, String> {
        match self.peek().cloned() {
            Some(Tok::Int(s)) => {
                self.pos += 1;
                Ok(Ast::Int(s.parse::<Integer>().map_err(|_| "bad integer")?))
            }
            Some(Tok::Float(s)) => {
                self.pos += 1;
                Ok(Ast::Float(s.parse::<f64>().map_err(|_| "bad float")?))
            }
            Some(Tok::Name(mut n)) => {
                self.pos += 1;
                // Dotted names: `S.Half`, `Interval.open`.
                while self.eat(".") {
                    match self.peek().cloned() {
                        Some(Tok::Name(m)) => {
                            self.pos += 1;
                            n = format!("{n}.{m}");
                        }
                        _ => return Err("expected a name after '.'".into()),
                    }
                }
                if self.eat("(") {
                    let args = self.items(")")?;
                    return Ok(Ast::Call(n, args));
                }
                Ok(Ast::Name(n))
            }
            Some(Tok::Op("(")) => {
                self.pos += 1;
                if self.eat(")") {
                    return Ok(Ast::Tuple(vec![]));
                }
                let first = self.or()?;
                if self.eat(")") {
                    return Ok(first);
                }
                self.expect(",")?;
                let mut items = vec![first];
                items.extend(self.items(")")?);
                Ok(Ast::Tuple(items))
            }
            t => Err(format!("unexpected token {t:?}")),
        }
    }

    /// Comma-separated items up to `close` (a trailing comma allowed).
    fn items(&mut self, close: &str) -> std::result::Result<Vec<Ast>, String> {
        let mut v = vec![];
        loop {
            if self.eat(close) {
                return Ok(v);
            }
            v.push(self.or()?);
            if !self.eat(",") {
                self.expect(close)?;
                return Ok(v);
            }
        }
    }
}

fn constant(c: &Context, n: &str) -> Option<Expr> {
    Some(match n {
        "pi" => c.special(Special::Pi),
        "I" => c.special(Special::ImaginaryUnit),
        "E" => c.special(Special::E),
        "oo" => c.special(Special::Infinity),
        "zoo" => c.special(Special::ComplexInfinity),
        "nan" => c.special(Special::NaN),
        "EulerGamma" => c.special(Special::EulerGamma),
        "True" => c.boolean(true),
        "False" => c.boolean(false),
        "S.Half" => c.rational(1, 2).ok()?,
        "S.Zero" => c.zero(),
        "S.One" => c.one(),
        "S.Reals" => c.intern(crate::Node::Compound(Compound::Reals, vec![].into())),
        "S.Integers" => c.intern(crate::Node::Compound(Compound::Integers, vec![].into())),
        "S.Naturals" => c.intern(crate::Node::Compound(Compound::Naturals, vec![].into())),
        "S.Naturals0" => c.intern(crate::Node::Compound(Compound::Naturals0, vec![].into())),
        "S.EmptySet" => c.intern(crate::Node::Compound(Compound::EmptySet, vec![].into())),
        _ => return None,
    })
}

fn eval(c: &Context, ast: &Ast, env: &Env<'_>) -> Result<Expr> {
    let ev = |a: &Ast| eval(c, a, env);
    Ok(match ast {
        Ast::Int(i) => c.integer(i.clone()),
        Ast::Float(x) => c.float(*x),
        Ast::Name(n) => match env(n) {
            Some(v) => v,
            None => constant(c, n)
                .ok_or_else(|| Error::InvalidArgument(format!("unknown name {n} in formula")))?,
        },
        Ast::Tuple(items) => {
            let v = items.iter().map(ev).collect::<Result<Vec<_>>>()?;
            c.tuple_(v)
        }
        Ast::Neg(a) => {
            let a = ev(a)?;
            if mx::is_matrix(&a) {
                mx::ops::neg(&a)?
            } else {
                c.neg(&a)?
            }
        }
        Ast::Not(a) => c.not(&ev(a)?)?,
        Ast::Pow(b, e) => {
            let (b, e) = (ev(b)?, ev(e)?);
            if mx::is_matrix(&b) || mx::is_matrix(&e) {
                matrix_op(mx::ops::Op::Pow, &b, &e)?
            } else {
                c.pow(&b, &e)?
            }
        }
        Ast::Bin(op, l, r) => {
            let (l, r) = (ev(l)?, ev(r)?);
            if (mx::is_matrix(&l) || mx::is_matrix(&r)) && "+-*/".contains(*op) {
                let o = match op {
                    '+' => mx::ops::Op::Add,
                    '-' => mx::ops::Op::Sub,
                    '*' => mx::ops::Op::Mul,
                    _ => mx::ops::Op::Div,
                };
                return matrix_op(o, &l, &r);
            }
            match op {
                '+' => c.add([l, r])?,
                '-' => c.sub(&l, &r)?,
                '*' => c.mul([l, r])?,
                '/' => c.div(&l, &r)?,
                '&' => c.and_or(true, vec![l, r])?,
                '|' => c.and_or(false, vec![l, r])?,
                _ => unreachable!(),
            }
        }
        Ast::Cmp(k, l, r) => c.relational(*k, &ev(l)?, &ev(r)?)?,
        Ast::Call(name, args) => call(c, name, args, env)?,
    })
}

/// `a <op> b` with a matrix operand, as Python's operators.
fn matrix_op(op: mx::ops::Op, a: &Expr, b: &Expr) -> Result<Expr> {
    mx::ops::binary(op, a, b)?.ok_or_else(|| {
        Error::Type(format!(
            "unsupported operand type(s) for {op:?}: '{}' and '{}'",
            crate::order::class_name(a),
            crate::order::class_name(b)
        ))
    })
}

fn items_of(e: &Expr) -> Vec<Expr> {
    e.args().to_vec()
}

fn call(c: &Context, name: &str, args: &[Ast], env: &Env<'_>) -> Result<Expr> {
    let vals = || {
        args.iter()
            .map(|a| eval(c, a, env))
            .collect::<Result<Vec<_>>>()
    };
    if let Some(fact) = name
        .strip_prefix("is_")
        .and_then(crate::assume::Fact::from_name)
    {
        let v = vals()?;
        return Ok(fuzzy_value(c, crate::assume::ask(&v[0], fact)));
    }
    match name {
        // Python's `a and b`; the truth of a relational is undecidable.
        "pyand" => {
            let a = eval(c, &args[0], env)?;
            return match fuzzy_bool(&a) {
                Some(false) => Ok(a),
                Some(true) => eval(c, &args[1], env),
                None if matches!(a.node(), crate::Node::Str(_)) => Ok(a),
                None => Err(Error::Type(
                    "cannot determine truth value of Relational".into(),
                )),
            };
        }
        // `a is not False`, `a != False`
        "not_false" => {
            let a = eval(c, &args[0], env)?;
            return Ok(c.boolean(fuzzy_bool(&a) != Some(false)));
        }
        "doit" => return c.doit(&vals()?[0]),
        // The matrix methods: `m.transpose()`, `m.inv()`, `det(m)`,
        // `MatrixElement(m, i, j)`, `m[k]` and `ImmutableMatrix(items)`.
        "transpose" => {
            let m = &vals()?[0];
            if mx::is_explicit(m) {
                let t = crate::matrix_node::to_matrix(m)?.transpose();
                return Ok(crate::matrix_node::from_matrix(c, &t));
            }
            return mx::transpose::transpose_doit(&mx::transpose::transpose(c, m));
        }
        "inv" => {
            let m = &vals()?[0];
            if mx::is_explicit(m) {
                let i = c.matrix_inv(&crate::matrix_node::to_matrix(m)?)?;
                return Ok(crate::matrix_node::from_matrix(c, &i));
            }
            return matrix_op(mx::ops::Op::Pow, m, &c.int(-1));
        }
        "det" => return mx::determinant::det(&vals()?[0]),
        "MatrixElement" => {
            let v = vals()?;
            return mx::matexpr::element(c, &v[0], &v[1], &v[2]);
        }
        "flat" => {
            let v = vals()?;
            return mx::matexpr::getitem_flat(&v[0], &v[1]);
        }
        "ImmutableMatrix" => {
            let items = items_of(&vals()?[0]);
            return crate::matrix_node::new(c, items.len(), 1, items);
        }
        "Contains" => {
            let v = vals()?;
            return c.contains_new(&v[0], &v[1], true);
        }
        _ => {}
    }
    match name {
        "Piecewise" => {
            let pairs = vals()?
                .into_iter()
                .map(|t| (t.args()[0].clone(), t.args()[1].clone()))
                .collect();
            c.piecewise_new(pairs, true)
        }
        "Eq" | "Ne" => {
            let v = vals()?;
            let k = if name == "Eq" {
                Compound::Equality
            } else {
                Compound::Unequality
            };
            c.relational(k, &v[0], &v[1])
        }
        "And" | "Or" => c.and_or(name == "And", vals()?),
        "Not" => c.not(&vals()?[0]),
        "Interval" => {
            let v = vals()?;
            let flag = |i: usize| v.get(i).is_some_and(|e| *e == c.boolean(true));
            c.interval(&v[0], &v[1], flag(2), flag(3))
        }
        "Interval.open" => {
            let v = vals()?;
            c.interval(&v[0], &v[1], true, true)
        }
        "Interval.Lopen" => {
            let v = vals()?;
            c.interval(&v[0], &v[1], true, false)
        }
        "Interval.Ropen" => {
            let v = vals()?;
            c.interval(&v[0], &v[1], false, true)
        }
        "FiniteSet" => c.finite_set(vals()?, true),
        "Range" => c.stats_range(&vals()?),
        "Tuple" => Ok(c.tuple_(vals()?)),
        "Rational" => {
            let v = vals()?;
            c.div(&v[0], &v[1])
        }
        "sqrt" => c.sqrt(&vals()?[0]),
        "log" if args.len() == 2 => {
            // `log(x, b)` is `log(x)/log(b)`.
            let v = vals()?;
            let num = c.func(Func::Log, &v[..1])?;
            let den = c.func(Func::Log, &v[1..])?;
            c.div(&num, &den)
        }
        "hyper" => {
            let v = vals()?;
            c.hyper_new(&items_of(&v[0]), &items_of(&v[1]), &v[2], true)
        }
        "Sum" | "Integral" | "Product" => {
            let v = vals()?;
            let k = match name {
                "Sum" => Compound::Sum,
                "Integral" => Compound::Integral,
                _ => Compound::Product,
            };
            c.limits_new(k, &v[0], &v[1..], 1)
        }
        "Lambda" => {
            let v = vals()?;
            c.lambda1(&v[0], &v[1])
        }
        _ => {
            let f = Func::from_name(name)
                .ok_or_else(|| Error::InvalidArgument(format!("unknown function {name}")))?;
            c.func(f, &vals()?)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cache_distinguishes_slices_with_the_same_address() {
        let source = "1+2";
        let short = Formula::new(&source[..1]);
        let long = Formula::new(source);
        assert!(matches!(short.ast(), Ast::Int(_)));
        assert!(matches!(long.ast(), Ast::Bin('+', _, _)));
        assert!(std::ptr::eq(short.ast(), short.ast()));
        assert!(std::ptr::eq(long.ast(), long.ast()));
    }

    #[test]
    fn evaluates_like_sympy() {
        crate::test_support::install_subsystems();
        let c = Context::new();
        let x = c.symbol("x");
        let mu = c.symbol("mu");
        let s = c.symbol("sigma");
        let f = Formula::new("exp(-(x - mu)**2/(2*sigma**2))/(sigma*sqrt(2*pi))");
        let e = f
            .eval(&c, &[("x", x.clone()), ("mu", mu), ("sigma", s)])
            .unwrap();
        assert_eq!(
            crate::display::to_str(&e),
            "sqrt(2)*exp(-(-mu + x)**2/(2*sigma**2))/(2*sqrt(pi)*sigma)"
        );
        let p = eval_str(
            &c,
            "Piecewise((1 - exp(-x), x >= 0), (0, True))",
            &[("x", x)],
        )
        .unwrap();
        assert_eq!(
            crate::display::to_str(&p),
            "Piecewise((1 - exp(-x), 0 <= x), (0, True))"
        );
    }
}
