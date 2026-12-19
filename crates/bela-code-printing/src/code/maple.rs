//! SymPy's `MapleCodePrinter` (`maple_code`).

use super::settings::{CodeSettings, Known};
use super::{CodePrinter, Item, PrintError, R};
use crate::display::precedence::precedence;
use crate::display::precedence::{self};
use crate::expr::{Expr, Node, Special};
use crate::number::Number;
use bela_matrices as matrices;
use bela_matrices::MatClass;

/// The functions Maple calls by the same name.
const SAME: &[&str] = &[
    "sin",
    "cos",
    "tan",
    "sec",
    "csc",
    "cot",
    "sinh",
    "cosh",
    "tanh",
    "sech",
    "csch",
    "coth",
    "exp",
    "floor",
    "factorial",
    "bernoulli",
    "euler",
    "fibonacci",
    "gcd",
    "lcm",
    "conjugate",
    "Ci",
    "Chi",
    "Ei",
    "Li",
    "Si",
    "Shi",
    "erf",
    "erfc",
    "harmonic",
    "LambertW",
    "sqrt",
];

const RENAMED: &[(&str, &str)] = &[
    ("Abs", "abs"),
    ("log", "ln"),
    ("asin", "arcsin"),
    ("acos", "arccos"),
    ("atan", "arctan"),
    ("asec", "arcsec"),
    ("acsc", "arccsc"),
    ("acot", "arccot"),
    ("asinh", "arcsinh"),
    ("acosh", "arccosh"),
    ("atanh", "arctanh"),
    ("asech", "arcsech"),
    ("acsch", "arccsch"),
    ("acoth", "arccoth"),
    ("ceiling", "ceil"),
    ("Max", "max"),
    ("Min", "min"),
    ("factorial2", "doublefactorial"),
    ("RisingFactorial", "pochhammer"),
    ("besseli", "BesselI"),
    ("besselj", "BesselJ"),
    ("besselk", "BesselK"),
    ("bessely", "BesselY"),
    ("hankelh1", "HankelH1"),
    ("hankelh2", "HankelH2"),
    ("airyai", "AiryAi"),
    ("airybi", "AiryBi"),
    ("appellf1", "AppellF1"),
    ("fresnelc", "FresnelC"),
    ("fresnels", "FresnelS"),
    ("lerchphi", "LerchPhi"),
];

pub(crate) fn init_defaults(s: &mut CodeSettings) {
    s.inline = true;
    s.allow_unknown_functions = true;
    s.strict = true;
    s.known_functions = RENAMED
        .iter()
        .map(|(k, v)| (k.to_string(), Known::Name(v.to_string())))
        .chain(
            SAME.iter()
                .map(|f| (f.to_string(), Known::Name(f.to_string()))),
        )
        .collect();
    s.language = "maple".into();
}

fn is_true(c: &Expr) -> bool {
    matches!(c.node(), Node::Special(Special::True))
}

pub(super) fn call(p: &mut CodePrinter, name: &str, e: &Expr) -> R<String> {
    let a = e.args();
    match name {
        "Tuple" => {
            let items: Vec<Item> = a.iter().cloned().map(Item::Expr).collect();
            p.print_item(&Item::PyList(items))
        }
        "Pow" => {
            let (b, x) = (&a[0], &a[1]);
            let prec = precedence(e);
            let eq = super::js::equal_valued;
            if eq(x, -1, 1) {
                return Ok(format!("1/{}", p.parenthesize(b, prec)?));
            }
            if eq(x, 1, 2) {
                return Ok(format!("sqrt({})", p.print(b)?));
            }
            if eq(x, -1, 2) {
                return Ok(format!("1/sqrt({})", p.print(b)?));
            }
            Ok(format!(
                "{}^{}",
                p.parenthesize(b, prec)?,
                p.parenthesize(x, prec)?
            ))
        }
        "Piecewise" => {
            if !a.last().is_some_and(|pair| is_true(&pair.args()[1])) {
                return Err(PrintError::Value(
                    "All Piecewise expressions must contain an (expr, True) statement to be used as a default condition. Without one, the generated expression may not evaluate to anything under some condition."
                        .into(),
                ));
            }
            let mut parts = Vec::new();
            for pair in a {
                let (x, c) = (&pair.args()[0], &pair.args()[1]);
                parts.push(if is_true(c) {
                    p.print(x)?
                } else {
                    format!("{}, {}", p.print(c)?, p.print(x)?)
                });
            }
            Ok(format!("piecewise({})", parts.join(", ")))
        }
        "Rational" => match e.as_number() {
            Some(Number::Rational(r)) => Ok(format!("{}/{}", r.numer(), r.denom())),
            _ => Ok(format!("{}/1", crate::display::to_str(e))),
        },
        "Relational" => {
            let prec = precedence(e);
            let (l, r) = (p.parenthesize(&a[0], prec)?, p.parenthesize(&a[1], prec)?);
            let op = match super::python::rel_op(e) {
                "==" => "=",
                "!=" => "<>",
                op => op,
            };
            Ok(format!("{l} {op} {r}"))
        }
        "NumberSymbol" => match e.node() {
            Node::Special(Special::Pi) => Ok("Pi".into()),
            Node::Special(Special::E) => Ok("exp(1)".into()),
            Node::Special(Special::Catalan) => Ok("Catalan".into()),
            Node::Special(Special::EulerGamma) => Ok("gamma".into()),
            Node::Special(Special::GoldenRatio) => Ok("(1/2 + (1/2)*sqrt(5))".into()),
            _ => Err(PrintError::KeyObject(e.clone())),
        },
        "NegativeInfinity" => Ok("-infinity".into()),
        "Infinity" => Ok("infinity".into()),
        "BooleanTrue" => Ok("true".into()),
        "BooleanFalse" => Ok("false".into()),
        "NaN" => Ok("undefined".into()),
        "MatrixElement" => {
            let s = p.parenthesize_strict(&a[0], precedence::ATOM)?;
            let c = e.context();
            let i = p.print(&c.add([a[1].clone(), c.one()])?)?;
            let j = p.print(&c.add([a[2].clone(), c.one()])?)?;
            Ok(format!("{s}[{i}, {j}]"))
        }
        "MatrixBase" | "SparseRepMatrix" => {
            let sparse = matrices::expressions::is(e, MatClass::ImmutableSparseMatrix);
            matrix(p, e, sparse)
        }
        "Identity" => {
            let (n, _) = matrices::shape(e)?;
            match n.as_number() {
                Some(Number::Integer(k)) => {
                    let k = k.to_i64().unwrap_or(0) as usize;
                    let c = e.context();
                    let rows: Vec<Item> = (0..k)
                        .map(|i| {
                            Item::PyList(
                                (0..k)
                                    .map(|j| Item::Expr(if i == j { c.one() } else { c.zero() }))
                                    .collect(),
                            )
                        })
                        .collect();
                    if k == 0 {
                        return Ok("Matrix([], storage = sparse)".into());
                    }
                    Ok(format!(
                        "Matrix({}, storage = sparse)",
                        p.print_item(&Item::PyList(rows))?
                    ))
                }
                _ => Ok(format!("Matrix({}, shape = identity)", p.print(&n)?)),
            }
        }
        "MatMul" => {
            let prec = precedence(e);
            let mut factors = a.to_vec();
            let first_is_matrix = matrices::is_matrix(&factors[0]);
            let konst = if first_is_matrix {
                None
            } else {
                Some(factors.remove(0))
            };
            let parts: Vec<String> = factors
                .iter()
                .map(|m| p.parenthesize(m, prec))
                .collect::<R<_>>()?;
            match konst {
                Some(k) if !k.is_one() => Ok(format!(
                    "{}*{}",
                    crate::display::to_str(&k),
                    parts.join(".")
                )),
                _ => Ok(parts.join(".")),
            }
        }
        "MatPow" => Ok(format!(
            "MatrixPower({}, {})",
            p.print(&a[0])?,
            p.print(&a[1])?
        )),
        "HadamardProduct" => {
            let prec = precedence(e);
            let parts: Vec<String> = a
                .iter()
                .map(|m| p.parenthesize(m, prec))
                .collect::<R<_>>()?;
            Ok(parts.join("*"))
        }
        "Derivative" => {
            let (f, vc) = (&a[0], &a[1]);
            let (var, order) = (&vc.args()[0], &vc.args()[1]);
            let second = if order.is_one() {
                p.print(var)?
            } else {
                format!("{}${}", p.print(var)?, p.print(order)?)
            };
            Ok(format!("diff({}, {second})", p.print(f)?))
        }
        _ => p.not_supported(e),
    }
}

/// `_get_matrix(expr, sparse)`.
fn matrix(p: &mut CodePrinter, e: &Expr, sparse: bool) -> R<String> {
    let storage = if sparse { "sparse" } else { "rectangular" };
    let (r, c) = matrices::shape(e)?;
    if r.is_zero() || c.is_zero() {
        return Ok(format!("Matrix([], storage = {storage})"));
    }
    let rows = super::python::tolist(e)?;
    Ok(format!(
        "Matrix({}, storage = {storage})",
        p.print_item(&rows)?
    ))
}

pub(super) fn call_item(p: &mut CodePrinter, name: &str, item: &Item) -> Option<R<String>> {
    match (name, item) {
        ("tuple", Item::PyTuple(v)) => Some(p.print_item(&Item::PyList(v.clone()))),
        ("Assignment", Item::Assign(lhs, rhs)) => Some((|| {
            Ok(format!("{} := {}", p.print_item(lhs)?, p.print_item(rhs)?))
        })()),
        _ => None,
    }
}
