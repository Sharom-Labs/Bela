//! The C and C++ code printers of `c.py` and `cxx.py`: `C89CodePrinter`,
//! `C99CodePrinter`, `C11CodePrinter` and the C++ printers derived from
//! them through `_CXXCodePrinterBase`.
//!
//! - [`tables`]: the known functions, reserved words and math macros.
//! - [`cxx`]: the C++ printers' own methods.

mod cxx;
pub mod tables;

use super::settings::{CodeSettings, Known};
use super::{Ask, Class, CodePrinter, Item, PrintError, R, State};
use crate::display::precedence::precedence;
use crate::display::precedence::{self};
use crate::expr::{Context, Expr, Node, Special};
use crate::number::Number;
use crate::order::sympy_args;
use crate::rewrite::Target;
use bela_matrices as matrices;

/// The settings and tables `__init__` sets up for a C printer.
pub(crate) fn init_defaults(class: Class, s: &mut CodeSettings) {
    s.contract = true;
    s.strict = true;
    s.known_functions = tables::instance_functions(class).into();
    s.reserved_words = tables::reserved_words(class)
        .iter()
        .map(|w| w.to_string())
        .collect();
    s.language = language(class).to_string();
    s.standard = standard(class).to_string();
    s.ns = namespace(class).to_string();
    s.math_macros = tables::math_macros().into();
    s.types = super::codegen::types::c_tables(class);
    super::codegen::types::apply_real(s);
}

/// The printer's `language`.
pub fn language(class: Class) -> &'static str {
    match class {
        Class::Cxx98 | Class::Cxx11 | Class::Cxx17 | Class::CxxBase => "C++",
        _ => "C",
    }
}

/// The printer's `standard`.
pub fn standard(class: Class) -> &'static str {
    match class {
        Class::C89 => "C89",
        Class::C99 | Class::C11 => "C99",
        Class::Cxx98 => "C++98",
        Class::Cxx11 => "C++11",
        _ => "C++17",
    }
}

/// The printer's `_ns`.
pub fn namespace(class: Class) -> &'static str {
    match class {
        Class::Cxx98 | Class::Cxx11 | Class::Cxx17 | Class::CxxBase => "std::",
        _ => "",
    }
}

/// The printer's `printmethod`.
pub fn printmethod(class: Class) -> &'static str {
    match class {
        Class::Cxx98 | Class::Cxx11 | Class::Cxx17 | Class::CxxBase => "_cxxcode",
        _ => "_ccode",
    }
}

/// The `_print_<name>` methods of the C printers, for `class`.
pub(super) fn call(p: &mut CodePrinter, class: Class, name: &str, e: &Expr) -> Option<R<String>> {
    Some(match class {
        Class::C89 => c89(p, name, e),
        Class::C99 => c99(p, name, e),
        Class::CxxBase => cxx::base(p, name, e),
        Class::Cxx17 => math_func(p, e, None, false),
        Class::C11 | Class::Cxx98 | Class::Cxx11 => p.not_supported(e),
        _ => return None,
    })
}

/// The C printers' methods for containers and code nodes.
pub(super) fn call_item(
    p: &mut CodePrinter,
    class: Class,
    name: &str,
    item: &Item,
) -> Option<R<String>> {
    match (class, name, item) {
        (Class::C89, "Tuple" | "List", Item::List(v) | Item::PyTuple(v) | Item::PyList(v)) => {
            Some((|| {
                let parts: R<Vec<String>> = v.iter().map(|i| p.print_item(i)).collect();
                Ok(format!("{{{}}}", parts?.join(", ")))
            })())
        }
        (Class::C89, "Piecewise", Item::Piecewise(pairs)) => Some(piecewise(p, pairs)),
        (Class::C89, "CodeBlock", Item::Block(items)) => Some((|| {
            let mut lines = Vec::new();
            for i in items {
                let s = p.print_item(i)?;
                lines.push(statement(s));
            }
            Ok(lines.join("\n"))
        })()),
        _ => None,
    }
}

/// `_as_macro_if_defined`: the macro the expression is, if any.
fn macro_of(p: &CodePrinter, e: &Expr) -> Option<String> {
    p.s.math_macros
        .iter()
        .find(|(k, _)| k == e)
        .map(|(_, m)| format!("{m}{}", p.s.macro_suffix))
}

/// `equal_valued(x, v)`: `x` equals the rational `num/den`, a float
/// counting as its value.
fn equal_valued(x: &Expr, num: i64, den: i64) -> bool {
    match x.as_number() {
        Some(n @ Number::Float(_)) => n.to_f64() * den as f64 == num as f64,
        Some(_) => super::python::is_rational(x, num, den),
        None => false,
    }
}

fn c89(p: &mut CodePrinter, name: &str, e: &Expr) -> R<String> {
    let a = e.args();
    match name {
        "Mul" => match macro_of(p, e) {
            Some(m) => Ok(m),
            None => super::base::mul(p, e),
        },
        "Pow" => pow(p, e),
        "Mod" => {
            use crate::assume::{Fact, ask};
            let (num, den) = (&a[0], &a[1]);
            let int = |x: &Expr| ask(x, Fact::Integer) == Some(true);
            let nonneg = |x: &Expr| ask(x, Fact::Nonnegative) == Some(true);
            let nonpos = |x: &Expr| ask(x, Fact::Nonpositive) == Some(true);
            let same_sign = (nonneg(num) && nonneg(den)) || (nonpos(num) && nonpos(den));
            if int(num) && int(den) {
                let prec = precedence(e);
                let (sn, sd) = (
                    p.parenthesize(num, prec)?,
                    p.parenthesize(den, super::base::mod_divisor_precedence(den))?,
                );
                if same_sign {
                    return Ok(format!("{sn} % {sd}"));
                }
                return Ok(format!("(({sn} % {sd}) + {sd}) % {sd}"));
            }
            if super::classes::resolve(p.class, "math_func").is_none() {
                return Err(PrintError::NoMethod("math_func".into()));
            }
            let remainder = math_func(p, e, Some("fmod"), false)?;
            let name = remainder.split('(').next().unwrap_or_default().to_string();
            if same_sign || name.is_empty() {
                return Ok(remainder);
            }
            // `fmod` has the sign of the dividend, and `Mod` that of the divisor.
            let added = p.parenthesize(den, super::base::mod_divisor_precedence(den))?;
            let divisor = p.parenthesize(den, 0)?;
            Ok(format!("{name}({remainder} + {added}, {divisor})"))
        }
        "Rational" => {
            let (num, den) = match e.as_number() {
                Some(Number::Rational(r)) => (r.numer().to_string(), r.denom().to_string()),
                _ => (crate::display::to_str(e), "1".into()),
            };
            let s = &p.s.literal_suffix;
            Ok(format!("{num}.0{s}/{den}.0{s}"))
        }
        "NumberSymbol" => match macro_of(p, e) {
            Some(m) => Ok(m),
            None => super::base::number_symbol(p, e),
        },
        "Infinity" => Ok("HUGE_VAL".into()),
        "NegativeInfinity" => Ok("-HUGE_VAL".into()),
        "Piecewise" => {
            let pairs = super::python::pieces(e);
            piecewise(p, &pairs)
        }
        "ITE" => {
            let pw = e.context().rewrite(e, Target::Piecewise)?;
            p.print(&pw)
        }
        "MatrixElement" => {
            let parent = &a[0];
            let s = p.parenthesize_strict(parent, precedence::ATOM)?;
            let (_, cols) = matrices::shape(parent)?;
            let c = e.context();
            let idx = c.add([a[2].clone(), c.mul([a[1].clone(), cols])?])?;
            Ok(format!("{s}[{}]", crate::display::to_str(&idx)))
        }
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
        "sign" => {
            let x = p.print(&a[0])?;
            Ok(format!("((({x}) > 0) - (({x}) < 0))"))
        }
        "Max" | "Min" => {
            if p.s.known(name).is_some() {
                return super::base::print_function(p, e);
            }
            let op = if name == "Max" { '>' } else { '<' };
            let args = sympy_args(e);
            halves(p, op, &args)
        }
        "Float" => float(p, e),
        "Tuple" | "List" => Ok(format!("{{{}}}", p.print_args(a, ", ")?)),
        "BooleanTrue" | "BooleanFalse" => {
            State::add(&mut p.state.headers, "stdbool.h");
            Ok(if name == "BooleanTrue" {
                "true"
            } else {
                "false"
            }
            .into())
        }
        _ => p.not_supported(e),
    }
}

/// `inner_print_max`: `((a > b) ? a : b)` over halves of the arguments.
fn halves(p: &mut CodePrinter, op: char, args: &[Expr]) -> R<String> {
    if args.len() == 1 {
        return p.print(&args[0]);
    }
    let half = args.len() / 2;
    let a = halves(p, op, &args[..half])?;
    let b = halves(p, op, &args[half..])?;
    Ok(format!("(({a} {op} {b}) ? {a} : {b})"))
}

/// `C89CodePrinter._print_Pow`.
fn pow(p: &mut CodePrinter, e: &Expr) -> R<String> {
    if let Some(m) = macro_of(p, e) {
        return Ok(m);
    }
    if p.s.known("Pow").is_some() {
        return super::base::print_function(p, e);
    }
    let [b, x] = [&e.args()[0], &e.args()[1]];
    let prec = precedence(e);
    let ns = p.s.ns.clone();
    let suffix = p.s.func_suffix.clone();
    if equal_valued(x, -1, 1) {
        let one = p.call_named("Float", &Context::global().float(1.0))?;
        return Ok(format!("{one}/{}", p.parenthesize(b, prec)?));
    }
    if equal_valued(x, 1, 2) {
        return Ok(format!("{ns}sqrt{suffix}({})", p.print(b)?));
    }
    if super::python::is_rational(x, 1, 3) && p.s.standard != "C89" {
        return Ok(format!("{ns}cbrt{suffix}({})", p.print(b)?));
    }
    Ok(format!("{ns}pow{suffix}({}, {})", p.print(b)?, p.print(x)?))
}

/// `C89CodePrinter._print_Float`: the value to the type's digits, with
/// trailing zeros removed and the literal suffix.
fn float(p: &mut CodePrinter, e: &Expr) -> R<String> {
    for m in p.s.float_macros.clone() {
        State::add(&mut p.state.macros, &m);
    }
    let c = e.context();
    let v = c
        .evalf(e, p.s.decimal_dig, &Default::default())
        .map_err(|err| PrintError::Value(format!("{err:?}")))?;
    let mut num = crate::display::to_str(&v);
    if !num.contains('e') && !num.contains('.') {
        num.push_str(".0");
    }
    let mut parts: Vec<String> = num.split('e').map(str::to_string).collect();
    parts[0] = parts[0].trim_end_matches('0').to_string();
    if parts[0].ends_with('.') {
        parts[0].push('0');
    }
    Ok(parts.join("e") + &p.s.literal_suffix)
}

/// `C89CodePrinter._print_Piecewise`: an `if` statement when the pieces
/// are assignments, else nested conditional expressions.
pub(crate) fn piecewise(p: &mut CodePrinter, pairs: &[(Item, Expr)]) -> R<String> {
    if !pairs
        .last()
        .is_some_and(|(_, c)| matches!(c.node(), Node::Special(Special::True)))
    {
        return Err(PrintError::Value(
            "All Piecewise expressions must contain an (expr, True) statement to be used as a default condition. Without one, the generated expression may not evaluate to anything under some condition."
                .into(),
        ));
    }
    let n = pairs.len();
    if pairs.iter().any(|(i, _)| has_assignment(i)) {
        let mut lines = Vec::new();
        for (i, (e, c)) in pairs.iter().enumerate() {
            if i == 0 {
                lines.push(format!("if ({}) {{", p.print(c)?));
            } else if i == n - 1 && matches!(c.node(), Node::Special(Special::True)) {
                lines.push("else {".into());
            } else {
                lines.push(format!("else if ({}) {{", p.print(c)?));
            }
            lines.push(p.print_item(e)?);
            lines.push("}".into());
        }
        return Ok(lines.join("\n"));
    }
    let mut ecpairs = Vec::new();
    for (e, c) in &pairs[..n - 1] {
        let (c, e) = (p.print(c)?, p.print_item(e)?);
        ecpairs.push(format!("(({c}) ? (\n{e}\n)\n"));
    }
    let last = format!(": (\n{}\n)", p.print_item(&pairs[n - 1].0)?);
    Ok(ecpairs.join(": ") + &last + &")".repeat(ecpairs.len()))
}

fn has_assignment(i: &Item) -> bool {
    match i {
        Item::Assign(..) => true,
        Item::Block(v) => v.iter().any(has_assignment),
        Item::Piecewise(v) => v.iter().any(|(i, _)| has_assignment(i)),
        _ => false,
    }
}

fn c99(p: &mut CodePrinter, name: &str, e: &Expr) -> R<String> {
    match name {
        "Infinity" => Ok("INFINITY".into()),
        "NegativeInfinity" => Ok("-INFINITY".into()),
        "NaN" => Ok("NAN".into()),
        "Max" | "Min" => math_func(p, e, None, true),
        _ => math_func(p, e, None, false),
    }
}

/// The functions with `f` and `l` suffixed versions (`_prec_funcs`).
const PREC_FUNCS: &str = "fabs fmod remainder remquo fma fmax fmin fdim nan exp exp2 expm1 \
    log log10 log2 log1p pow sqrt cbrt hypot sin cos tan asin acos atan atan2 sinh cosh tanh \
    asinh acosh atanh erf erfc tgamma lgamma ceil floor trunc round nearbyint rint frexp ldexp \
    modf scalbn ilogb logb nextafter copysign";

/// The C printers' own conditional `Abs` entry, natively (the only
/// conditional entry without bindings): `fabs` unless the argument is an
/// integer (`known_functions_C89["Abs"]`).
pub(super) fn abs_name(e: &Expr) -> &'static str {
    let integer = sympy_args(e)
        .first()
        .and_then(|a| crate::assume::ask(a, crate::assume::Fact::Integer));
    let (fabs, abs) = tables::ABS;
    if integer == Some(true) { abs } else { fabs }
}

/// `C99CodePrinter._print_math_func(expr, nest, known)`.
pub(super) fn math_func(
    p: &mut CodePrinter,
    e: &Expr,
    known: Option<&str>,
    nest: bool,
) -> R<String> {
    State::add(&mut p.state.headers, "math.h");
    State::add(&mut p.state.libraries, "m");
    if let Some(m) = macro_of(p, e) {
        return Ok(m);
    }
    let fname = super::base::func_name(e);
    let known = match known {
        Some(k) => k.to_string(),
        None => match p.s.known(&fname).cloned() {
            Some(Known::Name(k)) => k,
            Some(Known::Conditional) => match p.call_hook(e, Ask::Choose(&fname))? {
                Some(k) => k,
                None if !p.hooked() && fname == "Abs" => abs_name(e).to_string(),
                None => return Err(PrintError::Value("No matching printer".into())),
            },
            None => return Err(PrintError::Key(fname)),
        },
    };
    let ns = p.s.ns.clone();
    let suffix = if PREC_FUNCS
        .split_whitespace()
        .any(|f| format!("{ns}{known}") == f)
    {
        p.s.func_suffix.clone()
    } else {
        String::new()
    };
    let args = sympy_args(e);
    let printed = if nest {
        let mut s = p.print(&args[0])?;
        if args.len() > 1 {
            let mut pile = String::new();
            for a in &args[1..args.len() - 1] {
                pile.push(')');
                s.push_str(&format!(", {ns}{known}{suffix}({}", p.print(a)?));
            }
            // `expr.func(expr.args[-1])` is the last argument.
            s.push_str(&format!(", {}{pile}", p.print(&args[args.len() - 1])?));
        }
        s
    } else {
        p.print_args(&args, ", ")?
    };
    Ok(format!("{ns}{known}{suffix}({printed})"))
}

/// The C printers' `_get_statement`, `_get_comment` and
/// `_declare_number_const`, and `indent_code`.
pub(super) fn statement(s: String) -> String {
    if s.ends_with(';') { s } else { s + ";" }
}

pub(super) fn comment(text: &str) -> String {
    format!("/* {text} */")
}

pub(super) fn declare_number_const(p: &mut CodePrinter, name: &str, value: &Expr) -> R<String> {
    super::codegen::c_declare_number_const(p, name, value)
}

/// `indent_code(lines)`.
pub fn indent_code(lines: Vec<String>) -> Vec<String> {
    indent_code_tab(lines, "   ")
}

/// `indent_code` with `tab` a level.
pub fn indent_code_tab(lines: Vec<String>, tab: &str) -> Vec<String> {
    let code: Vec<String> = lines
        .iter()
        .map(|l| l.trim_start_matches([' ', '\t']).to_string())
        .collect();
    let inc = |l: &str| ["{", "(", "{\n", "(\n"].iter().any(|t| l.ends_with(t));
    let dec = |l: &str| l.starts_with('}') || l.starts_with(')');
    let mut level: i64 = 0;
    let mut out = Vec::with_capacity(code.len());
    for line in code {
        if line.is_empty() || line == "\n" {
            out.push(line);
            continue;
        }
        level -= i64::from(dec(&line));
        out.push(format!("{}{line}", tab.repeat(level.max(0) as usize)));
        level += i64::from(inc(&line));
    }
    out
}
