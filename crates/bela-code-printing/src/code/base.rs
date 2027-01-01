//! `CodePrinter`'s own methods: symbols, functions (known, implemented,
//! rewritten, unknown), derivatives, number symbols, logic, products and
//! the classes it can't print.

use super::python::operators;
use super::{Ask, CodePrinter, Known, PrintError, R, resolve};
use crate::display::precedence::precedence;
use crate::display::precedence::{self};
use crate::expr::{Expr, Func, Node};
use crate::order::{SortKeys, class_name, sympy_args};
use crate::rewrite::Target;

/// `CodePrinter._print_<name>(e)`.
pub(super) fn call(p: &mut CodePrinter, name: &str, e: &Expr) -> R<String> {
    let args = e.args();
    match name {
        "Dummy" => Ok(dummy(e)),
        "Symbol" => code_symbol(p, e),
        "Function" | "Expr" => print_function(p, e),
        "Derivative" => derivative(p, e),
        "NumberSymbol" => number_symbol(p, e),
        "Catalan" | "EulerGamma" | "GoldenRatio" | "TribonacciConstant" | "Exp1" | "Pi" => {
            p.call_named("NumberSymbol", e)
        }
        "And" | "Or" => {
            let ops = operators(p.class);
            let op = if name == "And" { ops.and } else { ops.or };
            let prec = precedence(e);
            let mut a = args.to_vec();
            let mut keys = SortKeys;
            crate::order::sort_by_key(&mut a, |x| keys.key(x));
            let parts: Vec<String> = a
                .iter()
                .map(|x| p.parenthesize(x, prec))
                .collect::<R<_>>()?;
            Ok(parts.join(&format!(" {op} ")))
        }
        "Xor" | "Equivalent" => {
            let ops = operators(p.class);
            let op = if name == "Xor" {
                ops.xor
            } else {
                ops.equivalent
            };
            // Chaining binary equivalence tests parity, not the all-equal
            // meaning of an n-ary Equivalent.
            match op.filter(|_| name != "Equivalent" || args.len() <= 2) {
                None => {
                    let nnf = e.context().to_nnf(e)?;
                    p.print(&nnf)
                }
                Some(op) => {
                    let prec = precedence(e);
                    let parts: Vec<String> = args
                        .iter()
                        .map(|x| p.parenthesize(x, prec))
                        .collect::<R<_>>()?;
                    Ok(parts.join(&format!(" {op} ")))
                }
            }
        }
        "Not" => {
            let prec = precedence(e);
            let not = operators(p.class).not;
            Ok(format!("{not}{}", p.parenthesize(&args[0], prec)?))
        }
        "BooleanFunction" => {
            let nnf = e.context().to_nnf(e)?;
            p.print(&nnf)
        }
        "isnan" | "isinf" => Ok(format!("{name}({})", p.print_args(args, ", ")?)),
        "Mul" => mul(p, e),
        _ => p.not_supported(e),
    }
}

/// `CodePrinter._print_Dummy`.
pub(super) fn dummy(e: &Expr) -> String {
    let Node::Symbol(s) = e.node() else {
        return crate::display::to_str(e);
    };
    if s.name().starts_with("Dummy_") {
        format!("_{}", s.name())
    } else {
        format!(
            "{}_{}",
            s.name(),
            s.dummy_index().unwrap_or_else(|| crate::Integer::from(0))
        )
    }
}

/// A reserved word as a name: `ValueError` with `error_on_reserved`,
/// else the name with `reserved_word_suffix`.
pub(super) fn reserved(p: &CodePrinter, name: &str) -> R<String> {
    if p.s.error_on_reserved {
        return Err(PrintError::Value(format!(
            "This expression includes the symbol \"{name}\" which is a reserved keyword in this language."
        )));
    }
    Ok(format!("{name}{}", p.s.reserved_word_suffix))
}

/// `CodePrinter._print_Symbol`: the name, with the suffix if it is a
/// reserved word.
pub(super) fn code_symbol(p: &mut CodePrinter, e: &Expr) -> R<String> {
    let name = match e.node() {
        Node::Symbol(s) => s.name().to_string(),
        _ => crate::display::to_str(e),
    };
    if p.s.reserved_words.contains(&name) {
        return reserved(p, &name);
    }
    Ok(name)
}

/// `CodePrinter._rewriteable_functions`: the function a function is
/// rewritten to, and the functions the rewrite needs.
pub(super) fn rewriteable_function(name: &str) -> Option<(&'static str, &'static [&'static str])> {
    Some(match name {
        "cot" => ("tan", &[]),
        "csc" => ("sin", &[]),
        "sec" => ("cos", &[]),
        "acot" => ("atan", &[]),
        "acsc" => ("asin", &[]),
        "asec" => ("acos", &[]),
        "coth" | "csch" | "sech" => ("exp", &[]),
        "acoth" | "acsch" | "asech" => ("log", &[]),
        "catalan" => ("gamma", &[]),
        "fibonacci" | "lucas" => ("sqrt", &[]),
        "beta" => ("gamma", &[]),
        "sinc" => ("sin", &["Piecewise"]),
        "Mod" => ("floor", &[]),
        "factorial" => ("gamma", &[]),
        "factorial2" => ("gamma", &["Piecewise"]),
        "subfactorial" => ("uppergamma", &[]),
        "RisingFactorial" | "FallingFactorial" => ("gamma", &["Piecewise"]),
        "binomial" => ("gamma", &[]),
        "frac" => ("floor", &[]),
        "Max" | "Min" | "Heaviside" | "SingularityFunction" => ("Piecewise", &[]),
        "erf2" | "erfc" => ("erf", &[]),
        "Li" | "Ei" => ("li", &[]),
        "dirichlet_eta" => ("zeta", &[]),
        "riemann_xi" => ("zeta", &["gamma"]),
        _ => return None,
    })
}

/// `_can_print(name)`: a known function, or one the printer has a method
/// for.
pub(super) fn can_print(p: &CodePrinter, name: &str) -> bool {
    p.s.known(name).is_some() || resolve(p.class, name).is_some()
}

/// `expr.func.__name__`.
pub(super) fn func_name(e: &Expr) -> String {
    match e.node() {
        Node::Func(f, _) => f.name().to_string(),
        Node::Apply(h, _) => h.name().to_string(),
        _ => class_name(e).to_string(),
    }
}

/// `CodePrinter._print_Function`.
pub(super) fn print_function(p: &mut CodePrinter, e: &Expr) -> R<String> {
    let name = func_name(e);
    let args = sympy_args(e);
    match p.s.known(&name).cloned() {
        Some(Known::Name(f)) => {
            return Ok(format!("{f}({})", p.print_args(&args, ", ")?));
        }
        Some(Known::Conditional) => {
            if let Some(s) = p.call_hook(e, Ask::Known(&name))? {
                return Ok(s);
            }
            if !p.hooked() && name == "Abs" {
                let f = super::c::abs_name(e);
                return Ok(format!("{f}({})", p.print_args(&args, ", ")?));
            }
        }
        None => {
            if p.hooked()
                && let Some(s) = p.call_hook(e, Ask::Implemented)?
            {
                return Ok(s);
            }
            if p.class == super::Class::Python
                && let Node::Func(Func::Acot, args) = e.node()
                && let [arg] = args.as_ref()
            {
                let atan = p.module_format("math.atan");
                let pi = p.module_format("math.pi");
                let arg = p.print(arg)?;
                // Evaluate the argument only once. Both signed zeros take
                // the same value rather than dividing by zero.
                return Ok(format!("(lambda u: {atan}(1/u) if u else {pi}/2)({arg})"));
            }
            if let Some((target, required)) = rewriteable_function(&name)
                && can_print(p, target)
                && required.iter().all(|f| can_print(p, f))
                && let Some(t) = Target::from_name(target)
            {
                // Code generation follows the target's historical Ei spelling,
                // not the guarded symbolic rewrite (whose fallback is Ei itself).
                let c = e.context();
                let r = if let Node::Func(Func::Ei, args) = e.node() {
                    let z = &args[0];
                    let arg = match z.node() {
                        Node::Func(Func::Log, a) if a.len() == 1 => a[0].clone(),
                        _ => c.func(Func::Exp, &[z.clone()])?,
                    };
                    c.func(Func::LogIntegral, &[arg])?
                } else {
                    c.rewrite(e, t)?
                };
                return Ok(format!("({})", p.print(&r)?));
            }
        }
    }
    let is_function = super::mro::mro(e).contains(&"Application");
    if is_function && p.s.allow_unknown_functions {
        return Ok(format!("{name}({})", p.print_args(&args, ", ")?));
    }
    p.not_supported(e)
}

/// `CodePrinter._print_Derivative`: the printer's
/// `_print_Derivative_<f>(args, orders)`.
fn derivative(p: &mut CodePrinter, e: &Expr) -> R<String> {
    let a = e.args();
    let obj = &a[0];
    if sympy_args(obj)
        .iter()
        .any(|x| !matches!(x.node(), Node::Symbol(_)))
    {
        return Err(PrintError::DerivativeArgs);
    }
    let f = func_name(obj);
    let method = format!("_print_Derivative_{f}");
    if p.hooked()
        && let Some(s) = p.call_hook(e, Ask::Derivative(&method))?
    {
        return Ok(s);
    }
    if let Some(class) = resolve(p.class, &format!("Derivative_{f}"))
        && let Some(r) = super::python::derivative(p, class, &f, e)
    {
        return r;
    }
    if p.s.strict {
        return Err(PrintError::NotSupported {
            expr: e.clone(),
            method: Some(method),
        });
    }
    p.not_supported(e)
}

/// The derivative orders of the function's arguments, in order.
pub(super) fn derivative_orders(e: &Expr) -> Vec<Expr> {
    let a = e.args();
    let obj_args = sympy_args(&a[0]);
    obj_args
        .iter()
        .map(|x| {
            a[1..]
                .iter()
                .find(|pair| &pair.args()[0] == x)
                .map(|pair| pair.args()[1].clone())
                .unwrap_or_else(|| e.context().zero())
        })
        .collect()
}

/// `CodePrinter._print_NumberSymbol`: the value inline, or the name with
/// the constant declared at the top.
pub(super) fn number_symbol(p: &mut CodePrinter, e: &Expr) -> R<String> {
    let c = e.context();
    let v = c
        .evalf(e, p.s.precision, &Default::default())
        .map_err(|err| PrintError::Value(format!("{err:?}")))?;
    if p.s.inline {
        return p.print(&v);
    }
    if !p.state.number_symbols.iter().any(|(k, _)| k == e) {
        p.state.number_symbols.push((e.clone(), v));
    }
    Ok(crate::display::to_str(e))
}

/// `PRECEDENCE["Pow"] + PRECEDENCE["Mul"]` halved, for a unary minus.
const PREC_UNARY_MINUS: u32 = (precedence::POW + precedence::MUL) / 2;

/// The divisor of an infix modulo can print as a division even though its
/// expression node is a power. Protect the entire reciprocal, not just its base.
pub(super) fn mod_divisor_precedence(den: &Expr) -> u32 {
    if let Node::Pow([_, exponent]) = den.node()
        && crate::assume::ask(exponent, crate::assume::Fact::Negative) == Some(true)
    {
        precedence::POW
    } else {
        precedence::MUL
    }
}

/// `CodePrinter._print_Mul`.
pub(super) fn mul(p: &mut CodePrinter, e: &Expr) -> R<String> {
    let c = e.context();
    // The sign-stripped factors bind at multiplication level. A negative
    // product's own lower precedence must not leak into its factors.
    let prec = precedence::MUL;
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
    let mut a: Vec<Expr> = Vec::new();
    let mut b: Vec<Expr> = Vec::new();
    for item in &factors {
        if let Node::Pow([base, x]) = item.node()
            && crate::assume::commutes(item)
            && let Some(n) = x.as_number().filter(|n| n.is_exact() && n.is_negative())
        {
            if !n.is_minus_one() {
                b.push(c.raw_pow(base, &c.neg_(x)));
            } else {
                b.push(c.pow_(base, &c.neg_(x)));
            }
            continue;
        }
        a.push(item.clone());
    }
    if a.is_empty() {
        a.push(c.one());
    }
    let a_str: Vec<String> = if a.len() == 1 && sign == "-" {
        vec![p.parenthesize(&a[0], PREC_UNARY_MINUS)?]
    } else {
        a.iter()
            .map(|x| p.parenthesize(x, prec))
            .collect::<R<_>>()?
    };
    let b_str: Vec<String> = b
        .iter()
        .map(|x| p.parenthesize(x, prec))
        .collect::<R<_>>()?;
    Ok(match b.len() {
        0 => format!("{sign}{}", a_str.join("*")),
        1 => format!("{sign}{}/{}", a_str.join("*"), b_str[0]),
        _ => format!("{sign}{}/({})", a_str.join("*"), b_str.join("*")),
    })
}
