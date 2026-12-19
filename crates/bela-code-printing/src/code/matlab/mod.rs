//! The array-language printers of `octave.py` and `julia.py`:
//! `OctaveCodePrinter` (`octave_code`) and `JuliaCodePrinter`
//! (`julia_code`), which share their element-wise operators, matrices and
//! `Piecewise` forms.
//!
//! - [`tables`]: the known functions.
//! - [`matrix`]: matrices, matrix elements and slices.
//! - [`special`]: the special functions.

mod matrix;
mod special;
pub mod tables;

use super::settings::CodeSettings;
use super::{Class, CodePrinter, Item, PrintError, R};
use crate::assume::{Fact, ask};
use crate::display::precedence::precedence;
use crate::display::precedence::{self};
use crate::expr::{Expr, Func, Node, Special};
use crate::number::Number;
use crate::order::sympy_args;

/// The settings and tables `__init__` sets up.
pub(crate) fn init_defaults(class: Class, s: &mut CodeSettings) {
    s.contract = true;
    s.inline = true;
    s.strict = true;
    s.known_functions = tables::known_functions(class).into();
    s.language = language(class).to_string();
}

pub fn language(class: Class) -> &'static str {
    if class == Class::Julia {
        "Julia"
    } else {
        "Octave"
    }
}

pub fn printmethod(class: Class) -> &'static str {
    if class == Class::Julia {
        "_julia"
    } else {
        "_octave"
    }
}

fn julia(p: &CodePrinter) -> bool {
    p.class == Class::Julia
}

/// SymPy's `is_number`.
fn is_number(e: &Expr) -> bool {
    e.is_constant()
}

/// `equal_valued(x, num/den)`.
fn equal_valued(x: &Expr, num: i64, den: i64) -> bool {
    match x.as_number() {
        Some(n @ Number::Float(_)) => n.to_f64() * den as f64 == num as f64,
        Some(_) => super::python::is_rational(x, num, den),
        None => false,
    }
}

pub(super) fn call(p: &mut CodePrinter, name: &str, e: &Expr) -> R<String> {
    let a = e.args();
    let jl = julia(p);
    match name {
        "Mul" => mul(p, e),
        "Pow" => pow(p, e),
        "MatPow" => {
            let prec = precedence(e);
            let (b, x) = (p.parenthesize(&a[0], prec)?, p.parenthesize(&a[1], prec)?);
            Ok(if jl {
                format!("{b} ^ {x}")
            } else {
                format!("{b}^{x}")
            })
        }
        "Relational" => {
            let (l, r) = (p.print(&a[0])?, p.print(&a[1])?);
            Ok(format!("{l} {} {r}", super::python::rel_op(e)))
        }
        "Pi" | "Exp1" | "EulerGamma" | "Catalan" | "GoldenRatio" => constant(p, name, e),
        "ImaginaryUnit" => Ok(if jl { "im" } else { "1i" }.into()),
        "Infinity" => Ok(if jl { "Inf" } else { "inf" }.into()),
        "NegativeInfinity" => Ok(if jl { "-Inf" } else { "-inf" }.into()),
        "NaN" => Ok("NaN".into()),
        "Tuple" | "List" => {
            let items: Vec<Item> = a.iter().cloned().map(Item::Expr).collect();
            sequence(p, if name == "List" { "list" } else { "tuple" }, &items)
        }
        "BooleanTrue" => Ok("true".into()),
        "BooleanFalse" => Ok("false".into()),
        "Rational" => match e.as_number() {
            Some(Number::Rational(r)) => Ok(format!("{} // {}", r.numer(), r.denom())),
            _ => Ok(crate::display::to_str(e)),
        },
        "MatrixBase" => matrix::matrix_base(p, e),
        "SparseRepMatrix" => matrix::sparse(p, e),
        "MatrixElement" => matrix::element(p, e),
        "MatrixSlice" => matrix::slice(p, e),
        "KroneckerDelta" => {
            let (x, y) = (
                p.parenthesize(&a[0], precedence::POW)?,
                p.parenthesize(&a[1], precedence::POW)?,
            );
            Ok(format!("double({x} == {y})"))
        }
        "HadamardProduct" => {
            let prec = precedence(e);
            let parts: Vec<String> = a
                .iter()
                .map(|x| p.parenthesize(x, prec))
                .collect::<R<_>>()?;
            Ok(parts.join(if jl { " .* " } else { ".*" }))
        }
        "HadamardPower" => {
            let prec = precedence(e);
            Ok(format!(
                "{}.**{}",
                p.parenthesize(&a[0], prec)?,
                p.parenthesize(&a[1], prec)?
            ))
        }
        "Identity" => {
            let (r, c) = bela_matrices::shape(e)?;
            if jl || r == c {
                return Ok(format!("eye({})", p.print(&r)?));
            }
            Ok(format!("eye({}, {})", p.print(&r)?, p.print(&c)?))
        }
        "MatMul" => matmul(p, e),
        "DiracDelta" | "LambertW" => {
            let f = super::base::func_name(e);
            let known = match p.s.known(&f) {
                Some(super::Known::Name(k)) => k.clone(),
                _ => return Err(PrintError::Key(f)),
            };
            let mut args = sympy_args(e);
            args.reverse();
            Ok(format!("{known}({})", p.print_args(&args, ", ")?))
        }
        "Max" | "Min" => {
            let f = super::base::func_name(e);
            let known = match p.s.known(&f) {
                Some(super::Known::Name(k)) => k.clone(),
                _ => return Err(PrintError::Key(f)),
            };
            let args = sympy_args(e);
            let func = if name == "Max" { Func::Max } else { Func::Min };
            let rest = e.context().func(func, &args[1..])?;
            Ok(format!(
                "{known}({}, {})",
                p.print(&args[0])?,
                p.print(&rest)?
            ))
        }
        "Piecewise" => {
            let pairs = super::python::pieces(e);
            piecewise(p, &pairs)
        }
        "zeta" => {
            if a.len() == 1 {
                return Ok(format!("zeta({})", p.print(&a[0])?));
            }
            p.not_supported(e)
        }
        _ => special::special_function(p, name, e),
    }
}

/// The containers and code nodes.
pub(super) fn call_item(p: &mut CodePrinter, name: &str, item: &Item) -> Option<R<String>> {
    match (name, item) {
        ("list" | "tuple" | "List", Item::PyList(v) | Item::PyTuple(v) | Item::List(v)) => {
            Some(sequence(p, name, v))
        }
        ("Assignment", Item::Assign(lhs, rhs)) => Some(assignment(p, lhs, rhs)),
        ("Piecewise", Item::Piecewise(pairs)) => Some(piecewise(p, pairs)),
        _ => None,
    }
}

/// `_print_list`, `_print_tuple`: Octave's cell arrays, Julia's `Any[]`
/// and tuples.
fn sequence(p: &mut CodePrinter, name: &str, items: &[Item]) -> R<String> {
    let parts: Vec<String> = items.iter().map(|i| p.print_item(i)).collect::<R<_>>()?;
    if !julia(p) {
        return Ok(format!("{{{}}}", parts.join(", ")));
    }
    if name == "list" || name == "List" {
        return Ok(format!("Any[{}]", parts.join(", ")));
    }
    if parts.len() == 1 {
        return Ok(format!("({},)", parts[0]));
    }
    Ok(format!("({})", parts.join(", ")))
}

/// The constants: Octave's `pi`, `exp(1)` and `(1+sqrt(5))/2`; Julia's
/// named constants when inline.
fn constant(p: &mut CodePrinter, name: &str, e: &Expr) -> R<String> {
    if julia(p) {
        if p.s.inline {
            return Ok(match name {
                "Pi" => "pi",
                "Exp1" => "e",
                "EulerGamma" => "eulergamma",
                "Catalan" => "catalan",
                _ => "golden",
            }
            .into());
        }
        return super::base::number_symbol(p, e);
    }
    Ok(match name {
        "Pi" => "pi",
        "Exp1" => "exp(1)",
        _ => "(1+sqrt(5))/2",
    }
    .into())
}

/// `_print_Mul`: element-wise products (`.*`, `./`) of non-numbers.
fn mul(p: &mut CodePrinter, e: &Expr) -> R<String> {
    let c = e.context();
    let jl = julia(p);
    if is_number(e) && ask(e, Fact::Imaginary) == Some(true) {
        let im = c.special(Special::ImaginaryUnit);
        let integral = if jl {
            c.as_coeff_mul(e).0.is_integer()
        } else {
            matches!(
                c.mul([im.clone(), e.clone()])?.as_number(),
                Some(Number::Integer(_))
            )
        };
        if integral {
            let r = c.mul([c.neg_(&im), e.clone()])?;
            return Ok(format!("{}{}", p.print(&r)?, if jl { "im" } else { "i" }));
        }
    }
    let prec = precedence(e);
    let (coeff, rest) = c.as_coeff_mul(e);
    let (sign, expr) = if coeff.is_negative() {
        ("-", c.keep_coeff(&coeff.neg().expr(&c), &rest))
    } else {
        ("", e.clone())
    };
    let factors = if p.s.order.args_factors() {
        c.make_mul_args(&expr)
    } else {
        let mut f = c.make_mul_args(&expr);
        crate::order::sort_factors(&mut f);
        f
    };
    let (mut a, mut b, mut pow_paren): (Vec<Expr>, Vec<Expr>, Vec<Expr>) =
        (Vec::new(), Vec::new(), Vec::new());
    for item in &factors {
        if let Node::Pow([base, x]) = item.node()
            && crate::assume::commutes(item)
            && let Some(n) = x.as_number().filter(|n| n.is_exact() && n.is_negative())
        {
            if !n.is_minus_one() {
                b.push(c.raw_pow(base, &c.neg_(x)));
            } else {
                if base.args().len() != 1 && matches!(base.node(), Node::Mul(_)) {
                    pow_paren.push(item.clone());
                }
                b.push(c.pow_(base, &c.neg_(x)));
            }
            continue;
        }
        if let Some(Number::Rational(r)) = item.as_number() {
            if jl {
                if r.numer().is_one() {
                    b.push(c.integer(r.denom().clone()));
                    continue;
                }
            } else {
                if !r.numer().is_one() {
                    a.push(c.integer(r.numer().clone()));
                }
                b.push(c.integer(r.denom().clone()));
                continue;
            }
        }
        a.push(item.clone());
    }
    if a.is_empty() {
        a.push(c.one());
    }
    let a_str: Vec<String> = a
        .iter()
        .map(|x| p.parenthesize(x, prec))
        .collect::<R<_>>()?;
    let mut b_str: Vec<String> = b
        .iter()
        .map(|x| p.parenthesize(x, prec))
        .collect::<R<_>>()?;
    for item in &pow_paren {
        let base = &item.args()[0];
        if let Some(i) = b.iter().position(|x| x == base) {
            b_str[i] = format!("({})", b_str[i]);
        }
    }
    let join = |xs: &[Expr], ss: &[String]| -> String {
        let mut r = ss[0].clone();
        for i in 1..xs.len() {
            let sym = if is_number(&xs[i - 1]) { "*" } else { ".*" };
            r = if jl {
                format!("{r} {sym} {}", ss[i])
            } else {
                format!("{r}{sym}{}", ss[i])
            };
        }
        r
    };
    let num = format!("{sign}{}", join(&a, &a_str));
    Ok(match b.len() {
        0 => num,
        1 => {
            let div = if is_number(&b[0]) { "/" } else { "./" };
            if jl {
                format!("{num} {div} {}", b_str[0])
            } else {
                format!("{num}{div}{}", b_str[0])
            }
        }
        _ => {
            let div = if b.iter().all(is_number) { "/" } else { "./" };
            if jl {
                format!("{num} {div} ({})", join(&b, &b_str))
            } else {
                format!("{num}{div}({})", join(&b, &b_str))
            }
        }
    })
}

/// `_print_Pow`: `^` between numbers, else `.^`.
fn pow(p: &mut CodePrinter, e: &Expr) -> R<String> {
    let [b, x] = [&e.args()[0], &e.args()[1]];
    let jl = julia(p);
    let sym = if is_number(b) && is_number(x) {
        "^"
    } else {
        ".^"
    };
    let prec = precedence(e);
    if equal_valued(x, 1, 2) {
        return Ok(format!("sqrt({})", p.print(b)?));
    }
    if crate::assume::commutes(e) {
        let div = if is_number(b) { "/" } else { "./" };
        if equal_valued(x, -1, 2) {
            let s = p.print(b)?;
            return Ok(if jl {
                format!("1 {div} sqrt({s})")
            } else {
                format!("1{div}sqrt({s})")
            });
        }
        if equal_valued(x, -1, 1) {
            let s = p.parenthesize(b, prec)?;
            return Ok(if jl {
                format!("1 {div} {s}")
            } else {
                format!("1{div}{s}")
            });
        }
    }
    let (bs, xs) = (p.parenthesize(b, prec)?, p.parenthesize(x, prec)?);
    Ok(if jl {
        format!("{bs} {sym} {xs}")
    } else {
        format!("{bs}{sym}{xs}")
    })
}

/// Julia's `_print_MatMul`: the coefficient's sign in front.
fn matmul(p: &mut CodePrinter, e: &Expr) -> R<String> {
    let c = e.context();
    let args = e.args().to_vec();
    let (scalars, mats): (Vec<Expr>, Vec<Expr>) = args
        .iter()
        .cloned()
        .partition(|x| !bela_matrices::is_matrix(x));
    let coeff = c.mul(scalars)?;
    let mut sign = "";
    let mut shown = args;
    if is_number(&coeff) {
        let negative = |x: &Expr| ask(x, Fact::Negative) == Some(true);
        let minus_i = c.neg_(&c.special(Special::ImaginaryUnit));
        let imaginary_negative = ask(&coeff, Fact::Imaginary) == Some(true)
            && negative(&c.mul([minus_i, coeff.clone()])?);
        if negative(&coeff) || imaginary_negative {
            // `_keep_coeff(-c, m)`
            let neg = c.neg_(&coeff);
            shown = if neg.is_one() { Vec::new() } else { vec![neg] };
            shown.extend(mats);
            sign = "-";
        }
    }
    let prec = precedence(e);
    let parts: Vec<String> = shown
        .iter()
        .map(|x| p.parenthesize(x, prec))
        .collect::<R<_>>()?;
    Ok(format!("{sign}{}", parts.join(" * ")))
}

/// `_print_Piecewise`: inline element-wise expressions, else `if`
/// statements.
fn piecewise(p: &mut CodePrinter, pairs: &[(Item, Expr)]) -> R<String> {
    let is_true = |c: &Expr| matches!(c.node(), Node::Special(Special::True));
    if !pairs.last().is_some_and(|(_, c)| is_true(c)) {
        return Err(PrintError::Value(
            "All Piecewise expressions must contain an (expr, True) statement to be used as a default condition. Without one, the generated expression may not evaluate to anything under some condition."
                .into(),
        ));
    }
    let n = pairs.len();
    if p.s.inline {
        let mut ecpairs = Vec::new();
        for (e, c) in &pairs[..n - 1] {
            let (cs, es) = (p.print(c)?, p.print_item(e)?);
            ecpairs.push(if julia(p) {
                format!("({cs}) ? ({es}) :")
            } else {
                format!("({cs}).*({es}) + (~({cs})).*(")
            });
        }
        let last = p.print_item(&pairs[n - 1].0)?;
        let pw = if julia(p) {
            format!("{} ({last})", ecpairs.join("\n"))
        } else {
            format!(
                "{}{last}{}",
                ecpairs.join(" ...\n"),
                ")".repeat(ecpairs.len())
            )
        };
        return Ok(format!("({pw})"));
    }
    let mut lines = Vec::new();
    for (i, (e, c)) in pairs.iter().enumerate() {
        if i == 0 {
            lines.push(format!("if ({})", p.print(c)?));
        } else if i == n - 1 && is_true(c) {
            lines.push("else".into());
        } else {
            lines.push(format!("elseif ({})", p.print(c)?));
        }
        lines.push(p.print_item(e)?);
        if i == n - 1 {
            lines.push("end".into());
        }
    }
    Ok(lines.join("\n"))
}

/// `_print_Assignment`: a `Piecewise` value becomes `if` statements when
/// not inline.
fn assignment(p: &mut CodePrinter, lhs: &Item, rhs: &Item) -> R<String> {
    if !p.s.inline
        && let Item::Expr(r) = rhs
        && let Node::Func(Func::Piecewise, _) = r.node()
    {
        let pairs: Vec<(Item, Expr)> = super::python::pieces(r)
            .into_iter()
            .map(|(e, c)| (Item::Assign(Box::new(lhs.clone()), Box::new(e)), c))
            .collect();
        return piecewise(p, &pairs);
    }
    // `contract and (lhs.has(IndexedBase) or rhs.has(IndexedBase))`: loops.
    if p.s.contract
        && let (Item::Expr(l), Item::Expr(r)) = (lhs, rhs)
        && (super::indexed::has_base(l) || super::indexed::has_base(r))
    {
        return p.doprint_loops(r, Some(l));
    }
    let l = p.print_item(lhs)?;
    let r = p.print_item(rhs)?;
    Ok(statement(p, format!("{l} = {r}")))
}

pub(super) fn statement(p: &CodePrinter, s: String) -> String {
    if julia(p) { s } else { format!("{s};") }
}

pub(super) fn comment(p: &CodePrinter, text: &str) -> String {
    if julia(p) {
        format!("# {text}")
    } else {
        format!("% {text}")
    }
}

pub(super) fn declare_number_const(p: &CodePrinter, name: &str, value: &Expr) -> String {
    let v = crate::display::to_str(value);
    if julia(p) {
        format!("const {name} = {v}")
    } else {
        format!("{name} = {v};")
    }
}

/// `indent_code(lines)`.
pub fn indent_code(julia: bool, lines: Vec<String>) -> Vec<String> {
    let tab = if julia { "    " } else { "  " };
    let code: Vec<String> = lines
        .iter()
        .map(|l| l.trim_start_matches([' ', '\t']).to_string())
        .collect();
    let bare = |l: &str| l.strip_suffix('\n').unwrap_or(l).to_string();
    let inc = |l: &str| {
        ["function ", "if ", "elseif ", "for "]
            .iter()
            .any(|k| l.starts_with(k))
            || bare(l) == "else"
    };
    let dec = |l: &str| bare(l) == "end" || l.starts_with("elseif ") || bare(l) == "else";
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

/// `_traverse_matrix_indices`: column by column.
pub(super) fn traverse_matrix_indices(rows: usize, cols: usize) -> Vec<(usize, usize)> {
    (0..cols)
        .flat_map(|j| (0..rows).map(move |i| (i, j)))
        .collect()
}
