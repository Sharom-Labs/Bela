//! The Python code printers of `pycode.py`, `lambdarepr.py` and
//! `numpy.py`: `AbstractPythonCodePrinter`, `PythonCodePrinter` and the
//! classes derived from it.
//!
//! - [`tables`]: the known functions and constants.
//! - [`array`]: the `ArrayPrinter` mixin's array expressions.
//! - [`numpy`]: `NumPyPrinter`, `SciPyPrinter`, `CuPyPrinter` and
//!   `JaxPrinter`.
//! - [`tensor`]: `TensorflowPrinter` and `TorchPrinter`.
//! - [`others`]: `MpmathPrinter`, `CmathPrinter`, `SymPyPrinter`,
//!   `LambdaPrinter` and `NumExprPrinter`.

pub mod numpy;
mod others;
pub mod tables;
mod tensor;

use super::settings::{CodeSettings, Known};
use super::{Class, CodePrinter, Item, PrintError, R};
use crate::display::precedence::precedence;
pub(crate) use crate::display::str::array_parts;
use crate::expr::{Context, Expr, Func, Node};
use crate::number::Number;
use crate::order::sympy_args;
use crate::rewrite::Target;

/// The array module of a NumPy-like printer (`_module`).
pub fn numpy_module(class: Class) -> &'static str {
    numpy::module(class)
}

/// Whether `class` is one of the Python code printers.
pub fn is_python(class: Class) -> bool {
    class.family() == super::classes::Family::Python
}

/// The printer's `language`.
pub fn language(class: Class) -> &'static str {
    match class {
        Class::Mpmath | Class::Interval => "Python with mpmath",
        Class::Cmath => "Python with cmath",
        Class::SymPy => "Python with SymPy",
        Class::NumPy => "Python with numpy",
        Class::SciPy => "Python with SciPy and NumPy",
        Class::CuPy => "Python with cupy",
        Class::Jax => "Python with jax.numpy",
        _ => "Python",
    }
}

/// The printer's `printmethod`.
pub fn printmethod(class: Class) -> &'static str {
    match class {
        Class::Mpmath | Class::Interval => "_mpmathcode",
        Class::Cmath => "_cmathcode",
        Class::Lambda => "_lambdacode",
        Class::NumExpr => "_numexprcode",
        Class::NumPy | Class::SciPy => "_numpycode",
        Class::CuPy => "_cupycode",
        Class::Jax => "_jaxcode",
        Class::Tensorflow => "_tensorflowcode",
        Class::Torch => "_torchcode",
        _ => "_pythoncode",
    }
}

/// The settings and tables `__init__` sets up for a Python printer.
pub(crate) fn init_defaults(class: Class, s: &mut CodeSettings) {
    if !is_python(class) {
        return;
    }
    s.inline = true;
    s.contract = false;
    s.strict = class != Class::SymPy;
    s.known_functions = tables::instance_functions(class)
        .into_iter()
        .map(|(k, v)| (k, Known::Name(v)))
        .collect();
    s.known_constants = tables::instance_constants(class).into();
    s.reserved_words = tables::RESERVED.iter().map(|w| w.to_string()).collect();
    s.language = language(class).to_string();
    if class == Class::Torch {
        s.tensor.dtype = "torch.float64".into();
    }
}

/// The `_print_<name>` methods of the Python printers, for `class`.
pub(super) fn call(p: &mut CodePrinter, class: Class, name: &str, e: &Expr) -> Option<R<String>> {
    if !is_python(class) {
        return None;
    }
    if tables::is_own_function(class, name) {
        return Some(match class {
            Class::Cmath => others::cmath_known_func(p, e),
            _ => known_func(p, e),
        });
    }
    if tables::is_own_constant(class, name) {
        return Some(match class {
            Class::Cmath => others::cmath_known_const(p, e),
            _ => known_const(p, e),
        });
    }
    Some(match class {
        Class::AbstractPython => abstract_method(p, name, e),
        Class::Python => python_method(p, name, e),
        Class::Array => {
            super::array::call(p, name, e).unwrap_or_else(|| numpy::call(p, class, name, e))
        }
        Class::NumPy | Class::SciPy | Class::CuPy | Class::Jax => numpy::call(p, class, name, e),
        Class::Tensorflow | Class::Torch => tensor::call(p, class, name, e),
        _ => others::call(p, class, name, e),
    })
}

/// The Python printers' methods for containers and code nodes.
pub(super) fn call_item(
    p: &mut CodePrinter,
    class: Class,
    name: &str,
    item: &Item,
) -> Option<R<String>> {
    match (class, name) {
        (Class::AbstractPython, "Assignment") => {
            let Item::Assign(lhs, rhs) = item else {
                return None;
            };
            if !matches!(rhs.as_ref(), Item::Expr(e) if matches!(e.node(), Node::Func(Func::Piecewise, _)))
            {
                return None;
            }
            // Python's conditional is an expression, not a statement block.
            // Keep one outer assignment instead of assignments in branches.
            Some((|| {
                Ok(format!("{} = {}", p.print_item(lhs)?, p.print_item(rhs)?))
            })())
        }
        (Class::NumExpr, "Assignment") => {
            let Item::Assign(lhs, rhs) = item else {
                return None;
            };
            Some((|| {
                Ok(format!(
                    "{} = {}",
                    p.print_item(lhs)?,
                    p.numexpr_evaluate(rhs)?
                ))
            })())
        }
        (Class::NumExpr, _) => Some(others::numexpr_blacklisted(item.class_name())),
        (Class::Array, "Assignment") => {
            let Item::Assign(lhs, rhs) = item else {
                return None;
            };
            // `ArrayPrinter._print_Assignment`: each side `_arrayify`d,
            // left as it is where the conversion fails.
            let arrayify = |i: &Item| match i {
                Item::Expr(e) => super::array::arrayify(e).map_or_else(|| i.clone(), Item::Expr),
                _ => i.clone(),
            };
            let (lhs, rhs) = (arrayify(lhs), arrayify(rhs));
            Some((|| {
                Ok(format!("{} = {}", p.print_item(&lhs)?, p.print_item(&rhs)?))
            })())
        }
        _ => None,
    }
}

/// A `CRootOf` as its value: no module has a function for it. mpmath's
/// precision is known only when the code runs, so it gets 100 digits.
pub(super) fn rootof(p: &mut CodePrinter, e: &Expr) -> R<String> {
    let digits = if p.class == Class::Mpmath { 100 } else { 17 };
    match e.context().evalf(e, digits, &Default::default()) {
        // A sign or a sum may be inside of a product or a power.
        Ok(value) if !crate::ext::polys::is_rootof(&value) => Ok(format!("({})", p.print(&value)?)),
        _ => p.not_supported(e),
    }
}

/// `_print_known_func`: `known_functions[class name](args)`, through
/// `_module_format`.
pub(super) fn known_func(p: &mut CodePrinter, e: &Expr) -> R<String> {
    let name = crate::order::class_name(e).to_string();
    let known = match p.s.known(&name) {
        Some(Known::Name(k)) => k.clone(),
        _ => return Err(PrintError::Key(name)),
    };
    let f = p.module_format(&known);
    let args = p.print_args(&sympy_args(e), ", ")?;
    Ok(format!("{f}({args})"))
}

/// `_print_known_const`: `known_constants[class name]`, through
/// `_module_format`.
pub(super) fn known_const(p: &mut CodePrinter, e: &Expr) -> R<String> {
    let name = crate::order::class_name(e).to_string();
    // An unsupported unsigned infinity is not an IEEE NaN. Do not
    // silently substitute a different constant in generated code.
    match p.s.constant(&name) {
        Some(k) => {
            let k = k.to_string();
            Ok(p.module_format(&k))
        }
        None => Err(PrintError::Key(name)),
    }
}

/// `AbstractPythonCodePrinter`'s own methods.
fn abstract_method(p: &mut CodePrinter, name: &str, e: &Expr) -> R<String> {
    let args = e.args();
    match name {
        "NaN" => Ok("float('nan')".into()),
        "Infinity" => Ok("float('inf')".into()),
        "NegativeInfinity" => Ok("float('-inf')".into()),
        "ComplexInfinity" => p.call_named("NaN", e),
        "Mod" => print_mod(p, e),
        "Piecewise" => {
            let pairs = pieces(e);
            piecewise(p, &pairs)
        }
        "Relational" => {
            let op = rel_op(e);
            let (l, r) = (p.print(&args[0])?, p.print(&args[1])?);
            Ok(format!("({l} {op} {r})"))
        }
        "ITE" => {
            let pw = e.context().rewrite(e, Target::Piecewise)?;
            p.print(&pw)
        }
        "Sum" => {
            let mut loops = Vec::new();
            for l in args[1..].iter().rev() {
                let l = l.args();
                loops.push(format!(
                    "for {} in range({}, {}+1)",
                    p.print(&l[0])?,
                    p.print(&l[1])?,
                    p.print(&l[2])?
                ));
            }
            Ok(format!(
                "(builtins.sum({} {}))",
                p.print(&args[0])?,
                loops.join(" ")
            ))
        }
        "ImaginaryUnit" => Ok("1j".into()),
        "conjugate" => Ok(format!("({}).conjugate()", p.print(&args[0])?)),
        "KroneckerDelta" => Ok(format!(
            "(1 if {} == {} else 0)",
            p.print(&args[0])?,
            p.print(&args[1])?
        )),
        "MatrixBase" => matrix_base(p, e),
        // `lambda self, expr: self._print_MatrixBase(expr)`
        _ if is_matrix_method(name) => p.call_named("MatrixBase", e),
        _ => p.not_supported(e),
    }
}

/// Whether `name` is one of the matrix classes `_print_MatrixBase`
/// prints.
fn is_matrix_method(name: &str) -> bool {
    matches!(
        name,
        "MatrixBase"
            | "SparseRepMatrix"
            | "MutableSparseMatrix"
            | "ImmutableSparseMatrix"
            | "Matrix"
            | "DenseMatrix"
            | "MutableDenseMatrix"
            | "ImmutableMatrix"
            | "ImmutableDenseMatrix"
    )
}

/// The rows of an explicit matrix as a list of lists (`tolist()`).
pub(super) fn tolist(e: &Expr) -> R<Item> {
    let m = crate::matrix_node::to_matrix(e)?;
    Ok(Item::PyList(
        (0..m.rows)
            .map(|i| {
                Item::PyList(
                    (0..m.cols)
                        .map(|j| Item::Expr(m.get(i, j).clone()))
                        .collect(),
                )
            })
            .collect(),
    ))
}

/// `NDimArray.tolist()`: nested Python lists of the entries.
pub(crate) fn array_tolist(flat: &[Expr], shape: &[usize]) -> Item {
    match shape.split_first() {
        None => flat
            .first()
            .cloned()
            .map_or(Item::PyList(vec![]), Item::Expr),
        Some((&n, rest)) => {
            let step: usize = rest.iter().product();
            Item::PyList(
                (0..n)
                    .map(|i| array_tolist(&flat[i * step..(i + 1) * step], rest))
                    .collect(),
            )
        }
    }
}

/// `AbstractPythonCodePrinter._print_MatrixBase`.
fn matrix_base(p: &mut CodePrinter, e: &Expr) -> R<String> {
    let name = crate::order::class_name(e).to_string();
    let func = match p.s.known(&name) {
        Some(Known::Name(f)) => f.clone(),
        _ => name,
    };
    let rows = tolist(e)?;
    Ok(format!("{func}({})", p.print_item(&rows)?))
}

/// `PythonCodePrinter`'s own methods.
fn python_method(p: &mut CodePrinter, name: &str, e: &Expr) -> R<String> {
    let args = e.args();
    match name {
        "sign" => {
            let x = p.print(&args[0])?;
            let cs = p.module_format("math.copysign");
            Ok(format!("(0.0 if {x} == 0 else {cs}(1, {x}))"))
        }
        "Not" => {
            let prec = precedence(e);
            let not = operators(p.class).not;
            Ok(format!("{not} {}", p.parenthesize(&args[0], prec)?))
        }
        "Pow" => hprint_pow(p, e, "math.sqrt"),
        "Rational" => Ok(rational_str(e)),
        "Half" => p.call_named("Rational", e),
        "frac" => {
            let c = e.context();
            let m = c.func_(Func::Mod, vec![args[0].clone(), c.one()]);
            p.call_named("Mod", &m)
        }
        "Symbol" => python_symbol(p, e),
        _ => p.not_supported(e),
    }
}

/// `'{}/{}'.format(expr.p, expr.q)`.
pub(super) fn rational_str(e: &Expr) -> String {
    match e.as_number() {
        Some(Number::Rational(r)) => format!("{}/{}", r.numer(), r.denom()),
        Some(Number::Integer(i)) => format!("{i}/1"),
        _ => crate::display::to_str(e),
    }
}

/// `PythonCodePrinter._print_Symbol`: `CodePrinter`'s, then the reserved
/// words again, else the braces of a subscripted name removed.
fn python_symbol(p: &mut CodePrinter, e: &Expr) -> R<String> {
    let name = super::base::code_symbol(p, e)?;
    if p.s.reserved_words.contains(&name) {
        return super::base::reserved(p, &name);
    }
    if name.contains('{') {
        return Ok(name.replace(['{', '}'], ""));
    }
    Ok(name)
}

/// `AbstractPythonCodePrinter._print_Mod`.
pub(super) fn print_mod(p: &mut CodePrinter, e: &Expr) -> R<String> {
    let prec = precedence(e);
    let a = e.args().to_vec();
    if a.len() < 2 {
        // `'{} % {}'.format(*args)` of a `Mod` that evaluated away.
        return Err(PrintError::Index(format!(
            "Replacement index {} out of range for positional args tuple",
            a.len()
        )));
    }
    Ok(format!(
        "{} % {}",
        p.parenthesize(&a[0], prec)?,
        p.parenthesize(&a[1], super::base::mod_divisor_precedence(&a[1]))?,
    ))
}

/// The `(expr, cond)` pieces of a `Piecewise`.
pub(crate) fn pieces(e: &Expr) -> Vec<(Item, Expr)> {
    e.args()
        .iter()
        .map(|pair| (Item::Expr(pair.args()[0].clone()), pair.args()[1].clone()))
        .collect()
}

/// `AbstractPythonCodePrinter._print_Piecewise`: nested conditional
/// expressions.
pub(crate) fn piecewise(p: &mut CodePrinter, pairs: &[(Item, Expr)]) -> R<String> {
    let mut result: Vec<String> = Vec::new();
    for (i, (e, c)) in pairs.iter().enumerate() {
        if i == 0 {
            result.push("(".into());
        }
        result.push("(".into());
        result.push(p.print_item(e)?);
        result.push(")".into());
        result.push(" if ".into());
        result.push(p.print(c)?);
        result.push(" else ".into());
    }
    result.pop();
    if result.last().is_some_and(|s| s == "True") {
        result.truncate(result.len() - 2);
        result.push(")".into());
    } else {
        result.push(" else None)".into());
    }
    Ok(result.concat())
}

/// The `rel_op` of a relational.
pub(crate) fn rel_op(e: &Expr) -> &'static str {
    match e.node() {
        Node::Compound(k, _) => k.rel_op().unwrap_or("=="),
        _ => "==",
    }
}

/// Whether `x` is the rational `p/q`.
pub(super) fn is_rational(x: &Expr, p: i64, q: i64) -> bool {
    match x.as_number() {
        Some(Number::Integer(i)) => q == 1 && i.to_i64() == Some(p),
        Some(Number::Rational(r)) => r.numer().to_i64() == Some(p) && r.denom().to_i64() == Some(q),
        _ => false,
    }
}

/// `printer._hprint_Pow(expr, rational=rational, sqrt=sqrt)`, called
/// directly (SymPy's method of the Python printers).
pub fn hprint_pow_method(p: &mut CodePrinter, e: &Expr, rational: bool, sqrt: &str) -> R<String> {
    if !matches!(e.node(), crate::expr::Node::Pow(_)) {
        return Err(crate::code::PrintError::Other(crate::Error::Attribute(
            format!(
                "'{}' object has no attribute 'exp'",
                crate::order::class_name(e)
            ),
        )));
    }
    p.rational = rational;
    hprint_pow(p, e, sqrt)
}

/// `AbstractPythonCodePrinter._hprint_Pow(expr, rational, sqrt)`.
pub(super) fn hprint_pow(p: &mut CodePrinter, e: &Expr, sqrt: &str) -> R<String> {
    let rational = std::mem::take(&mut p.rational);
    let [b, x] = [&e.args()[0], &e.args()[1]];
    let prec = precedence(e);
    if is_rational(x, 1, 2) && !rational {
        let func = p.module_format(sqrt);
        let arg = p.print(b)?;
        return Ok(format!("{func}({arg})"));
    }
    if !rational && crate::assume::commutes(e) {
        if is_rational(x, -1, 2) {
            let func = p.module_format(sqrt);
            let one = p.print(&Context::global().one())?;
            let arg = p.print(b)?;
            return Ok(format!("{one}/{func}({arg})"));
        }
        if is_rational(x, -1, 1) {
            let one = p.print(&Context::global().one())?;
            let arg = p.parenthesize(b, prec)?;
            return Ok(format!("{one}/{arg}"));
        }
    }
    let base = p.parenthesize(b, prec)?;
    let ex = p.parenthesize(x, prec)?;
    Ok(format!("{base}**{ex}"))
}

/// A printer's `_operators`.
pub struct Operators {
    pub and: &'static str,
    pub or: &'static str,
    pub not: &'static str,
    pub xor: Option<&'static str>,
    pub equivalent: Option<&'static str>,
}

/// The `_operators` of `class`.
pub fn operators(class: Class) -> Operators {
    if class == Class::Maple {
        return Operators {
            and: "and",
            or: "or",
            not: "not ",
            xor: None,
            equivalent: None,
        };
    }
    if class == Class::R {
        return Operators {
            and: "&",
            or: "|",
            not: "!",
            xor: None,
            equivalent: None,
        };
    }
    if class == Class::Octave {
        return Operators {
            and: "&",
            or: "|",
            not: "~",
            xor: None,
            equivalent: None,
        };
    }
    if class == Class::Fortran {
        return Operators {
            and: ".and.",
            or: ".or.",
            not: ".not. ",
            xor: Some(".neqv."),
            equivalent: Some(".eqv."),
        };
    }
    if is_python(class) {
        Operators {
            and: "and",
            or: "or",
            not: "not",
            xor: None,
            equivalent: None,
        }
    } else {
        Operators {
            and: "&&",
            or: "||",
            not: "!",
            xor: None,
            equivalent: None,
        }
    }
}

/// `_get_statement`, `_get_comment`, `_declare_number_const` and
/// `_format_code` of the Python printers.
pub(super) fn statement(s: String) -> String {
    s
}

pub(super) fn comment(text: &str) -> String {
    format!("  # {text}")
}

pub(super) fn declare_number_const(name: &str, value: &str) -> String {
    format!("{name} = {value}")
}

/// `_print_Derivative_<f>(args, orders)` of the class that defines it.
pub(super) fn derivative(
    p: &mut CodePrinter,
    class: Class,
    f: &str,
    e: &Expr,
) -> Option<R<String>> {
    match (class, f) {
        (Class::Mpmath, "zeta") => Some(others::derivative_zeta(p, e)),
        _ => None,
    }
}
