//! `RustCodePrinter._print_Function` and `_print_Pow`: a known function
//! is a method of its first argument (`x.sin()`, `x.powi(3)`), of its
//! second (`x.exp2()` for `2**x`), or a plain call, by the entry's style.

use super::super::{Ask, CodePrinter, Known, PrintError, R, resolve};
use crate::assume::{Fact, ask};
use crate::expr::Expr;
use crate::number::Number;
use crate::order::sympy_args;

/// How deep printing goes before `_print_Pow`'s float bases give up, as
/// Python's recursion limit.
const MAX_LEVEL: i64 = 200;

/// `_print_Pow`: an integer base with a non-integer exponent as a float,
/// else as a function.
pub(super) fn pow(p: &mut CodePrinter, e: &Expr) -> R<String> {
    let a = e.args();
    if ask(&a[0], Fact::Integer) == Some(true) && ask(&a[1], Fact::Integer) != Some(true) {
        // `(-2)**(1/3)` evaluates with a float base to a power of -1,
        // printed the same way, until Python's recursion limit.
        if p.level > MAX_LEVEL {
            return Err(PrintError::Recursion);
        }
        if a[0].as_number().is_none() {
            return print_call(p, e, true);
        }
        let base = float_of(&a[0])?;
        let pw = e.context().pow(&base, &a[1])?;
        return p.print(&pw);
    }
    print_function(p, e)
}

/// `Float(e)` for an integer: a `TypeError` for anything but a number.
pub(super) fn float_of(e: &Expr) -> R<Expr> {
    match e.as_number() {
        Some(n) => Ok(e.context().number(Number::Float(n.to_float(53)))),
        None => Err(PrintError::Type(format!(
            "cannot create mpf from {}",
            crate::display::to_str(e)
        ))),
    }
}

/// The conditions of the built-in `known_functions[name]` entries, by
/// index, applied to the arguments.
pub fn builtin_condition(name: &str, index: usize, args: &[Expr]) -> bool {
    use super::super::js::equal_valued;
    match (name, args) {
        ("Pow", [base, exp]) => match index {
            0 => equal_valued(exp, -1, 1),
            1 => equal_valued(exp, 1, 2),
            2 => equal_valued(exp, -1, 2),
            3 => super::super::python::is_rational(exp, 1, 3),
            4 => equal_valued(base, 2, 1),
            5 => ask(exp, Fact::Integer) == Some(true),
            _ => ask(exp, Fact::Integer) != Some(true),
        },
        ("exp", _) => true,
        _ => false,
    }
}

/// The built-in entries: `(condition index, method, style)`.
pub fn builtin_entries(name: &str) -> &'static [(&'static str, i64)] {
    match name {
        "Pow" => &[
            ("recip", 2),
            ("sqrt", 2),
            ("sqrt().recip", 2),
            ("cbrt", 2),
            ("exp2", 3),
            ("powi", 1),
            ("powf", 1),
        ],
        "exp" => &[("exp", 2)],
        _ => &[],
    }
}

/// The method and style the built-in entry picks: the first whose
/// condition holds, else the last (Python's loop variable).
fn builtin_pick(name: &str, args: &[Expr]) -> Option<(String, i64)> {
    let entries = builtin_entries(name);
    let i = (0..entries.len())
        .find(|&i| builtin_condition(name, i, args))
        .or(entries.len().checked_sub(1))?;
    Some((entries[i].0.to_string(), entries[i].1))
}

/// `_print_Function`.
pub(super) fn print_function(p: &mut CodePrinter, e: &Expr) -> R<String> {
    print_call(p, e, false)
}

/// [`print_function`]; with `cast`, the first argument is an integer that
/// the `f64` method needs as a float.
fn print_call(p: &mut CodePrinter, e: &Expr, cast: bool) -> R<String> {
    // A receiver's float context does not apply to the arguments of
    // nested calls, such as the integer exponent of `.powi(...)`.
    let outer = std::mem::take(&mut p.rust_float_arithmetic);
    let result = print_call_inner(p, e, cast);
    p.rust_float_arithmetic = outer;
    result
}

fn print_call_inner(p: &mut CodePrinter, e: &Expr, cast: bool) -> R<String> {
    let name = super::super::base::func_name(e);
    let args = sympy_args(e);
    let pick = match p.s.known(&name).cloned() {
        Some(Known::Name(f)) => Some((f, 1)),
        Some(Known::Conditional) => match p.call_hook(e, Ask::Styled(&name))? {
            Some(s) => s
                .split_once('\t')
                .map(|(style, f)| (f.to_string(), style.parse().unwrap_or(1))),
            None => builtin_pick(&name, &args),
        },
        None => {
            if p.hooked()
                && let Some(s) = p.call_hook(e, Ask::Implemented)?
            {
                return Ok(s);
            }
            return p.not_supported(e);
        }
    };
    let Some((func, style)) = pick else {
        // `_print_Function` returned None.
        return Err(PrintError::Other(crate::Error::Attribute(
            "'NoneType' object has no attribute 'splitlines'".into(),
        )));
    };
    let arg = |i: usize| {
        args.get(i)
            .ok_or_else(|| PrintError::Index("tuple index out of range".into()))
    };
    let float_arithmetic =
        name == "Pow" && matches!(func.as_str(), "sqrt" | "sqrt().recip" | "cbrt" | "powf");
    Ok(match style {
        1 => {
            let var = receiver(p, arg(0)?, cast, float_arithmetic)?;
            let rest = if args.len() > 1 {
                p.print_args(&args[1..], ", ")?
            } else {
                String::new()
            };
            format!("{var}.{func}({rest})")
        }
        2 => format!("{}.{func}()", receiver(p, arg(0)?, cast, float_arithmetic)?),
        3 => format!("{}.{func}()", caller_var(p, arg(1)?)?),
        _ => format!("{func}({})", p.print_args(&args, ", ")?),
    })
}

/// The receiver of a method call, cast to a float with `cast`.
fn receiver(p: &mut CodePrinter, e: &Expr, cast: bool, float_arithmetic: bool) -> R<String> {
    if cast {
        let s = p.parenthesize(e, crate::display::precedence::MUL + 1)?;
        return Ok(format!("({s} as f64)"));
    }
    let previous = std::mem::replace(&mut p.rust_float_arithmetic, float_arithmetic);
    let result = caller_var(p, e);
    p.rust_float_arithmetic = previous;
    result
}

/// `_print_caller_var`: parenthesized when it has arguments, a number
/// with its type.
fn caller_var(p: &mut CodePrinter, e: &Expr) -> R<String> {
    if sympy_args(e).len() > 1 {
        return Ok(format!("({})", p.print(e)?));
    }
    if crate::assume::is_number(e) {
        let s = typed(p, e)?;
        // A method call binds tighter than the sign of a literal.
        return Ok(if s.starts_with('-') {
            format!("({s})")
        } else {
            s
        });
    }
    p.print(e)
}

/// `self._print(e, _type=True)`: a literal with its type's suffix; only
/// some methods take `_type`.
fn typed(p: &mut CodePrinter, e: &Expr) -> R<String> {
    let Some((name, owner)) = super::super::mro::mro(e)
        .into_iter()
        .find_map(|n| resolve(p.class, n).map(|c| (n, c)))
    else {
        return p.print(e);
    };
    use super::super::Class;
    let takes_type = owner == Class::Rust
        && matches!(
            name,
            "Integer"
                | "Float"
                | "Exp1"
                | "Pi"
                | "Infinity"
                | "NegativeInfinity"
                | "BooleanTrue"
                | "BooleanFalse"
                | "NaN"
        );
    if !takes_type {
        let class = match owner {
            Class::Rust => "RustCodePrinter",
            Class::Code => "CodePrinter",
            _ => "StrPrinter",
        };
        return Err(PrintError::Type(format!(
            "{class}._print_{name}() got an unexpected keyword argument '_type'"
        )));
    }
    let s = p.print(e)?;
    Ok(match name {
        "Integer" => format!("{s}_i32"),
        "Float" => format!("{s}_f64"),
        _ => s,
    })
}
