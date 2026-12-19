//! SymPy's `JavascriptCodePrinter` (`jscode`).

use super::settings::{CodeSettings, Known};
use super::{CodePrinter, Item, R};
use crate::assume::{Fact, ask};
use crate::display::precedence::precedence;
use crate::display::precedence::{self};
use crate::expr::{Context, Expr};
use crate::number::Number;

/// `jscode.known_functions`.
const KNOWN: &[(&str, &str)] = &[
    ("Abs", "Math.abs"),
    ("acos", "Math.acos"),
    ("acosh", "Math.acosh"),
    ("asin", "Math.asin"),
    ("asinh", "Math.asinh"),
    ("atan", "Math.atan"),
    ("atan2", "Math.atan2"),
    ("atanh", "Math.atanh"),
    ("ceiling", "Math.ceil"),
    ("cos", "Math.cos"),
    ("cosh", "Math.cosh"),
    ("exp", "Math.exp"),
    ("floor", "Math.floor"),
    ("log", "Math.log"),
    ("Max", "Math.max"),
    ("Min", "Math.min"),
    ("sign", "Math.sign"),
    ("sin", "Math.sin"),
    ("sinh", "Math.sinh"),
    ("tan", "Math.tan"),
    ("tanh", "Math.tanh"),
];

pub(crate) fn init_defaults(s: &mut CodeSettings) {
    s.contract = true;
    s.strict = true;
    s.known_functions = KNOWN
        .iter()
        .map(|(k, v)| (k.to_string(), Known::Name(v.to_string())))
        .collect();
    s.language = "JavaScript".into();
}

/// `equal_valued(x, num/den)`.
pub(super) fn equal_valued(x: &Expr, num: i64, den: i64) -> bool {
    match x.as_number() {
        Some(n @ Number::Float(_)) => n.to_f64() * den as f64 == num as f64,
        Some(_) => super::python::is_rational(x, num, den),
        None => false,
    }
}

pub(super) fn call(p: &mut CodePrinter, name: &str, e: &Expr) -> R<String> {
    let a = e.args();
    match name {
        "Pow" => {
            let (b, x) = (&a[0], &a[1]);
            let prec = precedence(e);
            if equal_valued(x, -1, 1) {
                return Ok(format!("1/{}", p.parenthesize(b, prec)?));
            }
            if equal_valued(x, 1, 2) {
                return Ok(format!("Math.sqrt({})", p.print(b)?));
            }
            if super::python::is_rational(x, 1, 3) {
                return Ok(format!("Math.cbrt({})", p.print(b)?));
            }
            Ok(format!("Math.pow({}, {})", p.print(b)?, p.print(x)?))
        }
        "Rational" => match e.as_number() {
            Some(Number::Rational(r)) => Ok(format!("{}/{}", r.numer(), r.denom())),
            _ => Ok(format!("{}/1", crate::display::to_str(e))),
        },
        "Mod" => {
            let prec = precedence(e);
            let (sn, sd) = (
                p.parenthesize(&a[0], prec)?,
                p.parenthesize(&a[1], super::base::mod_divisor_precedence(&a[1]))?,
            );
            let nonneg = |x: &Expr| ask(x, Fact::Nonnegative) == Some(true);
            let nonpos = |x: &Expr| ask(x, Fact::Nonpositive) == Some(true);
            if (nonneg(&a[0]) && nonneg(&a[1])) || (nonpos(&a[0]) && nonpos(&a[1])) {
                return Ok(format!("{sn} % {sd}"));
            }
            Ok(format!("(({sn} % {sd}) + {sd}) % {sd}"))
        }
        "Relational" => {
            let (l, r) = (p.print(&a[0])?, p.print(&a[1])?);
            Ok(format!("{l} {} {r}", super::python::rel_op(e)))
        }
        "Exp1" => Ok("Math.E".into()),
        "Pi" => Ok("Math.PI".into()),
        "Infinity" => Ok("Number.POSITIVE_INFINITY".into()),
        "NegativeInfinity" => Ok("Number.NEGATIVE_INFINITY".into()),
        "Piecewise" => {
            let pairs = super::python::pieces(e);
            super::c::piecewise(p, &pairs)
        }
        "MatrixElement" => flat_element(p, e),
        _ => p.not_supported(e),
    }
}

pub(super) fn call_item(p: &mut CodePrinter, name: &str, item: &Item) -> Option<R<String>> {
    match (name, item) {
        ("Piecewise", Item::Piecewise(pairs)) => Some(super::c::piecewise(p, pairs)),
        _ => None,
    }
}

/// `parent[j + i*cols]`, as the C-like printers print a matrix element.
pub(super) fn flat_element(p: &mut CodePrinter, e: &Expr) -> R<String> {
    let a = e.args();
    let s = p.parenthesize_strict(&a[0], precedence::ATOM)?;
    let (_, cols) = bela_matrices::shape(&a[0])?;
    let c = Context::global();
    let idx = c.add([a[2].clone(), c.mul([a[1].clone(), cols])?])?;
    Ok(format!("{s}[{}]", crate::display::to_str(&idx)))
}

pub(super) fn declare_number_const(p: &mut CodePrinter, name: &str, value: &Expr) -> R<String> {
    let v = value
        .context()
        .evalf(value, p.s.precision, &Default::default())
        .map_err(|err| super::PrintError::Value(format!("{err:?}")))?;
    Ok(format!("var {name} = {};", crate::display::to_str(&v)))
}
