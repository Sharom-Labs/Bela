//! SymPy's `RustCodePrinter` (`rust_code`): functions as method calls
//! (`x.sin()`), integers cast to floats where they meet floats, and
//! `if` expressions for `Piecewise`.
//!
//! - [`function`]: `_print_Function` and its call styles, powers.
//! - [`cast`]: the casts of `_print_Mul`, `_print_Add` and
//!   `_print_Relational`.
//! - [`prepare`]: what `rust_code` does before printing (the rewrites
//!   and `float_floor`/`float_ceiling`).
//!
//! Copyright (c) SymPy Development Team, BSD-3-Clause (the printing
//! rules).

mod cast;
mod function;
pub mod prepare;

use super::settings::{CodeSettings, Known};
use super::{CodePrinter, Item, PrintError, R};
use crate::expr::{Expr, Node, Special};
use crate::number::Number;
use crate::rewrite::Target;

pub use function::{builtin_condition, builtin_entries};

/// `rust.known_functions`: the f64 methods (the conditional `Pow` and
/// `exp` entries are [`function::builtin_pick`]'s).
const KNOWN: &[(&str, &str)] = &[
    ("float_floor", "floor"),
    ("float_ceiling", "ceil"),
    ("Abs", "abs"),
    ("log", "ln"),
    ("Max", "max"),
    ("Min", "min"),
    ("sin", "sin"),
    ("cos", "cos"),
    ("tan", "tan"),
    ("asin", "asin"),
    ("acos", "acos"),
    ("atan", "atan"),
    ("atan2", "atan2"),
    ("sinh", "sinh"),
    ("cosh", "cosh"),
    ("tanh", "tanh"),
    ("asinh", "asinh"),
    ("acosh", "acosh"),
    ("atanh", "atanh"),
    ("sqrt", "sqrt"),
];

/// The conditional entries of `rust.known_functions`, in the table's
/// order.
pub const CONDITIONAL: &[&str] = &["Pow", "exp"];

/// `rust.reserved_words`.
pub const RESERVED: &[&str] = &[
    "abstract", "as", "async", "await", "become", "box", "break", "const", "continue", "crate",
    "do", "dyn", "else", "enum", "extern", "false", "final", "fn", "for", "gen", "if", "impl",
    "in", "let", "loop", "macro", "match", "mod", "move", "mut", "override", "priv", "pub", "ref",
    "return", "Self", "self", "static", "struct", "super", "trait", "true", "try", "type",
    "typeof", "unsafe", "unsized", "use", "virtual", "where", "while", "yield",
];

/// The names `function_overrides` replaces (`floor`, `ceiling`).
pub const OVERRIDDEN: &[&str] = &["floor", "ceiling"];

pub(crate) fn init_defaults(s: &mut CodeSettings) {
    s.contract = true;
    s.strict = true;
    s.precision = 17;
    let mut known: Vec<(String, Known)> = KNOWN
        .iter()
        .map(|(k, v)| (k.to_string(), Known::Name(v.to_string())))
        .collect();
    known.extend(
        CONDITIONAL
            .iter()
            .map(|k| (k.to_string(), Known::Conditional)),
    );
    s.known_functions = known.into();
    s.reserved_words = RESERVED.iter().map(|w| w.to_string()).collect();
    s.language = "Rust".into();
}

/// `RustCodePrinter._print_<name>(e)`.
pub(super) fn call(p: &mut CodePrinter, name: &str, e: &Expr) -> R<String> {
    let a = e.args();
    match name {
        "Add" => cast::add(p, e),
        "Mul" => cast::mul(p, e),
        "Relational" => cast::relational(p, e),
        "Pow" => function::pow(p, e),
        "Function" => function::print_function(p, e),
        "Float" => p.str_method("Float", e),
        "Integer" => p.str_method("Integer", e),
        "Rational" => Ok(match e.as_number() {
            Some(Number::Rational(r)) => format!("{}_f64/{}.0", r.numer(), r.denom()),
            _ => format!("{}_f64/1.0", crate::display::to_str(e)),
        }),
        "Dummy" => Ok(match e.node() {
            Node::Symbol(s) => s.name().to_string(),
            _ => crate::display::to_str(e),
        }),
        "Exp1" => Ok("E".into()),
        "Pi" => Ok("PI".into()),
        "Infinity" => Ok("INFINITY".into()),
        "NegativeInfinity" => Ok("NEG_INFINITY".into()),
        "NaN" => Ok("NAN".into()),
        "BooleanTrue" => Ok("true".into()),
        "BooleanFalse" => Ok("false".into()),
        "Piecewise" => piecewise(p, &super::python::pieces(e)),
        "ITE" => {
            let pw = e.context().rewrite(e, Target::Piecewise)?;
            p.print(&pw)
        }
        "MatrixBase" => matrix(p, e),
        "SparseRepMatrix" => p.not_supported(e),
        "MatrixElement" => {
            let (_, cols) = bela_matrices::shape(&a[0])?;
            let c = e.context();
            let idx = c.add([a[2].clone(), c.mul([a[1].clone(), cols])?])?;
            Ok(format!(
                "{}[{}]",
                crate::display::to_str(&a[0]),
                crate::display::to_str(&idx)
            ))
        }
        "Symbol" => {
            let name = super::base::code_symbol(p, e)?;
            if p.s.dereference.contains(e) {
                return Ok(format!("(*{name})"));
            }
            Ok(name)
        }
        "sign" => {
            let arg = p.print(&a[0])?;
            Ok(format!(
                "(if ({arg} == 0.0) {{ 0.0 }} else {{ ({arg}).signum() }})"
            ))
        }
        _ => p.not_supported(e),
    }
}

pub(super) fn call_item(p: &mut CodePrinter, name: &str, item: &Item) -> Option<R<String>> {
    match (name, item) {
        ("Assignment", Item::Assign(lhs, rhs)) => Some(assignment(p, lhs, rhs)),
        ("Piecewise", Item::Piecewise(pairs)) => Some(piecewise(p, pairs)),
        _ => None,
    }
}

/// Whether `e` has an `IndexedBase`.
fn has_indexed_base(e: &Expr) -> bool {
    use bela_core::indexed::{Kind, kind};
    kind(e) == Some(Kind::Base) || e.args().iter().any(has_indexed_base)
}

/// `_print_Assignment`: the loops over the indices of an indexed
/// assignment (with `contract`), else `lhs = rhs;`.
fn assignment(p: &mut CodePrinter, lhs: &Item, rhs: &Item) -> R<String> {
    if let (Item::Expr(l), Item::Expr(r)) = (lhs, rhs)
        && p.s.contract
        && (has_indexed_base(l) || has_indexed_base(r))
    {
        return p.doprint_loops(r, Some(l));
    }
    let l = p.print_item(lhs)?;
    let r = p.print_item(rhs)?;
    Ok(format!("{l} = {r};"))
}

/// `_print_Piecewise`: an `if` expression, on one line with `inline`.
fn piecewise(p: &mut CodePrinter, pairs: &[(Item, Expr)]) -> R<String> {
    let is_true = |c: &Expr| matches!(c.node(), Node::Special(Special::True));
    if !pairs.last().is_some_and(|(_, c)| is_true(c)) {
        return Err(PrintError::Value(
            "All Piecewise expressions must contain an (expr, True) statement to be used as a default condition. Without one, the generated expression may not evaluate to anything under some condition.".into(),
        ));
    }
    let n = pairs.len();
    let mut lines: Vec<String> = Vec::new();
    for (i, (e, c)) in pairs.iter().enumerate() {
        if i == 0 {
            lines.push(format!("if ({}) {{", p.print(c)?));
        } else if i == n - 1 && is_true(c) {
            lines.last_mut().expect("a line").push_str(" else {");
        } else {
            let s = format!(" else if ({}) {{", p.print(c)?);
            lines.last_mut().expect("a line").push_str(&s);
        }
        lines.push(p.print_item(e)?);
        lines.push("}".into());
    }
    Ok(lines.join(if p.s.inline { " " } else { "\n" }))
}

/// `_print_MatrixBase`: a column as an array.
fn matrix(p: &mut CodePrinter, e: &Expr) -> R<String> {
    let m = crate::matrix_node::to_matrix(e)?;
    if m.cols != 1 {
        return Err(PrintError::Value(
            "Full Matrix Support in Rust need Crates (https://crates.io/keywords/matrix).".into(),
        ));
    }
    let parts: R<Vec<String>> = m.data.iter().map(|a| p.print(a)).collect();
    Ok(format!("[{}]", parts?.join(", ")))
}

/// `_declare_number_const(name, value)`.
pub(super) fn declare_number_const(name: &str, value: &Expr) -> String {
    format!("const {name}: f64 = {};", crate::display::to_str(value))
}

/// `indent_code(code)` for a list of lines: four spaces a level.
pub fn indent_code(lines: Vec<String>) -> Vec<String> {
    super::c::indent_code_tab(lines, "    ")
}

#[cfg(test)]
mod tests {
    use super::super::{Class, CodePrinter, Item};
    use crate::Context;
    use crate::assume::Fact;
    use crate::expr::Func;

    fn rust_code(e: &crate::Expr) -> String {
        let mut p = CodePrinter::with_defaults(Class::Rust);
        let e = super::prepare::prepare(&p, e).unwrap();
        p.doprint(&Item::Expr(e), None).unwrap()
    }

    #[test]
    fn casts_and_methods() {
        crate::test_support::install_subsystems();
        let c = Context::global();
        let x = c
            .symbol_with("x", &[(Fact::Real, true), (Fact::Integer, false)])
            .unwrap();
        let n = c.symbol_with("n", &[(Fact::Integer, true)]).unwrap();
        assert_eq!(
            rust_code(&c.mul([n.clone(), x.clone()]).unwrap()),
            "n as f64*x"
        );
        assert_eq!(rust_code(&c.add([x.clone(), c.int(2)]).unwrap()), "x + 2.0");
        assert_eq!(rust_code(&c.pow(&x, &c.int(3)).unwrap()), "x.powi(3)");
        assert_eq!(rust_code(&c.pow(&c.int(2), &x).unwrap()), "x.exp2()");
        assert_eq!(rust_code(&c.pow(&x, &c.int(-1)).unwrap()), "x.recip()");
        let fl = c.func(Func::Floor, std::slice::from_ref(&x)).unwrap();
        assert_eq!(rust_code(&fl), "x.floor()");
        let s = c.func(Func::Sin, &[c.int(2)]).unwrap();
        assert_eq!(rust_code(&s), "2_i32.sin()");
    }
}
