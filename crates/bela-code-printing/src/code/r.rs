//! SymPy's `RCodePrinter` (`rcode`).

use super::settings::{CodeSettings, Known};
use super::{CodePrinter, Item, R};
use crate::display::precedence::precedence;
use crate::expr::{Expr, Node, Special};
use crate::number::Number;
use crate::rewrite::Target;
use bela_matrices as matrices;
use bela_matrices::MatClass;

/// `rcode.known_functions`.
const KNOWN: &[(&str, &str)] = &[
    ("Abs", "abs"),
    ("sin", "sin"),
    ("cos", "cos"),
    ("tan", "tan"),
    ("asin", "asin"),
    ("acos", "acos"),
    ("atan", "atan"),
    ("atan2", "atan2"),
    ("exp", "exp"),
    ("log", "log"),
    ("erf", "erf"),
    ("sinh", "sinh"),
    ("cosh", "cosh"),
    ("tanh", "tanh"),
    ("asinh", "asinh"),
    ("acosh", "acosh"),
    ("atanh", "atanh"),
    ("floor", "floor"),
    ("ceiling", "ceiling"),
    ("sign", "sign"),
    ("Max", "max"),
    ("Min", "min"),
    ("factorial", "factorial"),
    ("gamma", "gamma"),
    ("digamma", "digamma"),
    ("trigamma", "trigamma"),
    ("beta", "beta"),
    ("sqrt", "sqrt"),
];

/// `rcode.reserved_words`.
pub const RESERVED: &[&str] = &[
    "if",
    "else",
    "repeat",
    "while",
    "function",
    "for",
    "in",
    "next",
    "break",
    "TRUE",
    "FALSE",
    "NULL",
    "Inf",
    "NaN",
    "NA",
    "NA_integer_",
    "NA_real_",
    "NA_complex_",
    "NA_character_",
    "volatile",
];

pub(crate) fn init_defaults(s: &mut CodeSettings) {
    s.contract = true;
    s.strict = true;
    s.precision = 15;
    s.known_functions = KNOWN
        .iter()
        .map(|(k, v)| (k.to_string(), Known::Name(v.to_string())))
        .collect();
    s.reserved_words = RESERVED.iter().map(|w| w.to_string()).collect();
    s.language = "R".into();
}

pub(super) fn call(p: &mut CodePrinter, name: &str, e: &Expr) -> R<String> {
    let a = e.args();
    match name {
        "Pow" => {
            if p.s.known("Pow").is_some() {
                return super::base::print_function(p, e);
            }
            let (b, x) = (&a[0], &a[1]);
            let prec = precedence(e);
            if super::js::equal_valued(x, -1, 1) {
                return Ok(format!("1.0/{}", p.parenthesize(b, prec)?));
            }
            if super::js::equal_valued(x, 1, 2) {
                return Ok(format!("sqrt({})", p.print(b)?));
            }
            Ok(format!(
                "{}^{}",
                p.parenthesize(b, prec)?,
                p.parenthesize(x, prec)?
            ))
        }
        "Rational" => match e.as_number() {
            Some(Number::Rational(r)) => Ok(format!("{}.0/{}.0", r.numer(), r.denom())),
            _ => Ok(format!("{}.0/1.0", crate::display::to_str(e))),
        },
        "Exp1" => Ok("exp(1)".into()),
        "Pi" => Ok("pi".into()),
        "Infinity" => Ok("Inf".into()),
        "NegativeInfinity" => Ok("-Inf".into()),
        "Piecewise" => {
            let pairs = super::python::pieces(e);
            piecewise(p, &pairs)
        }
        "ITE" => {
            let pw = e.context().rewrite(e, Target::Piecewise)?;
            p.print(&pw)
        }
        "MatrixElement" => super::js::flat_element(p, e),
        "Symbol" => {
            let name = super::base::code_symbol(p, e)?;
            if p.s.dereference.contains(e) {
                return Ok(format!("(*{name})"));
            }
            Ok(name)
        }
        "Relational" => {
            let (l, r) = (p.print(&a[0])?, p.print(&a[1])?);
            Ok(format!("{l} {} {r}", super::python::rel_op(e)))
        }
        _ => p.not_supported(e),
    }
}

/// `_print_Piecewise`: nested `ifelse`.
fn piecewise(p: &mut CodePrinter, pairs: &[(Item, Expr)]) -> R<String> {
    let n = pairs.len();
    let (le, lc) = &pairs[n - 1];
    let mut code = if matches!(lc.node(), Node::Special(Special::True)) {
        p.print_item(le)?
    } else {
        format!("ifelse({},{},NA)", p.print(lc)?, p.print_item(le)?)
    };
    for (e, c) in pairs[..n - 1].iter().rev() {
        code = format!("ifelse({},{},{code})", p.print(c)?, p.print_item(e)?);
    }
    Ok(code)
}

pub(super) fn call_item(p: &mut CodePrinter, name: &str, item: &Item) -> Option<R<String>> {
    match (name, item) {
        ("Assignment", Item::Assign(lhs, rhs)) => Some(assignment(p, lhs, rhs)),
        ("Piecewise", Item::Piecewise(pairs)) => Some(piecewise(p, pairs)),
        _ => None,
    }
}

/// `_print_Assignment`: a matrix symbol element by element, without
/// `Piecewise` statements.
fn assignment(p: &mut CodePrinter, lhs: &Item, rhs: &Item) -> R<String> {
    if let (Item::Expr(l), Item::Expr(r)) = (lhs, rhs)
        && matrices::expressions::is(l, MatClass::MatrixSymbol)
    {
        let c = l.context();
        let (rows, cols) = matrices::shape(l)?;
        let dim = |x: &Expr| match x.as_number() {
            Some(Number::Integer(i)) => i.to_i64().unwrap_or(0),
            _ => 0,
        };
        let mut lines = Vec::new();
        for i in 0..dim(&rows) {
            for j in 0..dim(&cols) {
                let (ii, jj) = (c.int(i), c.int(j));
                let el = matrices::expressions::matexpr::element(&c, l, &ii, &jj)?;
                let rv = matrices::expressions::matexpr::getitem(r, &ii, &jj)?;
                let a = Item::Assign(Box::new(Item::Expr(el)), Box::new(Item::Expr(rv)));
                lines.push(p.print_item(&a)?);
            }
        }
        return Ok(lines.join("\n"));
    }
    if let (Item::Expr(l), Item::Expr(r)) = (lhs, rhs)
        && p.s.contract
        && (super::indexed::contains(l) || super::indexed::contains(r))
    {
        return p.doprint_loops(r, Some(l));
    }
    let l = p.print_item(lhs)?;
    let r = p.print_item(rhs)?;
    Ok(format!("{l} = {r};"))
}
