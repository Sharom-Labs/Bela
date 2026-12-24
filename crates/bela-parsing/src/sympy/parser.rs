//! A precedence-climbing parser of Python expressions that builds engine
//! expressions as SymPy's `eval` of the transformed code would: operators
//! through the engine's evaluating constructors, names through the
//! `from sympy import *` namespace or `auto_symbol`, numbers through
//! `auto_number`, and `x!` through `factorial_notation`.
use bela_sets::prelude::RootContext as _;
#[allow(unused_imports)]
use bela_sets::prelude::*;

use crate::function::FunctionHead;
use crate::{Compound, Context, Error, Expr, Func, Special};

use super::Fail;
use super::lexer::Tok;
use super::names;

/// An operand: an expression, or a Python tuple (sympified to `Tuple`
/// when it is the result).
enum Val {
    Expr(Expr),
    Tuple(Vec<Expr>),
}

pub(crate) struct Parser<'a> {
    c: &'a Context,
    toks: Vec<Tok>,
    pos: usize,
    held: bool,
    /// Held parsing: the symbol a name means (see [`super::SymbolMaker`]).
    symbols: super::SymbolMakers,
}

fn plain_symbol(c: &Context, name: &str) -> crate::Result<Expr> {
    Ok(c.symbol(name))
}

fn unsupported(what: impl std::fmt::Display) -> Fail {
    Fail::Unsupported(what.to_string())
}

fn syntax() -> Fail {
    Fail::Syntax("invalid syntax".into())
}

/// `isinstance(e, Boolean)` and not an `Expr`: logic functions, `true`,
/// `false`, relationals, predicates. Python's arithmetic and comparisons
/// reject them (a `TypeError` the host's parser raises).
fn non_expr_boolean(e: &Expr) -> bool {
    crate::expr::classes::is_boolean(e)
        || crate::expr::classes::is_relational(e)
        || matches!(
            e.node(),
            crate::Node::Compound(
                Compound::AppliedPredicate | Compound::Predicate(_) | Compound::UndefinedPredicate,
                _
            )
        )
}

/// The operands SymPy's `&`, `|` and `~` take: `Boolean`s, `Symbol`
/// included (anything else is left to the host's parser).
fn logic_operand(e: &Expr) -> Result<(), Fail> {
    if matches!(e.node(), crate::Node::Symbol(_)) || non_expr_boolean(e) {
        Ok(())
    } else {
        Err(unsupported("a logic operator on a non-Boolean"))
    }
}

/// Arithmetic operands: not a `Boolean` that is not an `Expr`.
fn arith_operand(e: &Expr) -> Result<(), Fail> {
    if non_expr_boolean(e) {
        Err(unsupported("arithmetic on a Boolean"))
    } else {
        Ok(())
    }
}

/// `a <op> b` when an operand is an `AccumulationBounds`: the bounds have
/// the higher `_op_priority`, so Python's operator is theirs
/// (`cos(1) + cos(-oo)` is `AccumBounds(cos(1) - 1, cos(1) + 1)`, where
/// the `Add` constructor keeps the sum). None otherwise.
fn bounds_binop(c: &Context, op: &str, a: &Expr, b: &Expr) -> Result<Option<Expr>, Fail> {
    use crate::calculus::accumbounds::is_accum;
    if !is_accum(a) && !is_accum(b) {
        return Ok(None);
    }
    Ok(Some(match op {
        "+" => c.py_add(a, b)?,
        "-" => c.py_sub(a, b)?,
        "*" => c.py_mul(a, b)?,
        "/" => c.py_div(a, b)?,
        "**" => c.py_pow(a, b)?,
        _ => return Ok(None),
    }))
}

/// `a <op> b` when an operand is a `Set`: `Set.__add__` (`Union`),
/// `__sub__` (`Complement`), `__mul__` (`ProductSet`) and `__pow__` take
/// sets (an integer exponent); everything else is Python's `TypeError`.
/// None when neither operand is a set.
fn set_binop(c: &Context, op: &str, a: &Expr, b: &Expr) -> Result<Option<Expr>, Fail> {
    use crate::set_node::is_set;
    if !is_set(a) && !is_set(b) {
        return Ok(None);
    }
    let both = is_set(a) && is_set(b);
    Ok(Some(match op {
        "+" if both => c.set_union(vec![a.clone(), b.clone()], true)?,
        "-" if both => c.set_complement(a, b, true)?,
        "*" if both => c.product_set(vec![a.clone(), b.clone()])?,
        "**" if is_set(a) => {
            let n = match b.as_number() {
                Some(crate::Number::Integer(n)) if !n.is_negative() => n.to_i64(),
                _ => None,
            };
            let Some(n) = n.and_then(|n| usize::try_from(n).ok()) else {
                return Err(Fail::Core(crate::Error::InvalidArgument(format!(
                    "{}: Exponent must be a positive Integer",
                    crate::display::to_str(b)
                ))));
            };
            c.product_set(vec![a.clone(); n])?
        }
        _ => {
            return Err(Fail::Core(crate::Error::Type(format!(
                "unsupported operand type(s) for {op}: '{}' and '{}'",
                crate::order::class_name(a),
                crate::order::class_name(b)
            ))));
        }
    }))
}

/// Python's keywords (and the literal names), which `auto_symbol` leaves
/// alone.
const KEYWORDS: &[&str] = &[
    "False", "None", "True", "and", "as", "assert", "async", "await", "break", "class", "continue",
    "def", "del", "elif", "else", "except", "finally", "for", "from", "global", "if", "import",
    "in", "is", "lambda", "nonlocal", "not", "or", "pass", "raise", "return", "try", "while",
    "with", "yield",
];

fn sympy_spelling(name: &str) -> Fail {
    let hint = bela_core::native_names::missing_name_hint("module", name).unwrap_or_default();
    Fail::Syntax(format!(
        "{name:?} looks like SymPy text; use the SymPy dialect's sympify or parse_expr, then to_native{hint}"
    ))
}

fn native_signature(name: &str) -> Fail {
    Fail::Syntax(format!(
        "arguments do not match the native signature of {name}"
    ))
}

/// Translate the keyword signatures whose order differs from the engine.
fn native_custom(
    c: &Context,
    mut f: Func,
    mut args: Vec<Expr>,
    mut keywords: Vec<(String, Expr)>,
) -> Result<Expr, Fail> {
    let name = bela_core::native_names::function(f).map_or(f.name(), |(n, _)| n);
    let invalid = || native_signature(name);
    let mut take = |key: &str| {
        let i = keywords.iter().position(|(name, _)| name == key)?;
        Some(keywords.remove(i).1)
    };
    let mut remove_phase = false;
    let elliptic_parameter = |take: &mut dyn FnMut(&str) -> Option<Expr>| -> Result<Expr, Fail> {
        match (take("parameter"), take("modulus")) {
            (Some(m), None) => Ok(m),
            (None, Some(k)) => Ok(c.raw_pow(&k, &c.integer(2))),
            _ => Err(Fail::Syntax(
                "pass exactly one of parameter=m or modulus=k (m = k**2)".into(),
            )),
        }
    };
    match f {
        Func::Atan2 if args.is_empty() => {
            let x = take("x").ok_or_else(invalid)?;
            let y = take("y").ok_or_else(invalid)?;
            args.extend([y, x]);
        }
        Func::Zeta if args.len() == 1 => {
            if let Some(a) = take("a") {
                args.push(a);
            }
        }
        Func::LambertW if args.len() == 1 => {
            if let Some(branch) = take("branch") {
                args.push(branch);
            }
        }
        Func::Heaviside if args.len() == 1 => {
            args.push(take("at_zero").unwrap_or_else(|| c.special(Special::NaN)));
        }
        Func::Sinc if args.len() == 1 => {
            let flag =
                take("normalized").ok_or_else(|| sympy_spelling("sinc without normalized="))?;
            if crate::set_node::is_true(&flag) {
                args[0] = c.mul_unevaluated(vec![c.special(Special::Pi), args[0].clone()])?;
            } else if !crate::set_node::is_false(&flag) {
                return Err(invalid());
            }
        }
        Func::Lerchphi if args.len() == 1 => {
            args.push(take("s").ok_or_else(invalid)?);
            args.push(take("a").ok_or_else(invalid)?);
        }
        Func::Hyper if args.len() == 1 => {
            args = vec![
                take("upper").ok_or_else(invalid)?,
                take("lower").ok_or_else(invalid)?,
                args.pop().unwrap(),
            ];
        }
        Func::Ynm if args.is_empty() => {
            for key in ["degree", "order", "polar", "azimuth"] {
                args.push(take(key).ok_or_else(invalid)?);
            }
        }
        Func::AssocLegendre if args.len() == 1 => {
            let phase = take("condon_shortley_phase").ok_or_else(|| {
                Fail::Syntax("pass condon_shortley_phase=True (include) or False (omit)".into())
            })?;
            remove_phase = crate::set_node::is_false(&phase);
            if !remove_phase && !crate::set_node::is_true(&phase) {
                return Err(invalid());
            }
            args = vec![
                take("degree").ok_or_else(invalid)?,
                take("order").ok_or_else(invalid)?,
                args.pop().unwrap(),
            ];
        }
        Func::EllipticK | Func::EllipticE if args.len() <= 1 => {
            if f == Func::EllipticK && args.len() == 1 {
                f = Func::EllipticF;
            }
            args.push(elliptic_parameter(&mut take)?);
        }
        Func::EllipticPi if args.len() <= 1 => {
            args.insert(0, take("characteristic").ok_or_else(invalid)?);
            args.push(elliptic_parameter(&mut take)?);
        }
        Func::JacobiSn | Func::JacobiCn | Func::JacobiDn | Func::JacobiAmplitude
            if args.len() == 1 =>
        {
            args.push(elliptic_parameter(&mut take)?);
        }
        Func::Frac if args.len() == 1 => match take("rounding").as_ref().map(Expr::node) {
            Some(crate::Node::Str(mode)) if mode.eq_ignore_ascii_case("floor") => {}
            Some(crate::Node::Str(mode)) if mode.eq_ignore_ascii_case("truncate") => {
                f = Func::TruncatedFrac
            }
            _ => {
                return Err(Fail::Syntax(
                    "pass rounding='floor' or rounding='truncate'".into(),
                ));
            }
        },
        Func::Laguerre | Func::Gegenbauer | Func::Jacobi if args.len() == 1 => {
            let x = args.pop().unwrap();
            args.push(take("degree").ok_or_else(invalid)?);
            if f == Func::Laguerre {
                if let Some(alpha) = take("alpha") {
                    args.push(alpha);
                    f = Func::AssocLaguerre;
                }
            } else {
                args.push(take("alpha").ok_or_else(invalid)?);
                if f == Func::Jacobi {
                    args.push(take("beta").ok_or_else(invalid)?);
                }
            }
            args.push(x);
        }
        Func::Betainc | Func::BetaincRegularized if args.len() == 1 => {
            args = vec![
                take("alpha").ok_or_else(invalid)?,
                take("beta").ok_or_else(invalid)?,
                c.zero(),
                args.pop().unwrap(),
            ];
        }
        Func::Marcumq | Func::Mathieuc | Func::Mathieus if args.len() == 1 => {
            let (first, second) = if f == Func::Marcumq {
                ("order", "noncentrality")
            } else {
                ("characteristic", "q")
            };
            args = vec![
                take(first).ok_or_else(invalid)?,
                take(second).ok_or_else(invalid)?,
                args.pop().unwrap(),
            ];
        }
        Func::Meijerg if args.len() == 1 => {
            let z = args.pop().unwrap();
            let checked_pair = |pair: Expr| -> Result<Expr, Fail> {
                if matches!(pair.node(), crate::Node::Compound(Compound::Tuple, parts)
                    if parts.len() == 2 && parts.iter().all(|p| matches!(p.node(), crate::Node::Compound(Compound::Tuple, _))))
                {
                    Ok(pair)
                } else {
                    Err(invalid())
                }
            };
            args = vec![
                checked_pair(take("upper").ok_or_else(invalid)?)?,
                checked_pair(take("lower").ok_or_else(invalid)?)?,
                z,
            ];
        }
        Func::Appellf1 if args.len() == 2 => {
            let pair = take("upper_per_variable").ok_or_else(invalid)?;
            let crate::Node::Compound(Compound::Tuple, parts) = pair.node() else {
                return Err(invalid());
            };
            let [b1, b2] = parts.as_ref() else {
                return Err(invalid());
            };
            args.splice(
                0..0,
                [
                    take("upper").ok_or_else(invalid)?,
                    b1.clone(),
                    b2.clone(),
                    take("lower").ok_or_else(invalid)?,
                ],
            );
        }
        _ => return Err(invalid()),
    }
    if !keywords.is_empty() {
        return Err(invalid());
    }
    let value = if f == Func::Meijerg {
        let upper = args[0].args();
        let lower = args[1].args();
        c.meijerg_new(
            upper[0].args(),
            upper[1].args(),
            lower[0].args(),
            lower[1].args(),
            &args[2],
            false,
        )?
    } else {
        c.func_unevaluated(f, &args)?
    };
    if remove_phase {
        let order = c.mul_unevaluated(vec![c.integer(-1), args[1].clone()])?;
        let correction = c.raw_pow(&c.integer(-1), &order);
        Ok(c.mul_unevaluated(vec![correction, value])?)
    } else {
        Ok(value)
    }
}

/// The namespace's constants, by name.
fn constant(name: &str) -> Option<Special> {
    Some(match name {
        "pi" => Special::Pi,
        "E" => Special::E,
        "I" => Special::ImaginaryUnit,
        "oo" => Special::Infinity,
        "zoo" => Special::ComplexInfinity,
        "nan" => Special::NaN,
        "true" => Special::True,
        "false" => Special::False,
        "EulerGamma" => Special::EulerGamma,
        "Catalan" => Special::Catalan,
        "GoldenRatio" => Special::GoldenRatio,
        "TribonacciConstant" => Special::TribonacciConstant,
        _ => return None,
    })
}

impl<'a> Parser<'a> {
    pub(crate) fn new(c: &'a Context, toks: Vec<Tok>) -> Self {
        Parser {
            c,
            toks,
            pos: 0,
            held: false,
            symbols: super::SymbolMakers {
                plain: plain_symbol,
                scripted: None,
            },
        }
    }

    pub(super) fn held(c: &'a Context, toks: Vec<Tok>, symbols: super::SymbolMakers) -> Self {
        Parser {
            c,
            toks,
            pos: 0,
            held: true,
            symbols,
        }
    }

    fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.pos)
    }

    fn peek_op(&self) -> Option<&'static str> {
        match self.peek() {
            Some(Tok::Op(o)) => Some(o),
            _ => None,
        }
    }

    fn eat(&mut self, op: &str) -> bool {
        if self.peek_op() == Some(op) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    fn expect(&mut self, op: &str) -> Result<(), Fail> {
        if self.eat(op) { Ok(()) } else { Err(syntax()) }
    }

    /// The whole input: an expression or a tuple of them.
    pub(crate) fn parse(mut self) -> Result<Expr, Fail> {
        if self.toks.is_empty() {
            return Err(syntax());
        }
        let v = self.tuple_or_expr()?;
        if self.pos != self.toks.len() {
            return Err(syntax());
        }
        match v {
            Val::Expr(e) => Ok(e),
            Val::Tuple(items) => Ok(self.c.tuple(&items)?),
        }
    }

    /// `True` or `False` standing alone as an item (a tuple element, an
    /// argument or the whole input): `sympify` makes it `true`/`false`.
    /// Elsewhere a Python bool is an int, which is left to Python.
    fn boolean_item(&mut self) -> Option<Val> {
        let value = match self.peek() {
            Some(Tok::Name(n)) if n == "True" => Special::True,
            Some(Tok::Name(n)) if n == "False" => Special::False,
            _ => return None,
        };
        let next = self.toks.get(self.pos + 1);
        if !matches!(next, None | Some(Tok::Op(",")) | Some(Tok::Op(")"))) {
            return None;
        }
        self.pos += 1;
        Some(Val::Expr(self.c.special(value)))
    }

    /// An item: `True`/`False` alone, else a comparison.
    fn item(&mut self) -> Result<Val, Fail> {
        match self.boolean_item() {
            Some(v) => Ok(v),
            None => self.comparison(),
        }
    }

    /// `a` or `a, b, ...` (a trailing comma makes a tuple).
    fn tuple_or_expr(&mut self) -> Result<Val, Fail> {
        let first = self.item()?;
        if self.peek_op() != Some(",") {
            return Ok(first);
        }
        let mut items = vec![self.item_of(first)?];
        while self.eat(",") {
            // A trailing comma.
            if self.peek().is_none() || self.peek_op() == Some(")") {
                break;
            }
            let v = self.item()?;
            items.push(self.item_of(v)?);
        }
        Ok(Val::Tuple(items))
    }

    /// An element of a tuple: a nested tuple is sympified to a `Tuple`.
    fn item_of(&self, v: Val) -> Result<Expr, Fail> {
        match v {
            Val::Expr(e) => Ok(e),
            Val::Tuple(items) => Ok(self.c.tuple(&items)?),
        }
    }

    fn expr_of(&self, v: Val) -> Result<Expr, Fail> {
        match v {
            Val::Expr(e) => Ok(e),
            // A tuple inside an operation or argument stays a Python tuple.
            Val::Tuple(_) => Err(unsupported("a tuple operand")),
        }
    }

    fn comparison(&mut self) -> Result<Val, Fail> {
        let lhs = self.bitor()?;
        if self.held {
            return self.held_comparison(lhs);
        }
        let order = |op| match op {
            Some("<") => Some((Compound::StrictLessThan, true)),
            Some("<=") => Some((Compound::LessThan, true)),
            Some(">") => Some((Compound::StrictGreaterThan, false)),
            Some(">=") => Some((Compound::GreaterThan, false)),
            _ => None,
        };
        let Some((mut kind, increasing)) = order(self.peek_op()) else {
            return if matches!(self.peek_op(), Some("==" | "!=")) {
                Err(unsupported("Python equality"))
            } else {
                Ok(lhs)
            };
        };
        let mut left = self.expr_of(lhs)?;
        arith_operand(&left)?;
        let mut links = Vec::new();
        loop {
            self.pos += 1;
            let rhs = self.bitor()?;
            let right = self.expr_of(rhs)?;
            arith_operand(&right)?;
            let step = self.c.relational(kind, &left, &right)?;
            match order(self.peek_op()) {
                Some((next, same)) if same == increasing => {
                    links.push(step);
                    kind = next;
                    left = right;
                }
                Some(_) => return Err(unsupported("a mixed-direction chained comparison")),
                None if matches!(self.peek_op(), Some("==" | "!=")) => {
                    return Err(unsupported("equality in a chained comparison"));
                }
                None if links.is_empty() => return Ok(Val::Expr(step)),
                None => {
                    links.push(step);
                    return Ok(Val::Expr(self.c.and_or(true, links)?));
                }
            }
        }
    }

    /// `a | b`: SymPy's `__or__`, `Or(a, b)`.
    fn bitor(&mut self) -> Result<Val, Fail> {
        let mut lhs = self.bitand()?;
        while self.eat("|") {
            let rhs = self.bitand()?;
            let (a, b) = (self.expr_of(lhs)?, self.expr_of(rhs)?);
            logic_operand(&a)?;
            logic_operand(&b)?;
            lhs = Val::Expr(if self.held {
                self.c.logic_unevaluated(Compound::Or, vec![a, b])?
            } else {
                self.c.and_or(false, vec![a, b])?
            });
        }
        Ok(lhs)
    }

    /// `a & b`: SymPy's `__and__`, `And(a, b)`.
    fn bitand(&mut self) -> Result<Val, Fail> {
        let mut lhs = self.shift()?;
        while self.eat("&") {
            let rhs = self.shift()?;
            let (a, b) = (self.expr_of(lhs)?, self.expr_of(rhs)?);
            logic_operand(&a)?;
            logic_operand(&b)?;
            lhs = Val::Expr(if self.held {
                self.c.logic_unevaluated(Compound::And, vec![a, b])?
            } else {
                self.c.and_or(true, vec![a, b])?
            });
        }
        Ok(lhs)
    }

    /// `a >> b` and `a << b`: SymPy's `__rshift__`/`__lshift__` of
    /// `Boolean`s, `Implies(a, b)` and `Implies(b, a)` (an `Integer`'s bit
    /// shifts are left to the host's parser).
    fn shift(&mut self) -> Result<Val, Fail> {
        let mut lhs = self.arith()?;
        loop {
            let right = match self.peek_op() {
                Some(">>") => true,
                Some("<<") => false,
                _ => return Ok(lhs),
            };
            self.pos += 1;
            let rhs = self.arith()?;
            let (a, b) = (self.expr_of(lhs)?, self.expr_of(rhs)?);
            logic_operand(&a)?;
            logic_operand(&b)?;
            lhs = Val::Expr(if self.held {
                self.c.logic_unevaluated(
                    Compound::Implies,
                    if right { vec![a, b] } else { vec![b, a] },
                )?
            } else if right {
                self.c.implies(&a, &b)?
            } else {
                self.c.implies(&b, &a)?
            });
        }
    }

    fn arith(&mut self) -> Result<Val, Fail> {
        let mut lhs = self.term()?;
        loop {
            let add = match self.peek_op() {
                Some("+") => true,
                Some("-") => false,
                _ => return Ok(lhs),
            };
            self.pos += 1;
            let rhs = self.term()?;
            let (a, b) = (self.expr_of(lhs)?, self.expr_of(rhs)?);
            arith_operand(&a)?;
            arith_operand(&b)?;
            if self.held {
                let b = if add { b } else { self.held_negate(b)? };
                lhs = Val::Expr(self.c.add_unevaluated(vec![a, b])?);
                continue;
            }
            if let Some(r) = set_binop(self.c, if add { "+" } else { "-" }, &a, &b)? {
                lhs = Val::Expr(r);
                continue;
            }
            if let Some(r) = bounds_binop(self.c, if add { "+" } else { "-" }, &a, &b)? {
                lhs = Val::Expr(r);
                continue;
            }
            lhs = Val::Expr(if add {
                self.c.add([a, b])?
            } else {
                self.c.sub(&a, &b)?
            });
        }
    }

    fn term(&mut self) -> Result<Val, Fail> {
        let mut lhs = self.unary()?;
        loop {
            let op = match self.peek_op() {
                Some(o @ ("*" | "/" | "//" | "%")) => o,
                Some("@") => return Err(unsupported("matrix multiplication")),
                _ => return Ok(lhs),
            };
            self.pos += 1;
            let rhs = self.unary()?;
            let (a, b) = (self.expr_of(lhs)?, self.expr_of(rhs)?);
            arith_operand(&a)?;
            arith_operand(&b)?;
            let c = self.c;
            if self.held {
                let e = match op {
                    "*" => c.mul_unevaluated(vec![a, b])?,
                    "/" | "//" => {
                        let quotient = c.mul_unevaluated(vec![a, c.raw_pow(&b, &c.integer(-1))])?;
                        if op == "/" {
                            quotient
                        } else {
                            c.func_unevaluated(Func::Floor, &[quotient])?
                        }
                    }
                    _ => c.func_unevaluated(Func::Mod, &[a, b])?,
                };
                lhs = Val::Expr(e);
                continue;
            }
            if let Some(r) = set_binop(c, op, &a, &b)? {
                lhs = Val::Expr(r);
                continue;
            }
            if let Some(r) = bounds_binop(c, op, &a, &b)? {
                lhs = Val::Expr(r);
                continue;
            }
            lhs = Val::Expr(match op {
                "*" => c.mul([a, b])?,
                "/" => c.div(&a, &b)?,
                "//" => c.func(Func::Floor, &[c.div(&a, &b)?])?,
                _ => c.func(Func::Mod, &[a, b])?,
            });
        }
    }

    /// Every nesting (parentheses, signs, powers, calls) comes through here.
    fn unary(&mut self) -> Result<Val, Fail> {
        crate::recursion::nested(|| self.signed())?
    }

    fn signed(&mut self) -> Result<Val, Fail> {
        match self.peek_op() {
            Some("√") => {
                self.pos += 1;
                let v = self.unary()?;
                let e = self.expr_of(v)?;
                arith_operand(&e)?;
                Ok(Val::Expr(self.c.raw_pow(&e, &self.c.half())))
            }
            Some("-") => {
                self.pos += 1;
                let v = self.unary()?;
                let e = self.expr_of(v)?;
                arith_operand(&e)?;
                if crate::set_node::is_set(&e) {
                    return Err(Fail::Core(crate::Error::Type(format!(
                        "bad operand type for unary -: '{}'",
                        crate::order::class_name(&e)
                    ))));
                }
                Ok(Val::Expr(if self.held {
                    self.held_negate(e)?
                } else {
                    self.c.neg(&e)?
                }))
            }
            Some("+") => {
                self.pos += 1;
                self.unary()
            }
            // `~a`: SymPy's `__invert__`, `Not(a)`.
            Some("~") => {
                self.pos += 1;
                let v = self.unary()?;
                let e = self.expr_of(v)?;
                logic_operand(&e)?;
                Ok(Val::Expr(if self.held {
                    self.c.logic_unevaluated(Compound::Not, vec![e])?
                } else {
                    self.c.not(&e)?
                }))
            }
            _ => self.power(),
        }
    }

    fn power(&mut self) -> Result<Val, Fail> {
        let base = self.postfix()?;
        if self.peek_op() == Some("**") || self.peek_op() == Some("^") {
            self.pos += 1;
            let exp = self.unary()?;
            let (a, b) = (self.expr_of(base)?, self.expr_of(exp)?);
            arith_operand(&a)?;
            arith_operand(&b)?;
            if self.held {
                return Ok(Val::Expr(self.c.raw_pow(&a, &b)));
            }
            if let Some(r) = set_binop(self.c, "**", &a, &b)? {
                return Ok(Val::Expr(r));
            }
            if let Some(r) = bounds_binop(self.c, "**", &a, &b)? {
                return Ok(Val::Expr(r));
            }
            return Ok(Val::Expr(self.c.pow(&a, &b)?));
        }
        Ok(base)
    }

    /// A primary with its factorial marks.
    fn postfix(&mut self) -> Result<Val, Fail> {
        let v = self.primary()?;
        let mut n = 0;
        while self.eat("!") {
            n += 1;
        }
        if n == 0 {
            return Ok(v);
        }
        let e = self.expr_of(v)?;
        let f = match n {
            1 => Func::Factorial,
            2 => Func::Factorial2,
            _ => return Err(Fail::Token("factorial marks".into())),
        };
        Ok(Val::Expr(if self.held {
            self.c.func_unevaluated(f, &[e])?
        } else {
            self.c.func(f, &[e])?
        }))
    }

    fn primary(&mut self) -> Result<Val, Fail> {
        let t = self.peek().cloned().ok_or_else(syntax)?;
        self.pos += 1;
        let v = match t {
            Tok::Number(s) => Val::Expr(self.number(&s)?),
            Tok::Name(name) => self.name(&name)?,
            Tok::Scripted(name) => {
                let build = self
                    .symbols
                    .scripted
                    .ok_or_else(|| unsupported("scripted names"))?;
                Val::Expr(build(self.c, &name.base, name.scripts, None)?)
            }

            Tok::Op("(") => {
                if self.eat(")") {
                    return Ok(Val::Tuple(vec![]));
                }
                let v = self.tuple_or_expr()?;
                self.expect(")")?;
                v
            }
            Tok::Op(o) => {
                return Err(if matches!(o, "[" | "{" | ":" | ".") {
                    unsupported(o)
                } else {
                    syntax()
                });
            }
            Tok::Str(_) => return Err(unsupported("a string literal")),
        };
        let mut v = v;
        loop {
            match self.peek_op() {
                // `e.diff(x, ...)`: SymPy's `Expr.diff`, `diff(e, x, ...)`.
                Some(".")
                    if matches!(self.toks.get(self.pos + 1), Some(Tok::Name(n)) if n == "diff")
                        && matches!(self.toks.get(self.pos + 2), Some(Tok::Op("("))) =>
                {
                    self.pos += 3;
                    let mut args = vec![self.expr_of(v)?];
                    args.extend(self.args()?);
                    v = Val::Expr(derivative(self.c, &args, true)?);
                }
                Some("(") => return Err(unsupported("calling a non-name")),
                Some("." | "[") => return Err(unsupported("attributes and subscripts")),
                _ => return Ok(v),
            }
        }
    }

    /// `MatrixSymbol('A', n, m)` after `(`: the name is a string literal.
    fn matrix_symbol(&mut self) -> Result<Expr, Fail> {
        let Some(Tok::Str(name)) = self.peek().cloned() else {
            return Err(unsupported("MatrixSymbol arguments"));
        };
        self.pos += 1;
        self.expect(",")?;
        let rest = self.args()?;
        let [n, m] = &rest[..] else {
            return Err(unsupported("MatrixSymbol arguments"));
        };
        let args = vec![self.c.str_atom(&name), n.clone(), m.clone()];
        bela_matrices::expressions::new::construct(
            self.c,
            bela_matrices::expressions::MatClass::MatrixSymbol,
            args,
            Default::default(),
        )
        .map_err(|_| unsupported("MatrixSymbol arguments"))
    }

    /// `Limit(e, z, z0, dir='+')` after `(`: the direction is a string
    /// literal.
    fn limit(&mut self) -> Result<Expr, Fail> {
        let mut args = vec![];
        let mut dir = None;
        if !self.eat(")") {
            loop {
                if let Some(Tok::Str(s)) = self.peek().cloned() {
                    self.pos += 1;
                    dir = Some(s);
                } else if dir.is_some() {
                    return Err(unsupported("Limit arguments"));
                } else {
                    let v = self.item()?;
                    args.push(self.item_of(v)?);
                }
                if self.eat(")") {
                    break;
                }
                self.expect(",")?;
                if self.eat(")") {
                    break;
                }
            }
        }
        match (&args[..], dir) {
            ([e, z, z0], d) => Ok(self.c.limit_node(e, z, z0, d.as_deref().unwrap_or("+"))?),
            _ => Err(unsupported("Limit arguments")),
        }
    }

    /// Call arguments after `(`.
    fn args(&mut self) -> Result<Vec<Expr>, Fail> {
        let mut out = vec![];
        if self.eat(")") {
            return Ok(out);
        }
        loop {
            if matches!(self.peek(), Some(Tok::Name(_)))
                && matches!(self.toks.get(self.pos + 1), Some(Tok::Op("=")))
            {
                return Err(unsupported("keyword arguments"));
            }
            if self.peek_op() == Some("*") || self.peek_op() == Some("**") {
                return Err(unsupported("argument unpacking"));
            }
            let v = self.item()?;
            out.push(match v {
                Val::Expr(e) => e,
                Val::Tuple(items) => self.c.tuple(&items)?,
            });
            if self.eat(")") {
                return Ok(out);
            }
            self.expect(",")?;
            if self.eat(")") {
                return Ok(out);
            }
        }
    }

    fn native_args(&mut self) -> Result<(Vec<Expr>, Vec<(String, Expr)>), Fail> {
        let mut args = Vec::new();
        let mut keywords = Vec::<(String, Expr)>::new();
        if self.eat(")") {
            return Ok((args, keywords));
        }
        loop {
            let key = match (self.peek(), self.toks.get(self.pos + 1)) {
                (Some(Tok::Name(key)), Some(Tok::Op("="))) => Some(key.clone()),
                _ => None,
            };
            if key.is_some() {
                self.pos += 2;
            } else if !keywords.is_empty() {
                return Err(Fail::Syntax("positional argument follows a keyword".into()));
            }
            let value = if self.peek_op() == Some("[") {
                self.matrix_list()?
            } else if matches!(key.as_deref(), Some("upper" | "lower"))
                && self.peek_op() == Some("(")
                && matches!(self.toks.get(self.pos + 1), Some(Tok::Op("[")))
            {
                self.expect("(")?;
                let first = self.matrix_list()?;
                self.expect(",")?;
                let rest = self.matrix_list()?;
                self.eat(",");
                self.expect(")")?;
                self.c.tuple(&[first, rest])?
            } else if key.as_deref() == Some("rounding")
                && let Some(Tok::Str(text)) = self.peek()
            {
                let value = self.c.str_atom(text);
                self.pos += 1;
                value
            } else {
                let item = self.item()?;
                self.item_of(item)?
            };
            if let Some(key) = key {
                if keywords.iter().any(|(existing, _)| *existing == key) {
                    return Err(Fail::Syntax(format!("repeated keyword {key}")));
                }
                keywords.push((key, value));
            } else {
                args.push(value);
            }
            if self.eat(")") {
                break;
            }
            self.expect(",")?;
            if self.eat(")") {
                break;
            }
        }
        Ok((args, keywords))
    }

    // Lists are structural constructor arguments here, not a projection of
    // arbitrary Python lists to symbolic Tuple expressions.
    fn matrix_list(&mut self) -> Result<Expr, Fail> {
        self.expect("[")?;
        let mut values = Vec::new();
        if !self.eat("]") {
            loop {
                values.push(if self.peek_op() == Some("[") {
                    self.matrix_list()?
                } else {
                    match self.item()? {
                        Val::Expr(e) => e,
                        Val::Tuple(v) => self.c.tuple(&v)?,
                    }
                });
                if self.eat("]") {
                    break;
                }
                self.expect(",")?;
                if self.eat("]") {
                    break;
                }
            }
        }
        Ok(self.c.tuple(&values)?)
    }

    fn name(&mut self, name: &str) -> Result<Val, Fail> {
        if self.held && matches!(name, "True" | "False") {
            return Ok(Val::Expr(self.c.boolean(name == "True")));
        }
        // Native text has no lambda expressions; this is the Greek name.
        if KEYWORDS.contains(&name) && !(self.held && name == "lambda") {
            return Err(unsupported(format!("keyword {name}")));
        }
        let call = self.eat("(");
        if self.held {
            return self.held_name(name, call);
        }
        if call
            && matches!(
                name,
                "ImmutableMatrix" | "ImmutableDenseMatrix" | "ImmutableSparseMatrix"
            )
        {
            let mut args = Vec::new();
            if !self.eat(")") {
                loop {
                    args.push(if self.peek_op() == Some("[") {
                        self.matrix_list()?
                    } else {
                        match self.item()? {
                            Val::Expr(e) => e,
                            Val::Tuple(v) => self.c.tuple(&v)?,
                        }
                    });
                    if self.eat(")") {
                        break;
                    }
                    self.expect(",")?;
                    if self.eat(")") {
                        break;
                    }
                }
            }
            let dense = crate::ext::by_name::call(self.c, "ImmutableMatrix", &args, &[])?
                .ok_or_else(|| unsupported("matrix constructor result"))?;
            let matrix = crate::matrix_node::to_matrix(&dense)?;
            return Ok(Val::Expr(if name == "ImmutableSparseMatrix" {
                crate::matrix_node::from_matrix_sparse(
                    self.c,
                    &matrix.sparse_constructor_image(self.c),
                )
            } else {
                dense
            }));
        }
        if call && name == "Limit" {
            return Ok(Val::Expr(self.limit()?));
        }
        if call && name == "MatrixSymbol" {
            return Ok(Val::Expr(self.matrix_symbol()?));
        }
        if call && name == "BlockMatrix" {
            let args = self.args()?;
            return Ok(Val::Expr(
                crate::ext::by_name::call(self.c, name, &args, &[])?
                    .ok_or_else(|| unsupported("BlockMatrix constructor result"))?,
            ));
        }
        // The matrix expression constructors (`Transpose(A)`, `Inverse(A)`,
        // `Trace(A)`, ...), as their classes build them.
        if call
            && matches!(
                name,
                "Transpose"
                    | "Inverse"
                    | "Adjoint"
                    | "Trace"
                    | "Determinant"
                    | "DiagMatrix"
                    | "OneMatrix"
                    | "ZeroMatrix"
                    | "Identity"
                    | "MatMul"
                    | "MatAdd"
                    | "MatPow"
                    | "HadamardProduct"
                    | "KroneckerProduct"
                    | "BlockDiagMatrix"
            )
            && let Some(cls) = bela_matrices::expressions::MatClass::from_name(name)
        {
            let args = self.args()?;
            return Ok(Val::Expr(bela_matrices::expressions::new::construct(
                self.c,
                cls,
                args,
                Default::default(),
            )?));
        }
        if !names::is_global(name) {
            // `auto_symbol`: a Symbol, or an undefined Function when called.
            if !call {
                return Ok(Val::Expr(self.c.symbol(name)));
            }
            let args = self.args()?;
            let f = FunctionHead::undefined(name, &[])?;
            return Ok(Val::Expr(self.c.apply(&f, &args)?));
        }
        // `Q.<name>` and `Q.<name>(args)`: a predicate, applied unevaluated.
        if name == "Q" && !call && self.peek_op() == Some(".") {
            let Some(Tok::Name(p)) = self.toks.get(self.pos + 1).cloned() else {
                return Err(syntax());
            };
            let pred = crate::predicate::Pred::from_name(&p)
                .ok_or_else(|| unsupported(format!("Q.{p}")))?;
            self.pos += 2;
            if self.eat("(") {
                let args = self.args()?;
                return Ok(Val::Expr(self.c.q(pred, &args)));
            }
            return Ok(Val::Expr(self.c.predicate(pred)));
        }
        if !call {
            if let Some(s) = constant(name) {
                return Ok(Val::Expr(self.c.special(s)));
            }
            // The namespace's singleton sets (`Reals`, `Integers`, ...).
            return match bela_sets::set_class(name) {
                Some(k) if k.is_singleton_set() => Ok(Val::Expr(self.c.set_singleton(k))),
                _ => Err(unsupported(format!("name {name}"))),
            };
        }
        let args = self.args()?;
        let c = self.c;
        let e = match name {
            "sqrt" => match &args[..] {
                [a] => c.sqrt(a)?,
                _ => return Err(unsupported("sqrt arguments")),
            },
            "abs" => match &args[..] {
                [a] => c.func(Func::Abs, std::slice::from_ref(a))?,
                _ => return Err(unsupported("abs arguments")),
            },
            "Eq" | "Ne" | "Lt" | "Le" | "Gt" | "Ge" => {
                let k = match name {
                    "Eq" => Compound::Equality,
                    "Ne" => Compound::Unequality,
                    "Lt" => Compound::StrictLessThan,
                    "Le" => Compound::LessThan,
                    "Gt" => Compound::StrictGreaterThan,
                    _ => Compound::GreaterThan,
                };
                match &args[..] {
                    [a, b] => c.relational(k, a, b)?,
                    _ => return Err(unsupported(format!("{name} arguments"))),
                }
            }
            "Tuple" => c.tuple_(args),
            "diff" | "Derivative" => derivative(c, &args, name == "diff")?,
            "UnevaluatedExpr" => match &args[..] {
                [arg] => c.unevaluated_expr(arg)?,
                _ => return Err(unsupported("UnevaluatedExpr arguments")),
            },
            // The logic classes, as their constructors evaluate them.
            "And" | "Or" | "Not" | "Xor" | "Implies" | "Equivalent" | "ITE" | "Nand" | "Nor" => {
                c.logic_new(name, args, true)?
            }
            // Constructors with limits and sets, as SymPy's classes build
            // them (`Integral(x, (x, 0, 1))` stays unevaluated).
            "Sum" | "Product" | "Integral" | "O" | "Order" | "Interval" | "FiniteSet" | "Union"
            | "Range" | "Intersection" | "Lambda" => {
                crate::ext::by_name::call(c, name, &args, &[])?
                    .ok_or_else(|| unsupported(format!("{name} result")))?
            }
            name if bela_sets::set_class(name).is_some() => c.set_new(
                bela_sets::set_class(name).expect("checked set constructor"),
                args,
                true,
            )?,
            // `RootSum(expr, func, x)` of a `Lambda` (a function class is
            // left to the host).
            "RootSum" => match &args[..] {
                [e] => crate::ext::polys::polys().rootsum_new(c, e, None, None, true, false)?,
                [e, f, rest @ ..] if rest.len() <= 1 && crate::lambda::is_lambda(f) => {
                    crate::ext::polys::polys().rootsum_new(
                        c,
                        e,
                        Some(f),
                        rest.first(),
                        true,
                        false,
                    )?
                }
                _ => return Err(unsupported("RootSum arguments")),
            },
            // `hyper(ap, bq, z)` and `meijerg(...)` through their
            // constructors (parameter checks, cancellation and ordering).
            "hyper" if args.len() == 3 => {
                let items = |v: &Expr| match v.node() {
                    crate::Node::Compound(Compound::Tuple, xs) => Ok(xs.to_vec()),
                    _ => Err(Fail::Core(crate::Error::Type(format!(
                        "sympy.core.containers.Tuple() argument after * must be an iterable, not {}",
                        crate::order::class_name(v)
                    )))),
                };
                c.hyper_new(&items(&args[0])?, &items(&args[1])?, &args[2], true)?
            }
            "meijerg" => meijerg(c, &args)?,
            // `Piecewise((e, cond), ...)`: the tuples are `ExprCondPair`s.
            "Piecewise" => {
                let mut pairs = Vec::with_capacity(args.len());
                for a in &args {
                    match a.node() {
                        crate::Node::Compound(Compound::Tuple, ec) if ec.len() == 2 => {
                            pairs.push(c.expr_cond_pair_new(&ec[0], &ec[1])?);
                        }
                        _ => return Err(unsupported("Piecewise arguments")),
                    }
                }
                c.func(Func::Piecewise, &pairs)?
            }
            _ => match Func::from_name(name) {
                // A class whose optional arguments the engine spells out
                // (`Heaviside(x)`) is left to Python.
                Some(f) if !f.is_native_special() => c.func(f, &args).map_err(|e| match e {
                    crate::Error::Arity { .. } | crate::Error::FunctionArity { .. } => {
                        unsupported(format!("{name} with {} arguments", args.len()))
                    }
                    e => Fail::Core(e),
                })?,
                _ => return Err(unsupported(format!("function {name}"))),
            },
        };
        Ok(Val::Expr(e))
    }

    fn held_negate(&self, expression: Expr) -> Result<Expr, Fail> {
        Ok(self
            .c
            .mul_unevaluated(vec![self.c.integer(-1), expression])?)
    }

    fn held_comparison(&mut self, lhs: Val) -> Result<Val, Fail> {
        let mut left = lhs;
        let mut links = Vec::new();
        let mut direction = None;
        while let Some(op) = self.peek_op() {
            let (relation, increasing) = match op {
                "<" => (Compound::StrictLessThan, true),
                "<=" => (Compound::LessThan, true),
                ">" => (Compound::StrictGreaterThan, false),
                ">=" => (Compound::GreaterThan, false),
                // These tokens are math syntax here, not Python's structural
                // comparisons. Equality cannot be mixed into an order chain.
                "==" | "!=" if links.is_empty() => {
                    self.pos += 1;
                    let rhs = self.bitor()?;
                    if matches!(self.peek_op(), Some("<" | "<=" | ">" | ">=" | "==" | "!=")) {
                        return Err(unsupported("cannot chain symbolic equality"));
                    }
                    let k = if op == "==" {
                        Compound::Equality
                    } else {
                        Compound::Unequality
                    };
                    return Ok(Val::Expr(self.c.logic_unevaluated(
                        k,
                        vec![self.expr_of(left)?, self.expr_of(rhs)?],
                    )?));
                }
                "==" | "!=" => return Err(unsupported("cannot chain symbolic equality")),
                _ => break,
            };
            if direction.is_some_and(|previous| previous != increasing) {
                return Err(unsupported("mixed directions in comparison chain"));
            }
            direction = Some(increasing);
            self.pos += 1;
            let rhs = self.bitor()?;
            let (a, b) = (self.expr_of(left)?, self.expr_of(rhs)?);
            arith_operand(&a)?;
            arith_operand(&b)?;
            links.push(self.c.logic_unevaluated(relation, vec![a, b.clone()])?);
            left = Val::Expr(b);
        }
        match links.len() {
            0 => Ok(left),
            1 => Ok(Val::Expr(links.pop().unwrap())),
            _ => Ok(Val::Expr(self.c.logic_unevaluated(Compound::And, links)?)),
        }
    }

    /// Accept only the checked native Symbol constructor, not host calls.
    fn held_symbol(&mut self) -> Result<Val, Fail> {
        let invalid = || native_signature("Symbol");
        let Some(Tok::Str(name)) = self.peek().cloned() else {
            return Err(invalid());
        };
        self.pos += 1;
        let mut scripts: bela_core::symbol_scripts::Scripts = Default::default();
        let mut domain = None;
        while !self.eat(")") {
            self.expect(",")?;
            if self.eat(")") {
                break;
            }
            let Some(Tok::Name(key)) = self.peek().cloned() else {
                return Err(invalid());
            };
            self.pos += 1;
            self.expect("=")?;
            if key == "domain" {
                if domain.is_some() {
                    return Err(invalid());
                }
                let Some(Tok::Name(set)) = self.peek() else {
                    return Err(invalid());
                };
                let kind = match set.as_str() {
                    "Complexes" => Compound::Complexes,
                    "Reals" => Compound::Reals,
                    "Rationals" => Compound::Rationals,
                    "Integers" => Compound::Integers,
                    "PositiveIntegers" => Compound::Naturals,
                    "NonNegativeIntegers" => Compound::Naturals0,
                    _ => return Err(invalid()),
                };
                domain = Some(self.c.set_singleton(kind));
            } else {
                let index = bela_core::symbol_scripts::OPTIONS
                    .iter()
                    .position(|&option| option == key)
                    .ok_or_else(invalid)?;
                let Some(Tok::Str(value)) = self.peek().cloned() else {
                    return Err(invalid());
                };
                if scripts[index].replace(value).is_some() {
                    return Err(invalid());
                }
            }
            self.pos += 1;
        }
        let build = self.symbols.scripted.expect("checked by held_name");
        Ok(Val::Expr(build(self.c, &name, scripts, domain.as_ref())?))
    }

    fn held_name(&mut self, name: &str, call: bool) -> Result<Val, Fail> {
        use bela_core::native_names::{
            CONSTANTS, Form, canonical_name, former_greek_function, missing_name_hint, native_call,
            sympy_only,
        };

        let c = self.c;
        let constant = CONSTANTS
            .iter()
            .find(|(_, native)| *native == canonical_name(name));
        if sympy_only(name) && (call || former_greek_function(name).is_none()) {
            return Err(sympy_spelling(name));
        }
        if !call {
            return Ok(Val::Expr(if let Some(&(special, _)) = constant {
                c.special(special)
            } else if let Some(value) = c.lookup_native_symbol(name)? {
                value
            } else if let Some(hint) = missing_name_hint("constant", name) {
                return Err(Fail::Core(Error::Name(format!(
                    "name '{name}' is not defined{hint}"
                ))));
            } else {
                (self.symbols.plain)(c, name)?
            }));
        }
        if constant.is_some() {
            return Err(Fail::Syntax(format!(
                "{name} is a constant, not a function"
            )));
        }
        if name == "Symbol"
            && self.symbols.scripted.is_some()
            && matches!(self.peek(), Some(Tok::Str(_)))
        {
            return self.held_symbol();
        }
        let (mut args, mut keywords) = self.native_args()?;
        if let Some(root) = bela_core::native_roots::NativeRoot::from_name(name) {
            if !keywords.is_empty() {
                // Root constructors use the named parameters x and n in
                // the same order as their positional parameters.
                let names = &["x", "n"][..root.arity()];
                for key in names.iter().skip(args.len()) {
                    let i = keywords
                        .iter()
                        .position(|(spelling, _)| spelling.as_str() == *key)
                        .ok_or_else(|| native_signature(name))?;
                    args.push(keywords.remove(i).1);
                }
                if !keywords.is_empty() {
                    return Err(native_signature(name));
                }
            }
            return Ok(Val::Expr(root.hold(c, &args)?));
        }
        if name == "log" {
            if args.len() != 1 || keywords.len() != 1 || keywords[0].0 != "base" {
                return Err(sympy_spelling("log without base="));
            }
            args.push(keywords.pop().unwrap().1);
            return Ok(Val::Expr(c.func_unevaluated(Func::Log, &args)?));
        }
        if name == "bernoulli_polynomial" {
            // A native spelling for the two-argument Bernoulli node, not
            // a rewrite of the dialect's bernoulli(n) constructor.
            let ([x], [(key, n)]) = (args.as_slice(), keywords.as_slice()) else {
                return Err(native_signature(name));
            };
            if key != "degree" {
                return Err(native_signature(name));
            }
            return Ok(Val::Expr(
                c.func_unevaluated(Func::Bernoulli, &[n.clone(), x.clone()])?,
            ));
        }
        if let Some((f, form)) = native_call(name) {
            let ordered = match form {
                Form::Direct | Form::DirectWithDisplay(_) if keywords.is_empty() => args,
                Form::Parameter(key)
                    if args.len() == 1 && keywords.len() == 1 && keywords[0].0 == key =>
                {
                    vec![keywords.pop().unwrap().1, args.pop().unwrap()]
                }
                Form::Parameter(key)
                    if name == f.name() && args.len() == 2 && keywords.is_empty() =>
                {
                    return Err(sympy_spelling(&format!("{name} without {key}=")));
                }
                Form::Custom => return Ok(Val::Expr(native_custom(c, f, args, keywords)?)),
                _ => return Err(native_signature(name)),
            };
            return Ok(Val::Expr(c.func_unevaluated(f, &ordered)?));
        }
        if !keywords.is_empty() {
            return Err(native_signature(name));
        }
        let e = match (name, args.as_slice()) {
            ("sqrt", [a]) => c.raw_pow(a, &c.half()),
            ("Pow", [a, b]) => {
                arith_operand(a)?;
                arith_operand(b)?;
                c.raw_pow(a, b)
            }
            (op @ ("Add" | "Mul"), _) => {
                for a in &args {
                    arith_operand(a)?;
                }
                if op == "Add" {
                    c.add_unevaluated(args)?
                } else {
                    c.mul_unevaluated(args)?
                }
            }
            ("Tuple", _) => c.tuple_(args),
            ("Equal" | "NotEqual" | "Lt" | "Le" | "Gt" | "Ge", [_, _]) => {
                let k = match name {
                    "Equal" => Compound::Equality,
                    "NotEqual" => Compound::Unequality,
                    "Lt" => Compound::StrictLessThan,
                    "Le" => Compound::LessThan,
                    "Gt" => Compound::StrictGreaterThan,
                    _ => Compound::GreaterThan,
                };
                c.logic_unevaluated(k, args)?
            }
            ("And" | "Or", _) | ("Not", [_]) => {
                for a in &args {
                    logic_operand(a)?;
                }
                c.logic_new(name, args, false)?
            }
            ("Float", [a]) => {
                // The binary64 value nearest the exact literal, as Python's
                // `float` reads it.
                let n = a
                    .as_number()
                    .filter(|n| !matches!(n, crate::Number::Float(_)))
                    .ok_or_else(|| unsupported("Float() takes a number literal"))?;
                c.float_mpf(n.to_mpf(53), 53, false)
            }
            ("abs", [_]) => c.func_unevaluated(Func::Abs, &args)?,
            ("ln", [_]) => c.func_unevaluated(Func::Log, &args)?,
            ("Piecewise", _) => {
                let mut pairs = Vec::new();
                for arg in &args {
                    let crate::Node::Compound(Compound::Tuple, items) = arg.node() else {
                        return Err(unsupported("expected (value, condition) in Piecewise"));
                    };
                    let [value, condition] = items.as_ref() else {
                        return Err(unsupported("expected (value, condition) in Piecewise"));
                    };
                    logic_operand(condition)?;
                    pairs.push(c.logic_unevaluated(
                        Compound::ExprCondPair,
                        vec![value.clone(), condition.clone()],
                    )?);
                }
                c.func_unevaluated(Func::Piecewise, &pairs)?
            }
            ("sqrt" | "ln" | "Equal" | "NotEqual" | "Float" | "Pow" | "Not", _) => {
                return Err(native_signature(name));
            }
            _ => match Func::from_name(name) {
                Some(f) => c.func_unevaluated(f, &args)?,
                None => match c.lookup_native_function(name)? {
                    Some(head) => c.apply_unevaluated(&head, &args)?,
                    None => {
                        if let Some(hint) = missing_name_hint("module", name) {
                            return Err(Fail::Core(Error::Name(format!(
                                "name '{name}' is not defined{hint}"
                            ))));
                        }
                        return Err(Fail::Syntax(format!(
                            "for multiplication write {name}*(x + 1); for a function declare \
                             {name} = Function(\"{name}\") first"
                        )));
                    }
                },
            },
        };
        Ok(Val::Expr(e))
    }

    /// `auto_number`: `Integer(n)`, `Float('n')`, and `*I` for imaginary
    /// literals.
    fn number(&self, s: &str) -> Result<Expr, Fail> {
        let c = self.c;
        let (body, imag) = match s.strip_suffix(['j', 'J']) {
            Some(b) => (b, true),
            None => (s, false),
        };
        let lower = body.to_ascii_lowercase();
        let radix = ["0x", "0o", "0b"]
            .iter()
            .zip([16, 8, 2])
            .find(|(p, _)| lower.starts_with(**p));
        let value = if let Some((_, r)) = radix {
            let digits: String = body[2..].chars().filter(|ch| *ch != '_').collect();
            let v = num_bigint::BigInt::parse_bytes(digits.as_bytes(), r)
                .ok_or_else(|| Fail::Syntax("invalid number".into()))?;
            c.integer(crate::Integer::from(v))
        } else if body.contains('.') || lower.contains('e') {
            if body.contains('_') {
                return Err(unsupported("a float with underscores"));
            }
            if self.held {
                // Native text reads decimal literals exactly ("0.1" is 1/10);
                // a float is written `Float(0.1)`.
                exact_decimal(c, body)?
            } else {
                float(c, body)?
            }
        } else {
            if body.len() > 1
                && body.starts_with('0')
                && body.chars().any(|ch| ch != '0' && ch != '_')
            {
                return Err(Fail::Syntax(
                    "leading zeros in decimal integer literals".into(),
                ));
            }
            let digits: String = body.chars().filter(|ch| *ch != '_').collect();
            c.integer(
                digits
                    .parse::<crate::Integer>()
                    .map_err(|_| Fail::Syntax("invalid number".into()))?,
            )
        };
        if imag {
            Ok(c.mul([value, c.special(Special::ImaginaryUnit)])?)
        } else {
            Ok(value)
        }
    }
}

/// `diff(e, x, 2, y)` (evaluated) or `Derivative(e, x, 2, y)`: the
/// variables, each optionally followed by an integer count.
/// `meijerg.__new__(*args)`: five arguments or `(an, ap), (bm, bq), z`.
fn meijerg(c: &Context, args: &[Expr]) -> Result<Expr, Fail> {
    let type_error = |m: String| Fail::Core(crate::Error::Type(m));
    let tuple = |v: &Expr| match v.node() {
        crate::Node::Compound(Compound::Tuple, xs) => Some(xs.to_vec()),
        _ => None,
    };
    // `ordered(i)` iterates each parameter list.
    let items = |v: &Expr| {
        tuple(v).ok_or_else(|| {
            type_error(format!(
                "'{}' object is not iterable",
                crate::order::class_name(v)
            ))
        })
    };
    // `tr(p)`: `len(p) != 2` is "wrong argument".
    let pair = |p: &Expr| -> Result<(Vec<Expr>, Vec<Expr>), Fail> {
        let xs = tuple(p).ok_or_else(|| {
            type_error(format!(
                "object of type '{}' has no len()",
                crate::order::class_name(p)
            ))
        })?;
        if xs.len() != 2 {
            return Err(type_error("wrong argument".into()));
        }
        Ok((items(&xs[0])?, items(&xs[1])?))
    };
    let (an, ap, bm, bq, z) = match args {
        [an, ap, bm, bq, z] => (items(an)?, items(ap)?, items(bm)?, items(bq)?, z),
        [p, q, z] => {
            let (an, ap) = pair(p)?;
            let (bm, bq) = pair(q)?;
            (an, ap, bm, bq, z)
        }
        _ => {
            return Err(type_error(
                "args must be either as, as', bs, bs', z or as, bs, z".into(),
            ));
        }
    };
    Ok(c.meijerg_new(&an, &ap, &bm, &bq, z, true)?)
}

fn derivative(c: &Context, args: &[Expr], evaluate: bool) -> Result<Expr, Fail> {
    let Some((e, vars)) = args.split_first() else {
        return Err(unsupported("derivative arguments"));
    };
    let mut vc: Vec<(Expr, Expr)> = vec![];
    for v in vars {
        match v.as_number() {
            Some(crate::Number::Integer(_)) if !vc.is_empty() => {
                vc.last_mut().expect("a variable").1 = v.clone();
            }
            _ if matches!(v.node(), crate::Node::Symbol(_)) => vc.push((v.clone(), c.integer(1))),
            _ => return Err(unsupported("derivative variables")),
        }
    }
    if vc.is_empty() {
        return Err(unsupported("derivative without variables"));
    }
    Ok(c.derivative(e, &vc, evaluate)?)
}

/// The exact rational value of a decimal literal (`1.5e-3` is 3/2000).
fn exact_decimal(c: &Context, s: &str) -> Result<Expr, Fail> {
    let (p, q) = bela_core::number::decimal::exact_decimal_ratio(s)?
        .ok_or_else(|| Fail::Syntax("invalid number".into()))?;
    Ok(c.rational(crate::Integer::from(p), crate::Integer::from(q))?)
}

/// `Float('s')` of a decimal literal: SymPy's precision is that of its
/// significant digits (the mantissa's, trailing zeros included), at least
/// 15 digits.
fn float(c: &Context, s: &str) -> Result<Expr, Fail> {
    float_literal(c, s, None)
}

/// A decimal literal as a `Float` of `digits` significant digits, or by
/// default SymPy's precision for `Float('s')` (above).
pub fn float_literal(c: &Context, s: &str, requested: Option<i64>) -> Result<Expr, Fail> {
    use crate::bela_mp::{Rnd, mpf};
    let prec = match requested {
        None => {
            let value = bela_core::number::decimal::infer_decimal_float(s, false)
                .map_err(|_| unsupported(format!("float {s}")))?;
            if let Some((m, prec)) = value {
                return Ok(c.float_mpf(m, prec, false));
            }
            crate::dps_to_prec(15)
        }
        Some(dps) => crate::dps_to_prec(dps),
    };
    let m = mpf::from_str(s, prec, Rnd::Nearest).map_err(|_| unsupported(format!("float {s}")))?;
    Ok(c.float_mpf(m, prec, false))
}
