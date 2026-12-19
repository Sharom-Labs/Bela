//! SymPy's `FCodePrinter` (`fcode`): Fortran code.
//!
//! - [`format`]: the fixed- and free-form source layout.

pub mod format;

use super::settings::{CodeSettings, Known};
use super::{CodePrinter, Item, PrintError, R};
use crate::assume::{Fact, ask};
use crate::display::precedence::precedence;
use crate::display::precedence::{self};
use crate::expr::{Expr, Func, Node, Special};
use crate::number::Number;
use crate::order::sympy_args;

/// `fortran.known_functions`.
const KNOWN: &[(&str, &str)] = &[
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
    ("log", "log"),
    ("exp", "exp"),
    ("erf", "erf"),
    ("Abs", "abs"),
    ("conjugate", "conjg"),
    ("Max", "max"),
    ("Min", "min"),
];

/// The Fortran standards `standard` may name.
pub const STANDARDS: &[i64] = &[66, 77, 90, 95, 2003, 2008];

/// The settings and tables `__init__` sets up.
pub(crate) fn init_defaults(s: &mut CodeSettings) {
    s.contract = true;
    s.strict = true;
    s.known_functions = known_functions().into();
    s.language = "Fortran".into();
    s.types = super::codegen::types::fortran_tables();
}

/// `dict(known_functions)`.
pub fn known_functions() -> Vec<(String, Known)> {
    KNOWN
        .iter()
        .map(|(k, v)| (k.to_string(), Known::Name(v.to_string())))
        .collect()
}

/// `literal_dp(0)` and `literal_dp(1)` as Fortran prints them.
const DP0: &str = "0d0";
const DP1: &str = "1d0";

fn is(e: &Expr, f: Fact) -> bool {
    ask(e, f) == Some(true)
}

/// `FCodePrinter._print_<name>(e)`.
pub(super) fn call(p: &mut CodePrinter, name: &str, e: &Expr) -> R<String> {
    let a = e.args();
    match name {
        "Symbol" => symbol(p, e),
        "NumberSymbol" => {
            let v = e
                .context()
                .evalf(e, p.s.precision, &Default::default())
                .map_err(|err| PrintError::Value(format!("{err:?}")))?;
            if !p.state.number_symbols.iter().any(|(k, _)| k == e) {
                p.state.number_symbols.push((e.clone(), v));
            }
            Ok(crate::display::to_str(e))
        }
        "sign" => sign(p, e),
        // `_print_ArrayElement`: `elem.name(elem.indices)`.
        "ArrayElement" => {
            let sym = p.print(&a[0])?;
            let idxs = p.print_args(a[1].args(), ", ")?;
            Ok(format!("{sym}({idxs})"))
        }
        "Piecewise" => {
            let pairs = super::python::pieces(e);
            piecewise(p, &pairs)
        }
        "MatrixElement" => {
            let s = p.parenthesize_strict(&a[0], precedence::ATOM)?;
            let c = e.context();
            let i = c.add([a[1].clone(), c.one()])?;
            let j = c.add([a[2].clone(), c.one()])?;
            Ok(format!(
                "{s}({}, {})",
                crate::display::to_str(&i),
                crate::display::to_str(&j)
            ))
        }
        "Add" => add(p, e),
        "Function" => function(p, e),
        "Mod" => {
            if matches!(p.s.fortran_standard, 66 | 77) {
                return Err(PrintError::NotImplemented(
                    "Python % operator and SymPy's Mod() function are not supported by Fortran 66 or 77 standards."
                        .into(),
                ));
            }
            Ok(format!(
                "      modulo({}, {})",
                p.print(&a[0])?,
                p.print(&a[1])?
            ))
        }
        "ImaginaryUnit" => Ok("cmplx(0,1)".into()),
        "Mul" => {
            if e.is_constant() && is(e, Fact::Imaginary) {
                let c = e.context();
                let re = c.mul([c.neg_(&c.special(Special::ImaginaryUnit)), e.clone()])?;
                return Ok(format!("cmplx(0,{})", p.print(&re)?));
            }
            super::base::mul(p, e)
        }
        "Pow" => pow(p, e),
        "Rational" => match e.as_number() {
            Some(Number::Rational(r)) => Ok(format!("{}.0d0/{}.0d0", r.numer(), r.denom())),
            _ => Ok(format!("{}.0d0/1.0d0", crate::display::to_str(e))),
        },
        "Float" => {
            let printed = p.str_method("Float", e)?;
            Ok(match printed.find('e') {
                Some(i) => format!("{}d{}", &printed[..i], &printed[i + 1..]),
                None => format!("{printed}d0"),
            })
        }
        "Relational" => {
            let (l, r) = (p.print(&a[0])?, p.print(&a[1])?);
            let op = match super::python::rel_op(e) {
                "!=" => "/=",
                op => op,
            };
            Ok(format!("{l} {op} {r}"))
        }
        "Infinity" => Ok(format!("(huge({DP0}) + 1)")),
        "BooleanTrue" => Ok(".true.".into()),
        "BooleanFalse" => Ok(".false.".into()),
        _ => p.not_supported(e),
    }
}

/// `_print_Symbol`: with `name_mangling`, a name that differs only in
/// case from one printed before gets underscores appended.
fn symbol(p: &mut CodePrinter, e: &Expr) -> R<String> {
    let mut e = e.clone();
    if p.s.name_mangling {
        if !p.state.mangled.iter().any(|(k, _)| *k == e) {
            let Node::Symbol(s) = e.node() else {
                return super::base::code_symbol(p, &e);
            };
            let mut name = s.name().to_string();
            while p.state.used_names.contains(&name.to_lowercase()) {
                name.push('_');
            }
            p.state.used_names.push(name.to_lowercase());
            let to = if name == s.name() {
                e.clone()
            } else {
                e.context().symbol(&name)
            };
            p.state.mangled.push((e.clone(), to));
        }
        if let Some((_, to)) = p.state.mangled.iter().find(|(k, _)| *k == e) {
            e = to.clone();
        }
    }
    super::base::code_symbol(p, &e)
}

/// `_print_sign`, through Fortran's `merge`, `isign`, `dsign` and
/// `cmplx`.
fn sign(p: &mut CodePrinter, e: &Expr) -> R<String> {
    let arg = &e.args()[0];
    if p.s.fortran_standard < 95 {
        return Err(PrintError::NotImplemented(
            "merge requires Fortran 95 or newer".into(),
        ));
    }
    let x = p.print(arg)?;
    if is(arg, Fact::Integer) {
        return Ok(format!("merge(0, isign(1, {x}), {x} == 0)"));
    }
    if is(arg, Fact::Complex) || is(arg, Fact::Infinite) {
        let c = e.context();
        let abs = c.func(Func::Abs, std::slice::from_ref(arg))?;
        let ratio = c.mul([arg.clone(), c.pow(&abs, &c.int(-1))?])?;
        let r = p.print(&ratio)?;
        let a = p.print(&abs)?;
        return Ok(format!("merge(cmplx({DP0}, {DP0}), {r}, {a} == {DP0})"));
    }
    Ok(format!("merge({DP0}, dsign({DP1}, {x}), {x} == {DP0})"))
}

/// `_print_Piecewise`: an `if` block of assignments, else `merge` (from
/// Fortran 95).
pub(super) fn piecewise(p: &mut CodePrinter, pairs: &[(Item, Expr)]) -> R<String> {
    let is_true = |c: &Expr| matches!(c.node(), Node::Special(Special::True));
    if !pairs.last().is_some_and(|(_, c)| is_true(c)) {
        return Err(PrintError::Value(
            "All Piecewise expressions must contain an (expr, True) statement to be used as a default condition. Without one, the generated expression may not evaluate to anything under some condition."
                .into(),
        ));
    }
    let n = pairs.len();
    if pairs.iter().any(|(i, _)| matches!(i, Item::Assign(..))) {
        let mut lines = Vec::new();
        for (i, (e, c)) in pairs.iter().enumerate() {
            if i == 0 {
                lines.push(format!("if ({}) then", p.print(c)?));
            } else if i == n - 1 && is_true(c) {
                lines.push("else".into());
            } else {
                lines.push(format!("else if ({}) then", p.print(c)?));
            }
            lines.push(p.print_item(e)?);
        }
        lines.push("end if".into());
        return Ok(lines.join("\n"));
    }
    if p.s.fortran_standard >= 95 {
        let mut code = p.print_item(&pairs[n - 1].0)?;
        for (e, c) in pairs[..n - 1].iter().rev() {
            let t = p.print_item(e)?;
            let cond = p.print(c)?;
            code = format!("merge({t}, {code}, {cond})");
        }
        return Ok(code);
    }
    Err(PrintError::NotImplemented(
        "Using Piecewise as an expression using inline operators is not supported in standards earlier than Fortran95."
            .into(),
    ))
}

/// `_print_Add`: a sum with imaginary numbers through `cmplx`.
fn add(p: &mut CodePrinter, e: &Expr) -> R<String> {
    let c = e.context();
    let (mut real, mut imag, mut mixed) = (Vec::new(), Vec::new(), Vec::new());
    for a in e.args() {
        if a.is_constant() && is(a, Fact::Real) {
            real.push(a.clone());
        } else if a.is_constant() && is(a, Fact::Imaginary) {
            imag.push(a.clone());
        } else {
            mixed.push(a.clone());
        }
    }
    if imag.is_empty() {
        return p.str_method("Add", e);
    }
    let re = p.print(&c.add(real)?)?;
    let minus_i = c.neg_(&c.special(Special::ImaginaryUnit));
    let im = p.print(&c.mul([minus_i, c.add(imag)?])?)?;
    if mixed.is_empty() {
        return Ok(format!("cmplx({re},{im})"));
    }
    let prec = precedence(e);
    let term = c.add(mixed)?;
    let mut t = p.print(&term)?;
    let sign = if let Some(rest) = t.strip_prefix('-') {
        t = rest.to_string();
        "-"
    } else {
        "+"
    };
    if precedence(&term) < prec {
        t = format!("({t})");
    }
    Ok(format!("cmplx({re},{im}) {sign} {t}"))
}

/// `N(e, prec)`: `MinMaxBase.evalf` evaluates the arguments.
fn n(e: &Expr, prec: i64) -> Expr {
    let c = e.context();
    if let Node::Func(f @ (Func::Min | Func::Max), _) = e.node() {
        let args: Vec<Expr> = sympy_args(e).iter().map(|a| n(a, prec)).collect();
        return c.func(*f, &args).unwrap_or_else(|_| e.clone());
    }
    c.evalf(e, prec, &Default::default())
        .unwrap_or_else(|_| e.clone())
}

/// `_eval_function`: evaluate function arguments at the printer precision.
/// Parentheses must inspect this resulting node, just as printing does.
fn eval_function(e: &Expr, precision: i64) -> crate::Result<Expr> {
    let c = e.context();
    let args: Vec<Expr> = sympy_args(e).iter().map(|a| n(a, precision)).collect();
    match e.node() {
        Node::Func(f, _) => c.func(*f, &args),
        Node::Apply(h, _) => c.apply(h, &args),
        _ => Ok(e.clone()),
    }
}

/// The numeric form relevant to parentheses, without changing functions
/// that still print atomically or coercing a specialized integer Mod call.
pub fn precedence_form(e: &Expr, precision: i64) -> crate::Result<Expr> {
    if super::mro::mro(e).contains(&"Function") {
        let value = eval_function(e, precision)?;
        if !super::mro::mro(&value).contains(&"Function")
            && e.context().pure_complex(&value).is_none()
        {
            return Ok(value);
        }
    }
    // A surviving function and a numeric cmplx(...) call are atomic in the
    // emitted syntax. Keep their existing argument types and grouping.
    Ok(e.clone())
}

/// `_print_Function`: the arguments evaluated numerically first.
fn function(p: &mut CodePrinter, e: &Expr) -> R<String> {
    let new = eval_function(e, p.s.precision)?;
    if super::mro::mro(&new).contains(&"Function") {
        super::base::print_function(p, &new)
    } else {
        p.print(&new)
    }
}

/// `_print_Pow`.
fn pow(p: &mut CodePrinter, e: &Expr) -> R<String> {
    let [b, x] = [&e.args()[0], &e.args()[1]];
    let prec = precedence(e);
    let equal = |num: i64, den: i64| match x.as_number() {
        Some(n @ Number::Float(_)) => n.to_f64() * den as f64 == num as f64,
        Some(_) => super::python::is_rational(x, num, den),
        None => false,
    };
    if equal(-1, 1) {
        return Ok(format!("{DP1}/{}", p.parenthesize(b, prec)?));
    }
    if equal(1, 2) {
        if is(b, Fact::Integer) {
            if b.as_number().is_some() {
                return Ok(format!("sqrt({}.0d0)", p.print(b)?));
            }
            return Ok(format!("sqrt(dble({}))", p.print(b)?));
        }
        return Ok(format!("sqrt({})", p.print(b)?));
    }
    // The inherited StrPrinter method has its own parenthesize path. Give
    // it the actual printed operands while keeping the power unevaluated.
    let base = precedence_form(b, p.s.precision)?;
    let exponent = precedence_form(x, p.s.precision)?;
    if base == *b && exponent == *x {
        p.str_method("Pow", e)
    } else {
        let power = e.context().pow_unevaluated(&base, &exponent)?;
        p.str_method("Pow", &power)
    }
}

/// `_declare_number_const(name, value)`.
pub(super) fn declare_number_const(p: &mut CodePrinter, name: &str, value: &Expr) -> R<String> {
    Ok(format!("parameter ({name} = {})", p.print(value)?))
}

/// `_format_code(lines)`.
pub(super) fn format_code(p: &CodePrinter, lines: Vec<String>) -> Vec<String> {
    let free = p.s.free_form;
    format::wrap_fortran(free, format::indent_code(free, lines))
}

/// `_traverse_matrix_indices(mat)`: column by column.
pub(super) fn traverse_matrix_indices(rows: usize, cols: usize) -> Vec<(usize, usize)> {
    (0..cols)
        .flat_map(|j| (0..rows).map(move |i| (i, j)))
        .collect()
}
