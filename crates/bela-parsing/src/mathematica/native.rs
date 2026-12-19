//! Full-form lists to engine expressions without Python: SymPy's
//! `_from_fullformlist_to_sympy` over the part of `_node_conversions`
//! the engine builds natively.
//!
//! Heads in SymPy's table that need Python-level machinery (`Function`
//! with slots, `Expand`, `Simplify`, `Cancel`, `TrigExpand`, `Defer`,
//! `Flatten`, the prime functions) raise
//! [`Fail::Unsupported`]; heads outside the table become undefined
//! functions, as in SymPy.
use bela_core::function::FunctionHead;
use bela_core::{Compound, Context, Expr, Func, Special};

use super::{Fail, IdentifierVersion, Tok, fullform};

/// What a full-form head converts to.
enum Head {
    Mul,
    Add,
    Pow,
    Rational,
    /// `log` with the arguments reversed (`Log[b, x]` is `log(x, b)`).
    Log,
    /// `log(x, base)`.
    LogBase(i64),
    /// `atan2` with the arguments reversed, or `atan` of one argument.
    ArcTan,
    /// `S.Zero` whatever the arguments.
    Null,
    Tuple,
    Rel(Compound),
    Not,
    BooleanLattice(bool),
    /// A built-in function by its engine name.
    Func(&'static str),
}

/// The natively built part of SymPy's `_node_conversions`.
fn head(name: &str) -> Option<Head> {
    Some(match name {
        "Times" => Head::Mul,
        "Plus" => Head::Add,
        "Power" => Head::Pow,
        "Rational" => Head::Rational,
        "Log" => Head::Log,
        "Log2" => Head::LogBase(2),
        "Log10" => Head::LogBase(10),
        "ArcTan" => Head::ArcTan,
        "Null" => Head::Null,
        "Not" => Head::Not,
        "And" => Head::BooleanLattice(true),
        "Or" => Head::BooleanLattice(false),
        "List" => Head::Tuple,
        "Greater" => Head::Rel(Compound::StrictGreaterThan),
        "GreaterEqual" => Head::Rel(Compound::GreaterThan),
        "Less" => Head::Rel(Compound::StrictLessThan),
        "LessEqual" => Head::Rel(Compound::LessThan),
        "Equal" => Head::Rel(Compound::Equality),
        _ => Head::Func(func_name(name)?),
    })
}

/// Mathematica heads of SymPy's table naming one built-in function.
fn func_name(name: &str) -> Option<&'static str> {
    Some(match name {
        "Exp" => "exp",
        "Sqrt" => "sqrt",
        "Sin" => "sin",
        "Cos" => "cos",
        "Tan" => "tan",
        "Cot" => "cot",
        "Sec" => "sec",
        "Csc" => "csc",
        "ArcSin" => "asin",
        "ArcCos" => "acos",
        "ArcCot" => "acot",
        "ArcSec" => "asec",
        "ArcCsc" => "acsc",
        "Sinh" => "sinh",
        "Cosh" => "cosh",
        "Tanh" => "tanh",
        "Coth" => "coth",
        "Sech" => "sech",
        "Csch" => "csch",
        "ArcSinh" => "asinh",
        "ArcCosh" => "acosh",
        "ArcTanh" => "atanh",
        "ArcCoth" => "acoth",
        "ArcSech" => "asech",
        "ArcCsch" => "acsch",
        "Im" => "im",
        "Re" => "re",
        "Polylog" => "polylog",
        "Sign" => "sign",
        "Mod" => "Mod",
        "Max" => "Max",
        "Min" => "Min",
        "Pochhammer" => "RisingFactorial",
        "ExpIntegralEi" => "Ei",
        "SinIntegral" => "Si",
        "CosIntegral" => "Ci",
        "AiryAi" => "airyai",
        "AiryAiPrime" => "airyaiprime",
        "AiryBi" => "airybi",
        "AiryBiPrime" => "airybiprime",
        "LogIntegral" => "li",
        "Factorial" => "factorial",
        _ => return None,
    })
}

/// Heads of SymPy's table the engine does not build natively.
const PYTHON_ONLY: &[&str] = &[
    "Expand",
    "Cancel",
    "TrigExpand",
    "Simplify",
    "Defer",
    "Identity",
    "Flatten",
    "PrimePi",
    "Prime",
    "PrimeQ",
];

fn func(c: &Context, name: &str, args: &[Expr]) -> Result<Expr, Fail> {
    if name == "sqrt" {
        let [a] = args else {
            return Err(Fail::Type(format!(
                "sqrt() takes 1 positional argument but {} were given",
                args.len()
            )));
        };
        return Ok(c.sqrt(a)?);
    }
    let f = Func::from_name(name)
        .ok_or_else(|| Fail::Unsupported(format!("no native function {name}")))?;
    Ok(c.func(f, args)?)
}

fn apply(c: &Context, h: Head, args: Vec<Expr>) -> Result<Expr, Fail> {
    let rev = || args.iter().rev().cloned().collect::<Vec<_>>();
    Ok(match h {
        Head::Mul => c.mul(args)?,
        Head::Add => c.add(args)?,
        Head::Pow | Head::Rational => {
            let [a, b] = &args[..] else {
                return Err(Fail::Type(format!(
                    "expected 2 arguments, got {}",
                    args.len()
                )));
            };
            if matches!(h, Head::Pow) {
                c.pow(a, b)?
            } else {
                c.div(a, b)?
            }
        }
        Head::Log => func(c, "log", &rev())?,
        Head::LogBase(b) => func(c, "log", &[args_one(&args)?, c.integer(b)])?,
        Head::ArcTan if args.len() == 2 => func(c, "atan2", &rev())?,
        Head::ArcTan => func(c, "atan", &args)?,
        Head::Null => c.zero(),
        Head::Not => c.not(&args_one(&args)?)?,
        Head::BooleanLattice(is_and) => c.and_or(is_and, args)?,
        Head::Tuple => c.tuple(&args)?,
        Head::Rel(k) => {
            let [a, b] = &args[..] else {
                return Err(Fail::Type(format!(
                    "expected 2 arguments, got {}",
                    args.len()
                )));
            };
            c.relational(k, a, b)?
        }
        Head::Func(name) => func(c, name, &args)?,
    })
}

fn args_one(args: &[Expr]) -> Result<Expr, Fail> {
    match args {
        [a] => Ok(a.clone()),
        _ => Err(Fail::Type(format!(
            "expected 1 argument, got {}",
            args.len()
        ))),
    }
}

/// The digits of a decimal literal, as SymPy's `Float(str)` counts them
/// for its precision (at least 15).
fn float_dps(s: &str) -> i64 {
    let digits: String = s.chars().filter(char::is_ascii_digit).collect();
    let sig = digits.trim_start_matches('0').len();
    (sig as i64).max(15)
}

/// `sympify(s)` of a leaf: an integer, a decimal, a constant or a symbol.
fn leaf(c: &Context, s: &str, version: IdentifierVersion) -> Result<Expr, Fail> {
    let body = s.strip_prefix('-').unwrap_or(s);
    let neg = body.len() != s.len();
    let value = if !body.is_empty() && body.chars().all(|ch| ch.is_ascii_digit()) {
        c.integer(
            body.parse::<bela_core::Integer>()
                .map_err(|_| Fail::Unsupported(format!("number {s}")))?,
        )
    } else if !body.is_empty()
        && body.chars().all(|ch| ch.is_ascii_digit() || ch == '.')
        && body.chars().filter(|ch| *ch == '.').count() == 1
        && body.chars().any(|ch| ch.is_ascii_digit())
    {
        use bela_core::bela_mp::{Rnd, mpf};
        let prec = bela_core::dps_to_prec(float_dps(body));
        let m = mpf::from_str(body, prec, Rnd::Nearest)
            .map_err(|_| Fail::Unsupported(format!("number {s}")))?;
        c.float_mpf(m, prec, false)
    } else if neg {
        return Err(Fail::Unsupported(format!("leaf {s}")));
    } else {
        return constant_or_symbol(c, s, version);
    };
    if neg { Ok(c.neg(&value)?) } else { Ok(value) }
}

/// Canonical native constants, including Mathematica's alternate atom names.
/// Bindings use this table too instead of duplicating atom interpretation.
pub fn atom_special(s: &str) -> Option<Special> {
    match s {
        "I" | "ImaginaryI" | "ImaginaryJ" => Some(Special::ImaginaryUnit),
        "Pi" | "pi" => Some(Special::Pi),
        "E" | "ExponentialE" => Some(Special::E),
        "oo" => Some(Special::Infinity),
        "zoo" => Some(Special::ComplexInfinity),
        "nan" => Some(Special::NaN),
        "EulerGamma" => Some(Special::EulerGamma),
        "Catalan" => Some(Special::Catalan),
        "GoldenRatio" => Some(Special::GoldenRatio),
        _ => None,
    }
}

fn constant_or_symbol(c: &Context, s: &str, version: IdentifierVersion) -> Result<Expr, Fail> {
    if matches!(s, "True" | "False") {
        return Ok(c.boolean(s == "True"));
    }
    if let Some(sp) = atom_special(s) {
        return Ok(c.special(sp));
    }
    let valid = version.is_literal(s);
    if !valid || Func::from_name(s).is_some() || matches!(s, "S" | "N" | "Q" | "O") {
        return Err(Fail::Unsupported(format!("leaf {s}")));
    }
    Ok(c.symbol(s))
}

struct DerivativeSpec<'a> {
    function: &'a Tok,
    orders: Vec<bela_core::Integer>,
    arguments: Option<&'a [Tok]>,
}

fn derivative_spec(t: &Tok) -> Option<DerivativeSpec<'_>> {
    let Tok::L(v) = t else { return None };
    let Tok::L(h) = v.first()? else { return None };
    let (spec, function, arguments) = if h.first()?.is("Derivative") && v.len() == 2 {
        (h, &v[1], None)
    } else {
        let [Tok::L(spec), function] = h.as_slice() else {
            return None;
        };
        if !spec.first()?.is("Derivative") || spec.len() != v.len() {
            return None;
        }
        (spec, function, Some(&v[1..]))
    };
    let orders = spec[1..]
        .iter()
        .map(|o| {
            let Tok::S(o) = o else { return None };
            if o.is_empty() || !o.chars().all(|ch| ch.is_ascii_digit()) {
                return None;
            }
            o.parse().ok()
        })
        .collect::<Option<Vec<_>>>()?;
    Some(DerivativeSpec {
        function,
        orders,
        arguments,
    })
}

/// Whether a full-form node is a complete curried derivative idiom.
/// Bindings use this only to dispatch to the native converter, not to rebuild
/// derivatives through Python constructors.
pub fn is_derivative(t: &Tok) -> bool {
    derivative_spec(t)
        .is_some_and(|spec| matches!(spec.function, Tok::S(_)) || spec.arguments.is_none())
}

/// Conversion-only compatibility for a bare derivative of a compound value.
/// Raw FullForm keeps the true curried operator; conversion keeps the reviewed
/// unevaluated legacy result rather than calling an expression as a function.
/// Repeated primes remain repeated formal Derivative applications, not actual
/// differentiation with respect to invented variables.
pub fn compound_derivative_legacy_form(t: &Tok) -> Result<Option<Tok>, Fail> {
    let Some(spec) = derivative_spec(t) else {
        return Ok(None);
    };
    if !matches!(spec.function, Tok::L(_)) || spec.arguments.is_some() || spec.orders.len() != 1 {
        return Ok(None);
    }
    let count = spec.orders[0].to_string().parse::<usize>().map_err(|_| {
        Fail::Unsupported("compound derivative expansion exceeds addressable size".into())
    })?;
    let mut value = spec.function.clone();
    for _ in 0..count {
        value = Tok::L(vec![Tok::S("Derivative".into()), value]);
    }
    Ok(Some(value))
}

fn derivative_expr(
    c: &Context,
    spec: DerivativeSpec<'_>,
    version: IdentifierVersion,
) -> Result<Expr, Fail> {
    let apply_function = |args: &[Expr]| -> Result<Expr, Fail> {
        let Tok::S(name) = spec.function else {
            return Err(Fail::Unsupported("a compound derivative function".into()));
        };
        if let Some(h) = head(name) {
            apply(c, h, args.to_vec())
        } else {
            Ok(c.apply(&FunctionHead::undefined(name, &[])?, args)?)
        }
    };
    let args = spec
        .arguments
        .map(|args| {
            args.iter()
                .map(|a| to_expr_version(c, a, version))
                .collect::<Result<Vec<_>, _>>()
        })
        .transpose()?;
    let plain_symbols = args.as_ref().is_some_and(|a| {
        a.iter()
            .all(|e| matches!(e.node(), bela_core::Node::Symbol(_)))
            && a.iter().enumerate().all(|(i, e)| !a[..i].contains(e))
    });
    let slots = if plain_symbols {
        args.as_ref().unwrap().clone()
    } else {
        spec.orders
            .iter()
            .map(|_| c.dummy(None, &[], None))
            .collect::<Result<Vec<_>, _>>()?
    };
    let vc = slots
        .iter()
        .cloned()
        .zip(spec.orders.into_iter().map(|n| c.integer(n)))
        .collect::<Vec<_>>();
    let d = c.derivative(&apply_function(&slots)?, &vc, false)?;
    if plain_symbols {
        return Ok(c.derivative_doit_shallow(&d)?);
    }
    match args {
        None => Ok(c.lambda_new(&c.tuple(&slots)?, &c.derivative_doit_shallow(&d)?)?),
        Some(args) => Ok(c.subs_doit_deep(&c.subs_node(&d, &slots, &args)?, false)?),
    }
}

/// The native value form of the existing Function-slot conversion policy.
/// Runtime callbacks retain the protocol implementation in the shared adapter.
fn function(c: &Context, args: &[Expr]) -> Result<Expr, Fail> {
    match args {
        [signature, body] => Ok(c.lambda_new(signature, body)?),
        [body] => {
            let mut maximum: Option<i64> = None;
            let mut slots = Vec::new();
            for node in bela_core::traverse::post_order(std::slice::from_ref(body)) {
                if let bela_core::Node::Apply(head, values) = node.node()
                    && head.is_undefined()
                    && head.name() == "Slot"
                    && values.len() == 1
                {
                    let index = values[0]
                        .as_number()
                        .and_then(|number| number.as_integer())
                        .and_then(|integer| integer.to_i64())
                        .ok_or_else(|| Fail::Unsupported("noninteger Function slot".into()))?;
                    maximum = Some(maximum.map_or(index, |old| old.max(index)));
                    slots.push((node.clone(), index));
                }
            }
            let count = maximum
                .ok_or_else(|| Fail::Value("max() arg is an empty sequence".into()))?
                .max(0);
            let signature = (0..count)
                .map(|index| c.dummy(Some(&format!("dummy{index}")), &[], None))
                .collect::<Result<Vec<_>, _>>()?;
            let mut replacements = bela_core::hash::ExprMap::default();
            for (slot, index) in slots {
                if index > 0
                    && let Some(symbol) = signature.get((index - 1) as usize)
                {
                    replacements.insert(slot, symbol.clone());
                }
            }
            let body = bela_core::subs::xreplace(std::slice::from_ref(body), &replacements)?
                .into_iter()
                .next()
                .expect("one root");
            Ok(c.lambda_new(&c.tuple(&signature)?, &body)?)
        }
        _ => Err(Fail::Syntax(
            "Function node expects 1 or 2 arguments".into(),
        )),
    }
}

/// `_from_fullformlist_to_sympy` in the engine: each node's head applied
/// to its converted arguments.
pub fn to_expr(c: &Context, t: &Tok) -> Result<Expr, Fail> {
    to_expr_version(c, t, IdentifierVersion::default())
}

pub fn to_expr_version(c: &Context, t: &Tok, version: IdentifierVersion) -> Result<Expr, Fail> {
    if let Some(legacy) = compound_derivative_legacy_form(t)? {
        return to_expr_version(c, &legacy, version);
    }
    if let Some(spec) = derivative_spec(t) {
        return derivative_expr(c, spec, version);
    }
    match t {
        Tok::S(s) => leaf(c, s, version),
        Tok::L(v) => {
            let first = v
                .first()
                .ok_or_else(|| Fail::Index("list index out of range".into()))?;
            let Tok::S(name) = first else {
                return Err(Fail::Unsupported("a compound head".into()));
            };
            let args = v[1..]
                .iter()
                .map(|a| to_expr_version(c, a, version))
                .collect::<Result<Vec<_>, _>>()?;
            if name == "Function" {
                return function(c, &args);
            }
            if let Some(h) = head(name) {
                return apply(c, h, args);
            }
            if PYTHON_ONLY.contains(&name.as_str()) {
                return Err(Fail::Unsupported(format!("head {name}")));
            }
            let f = FunctionHead::undefined(name, &[])?;
            Ok(c.apply(&f, &args)?)
        }
    }
}

#[cfg(test)]
#[path = "native/function_slots_tests.rs"]
mod function_slots_tests;

/// `parse_mathematica(code)` in the engine, for the heads [`to_expr`]
/// builds.
pub fn parse_expr(c: &Context, code: &str) -> Result<Expr, Fail> {
    to_expr(c, &fullform(code)?)
}

#[cfg(test)]
#[path = "native/tests.rs"]
mod tests;

#[cfg(test)]
#[path = "native/context_tests.rs"]
mod context_tests;

#[cfg(test)]
#[path = "native/right_associative_tests.rs"]
mod right_associative_tests;

#[cfg(test)]
#[path = "native/formal_operator_tests.rs"]
mod formal_operator_tests;

#[cfg(test)]
#[path = "native/unary_plus_and_postfix_apply_tests.rs"]
mod unary_plus_and_postfix_apply_tests;

#[cfg(test)]
#[path = "native/messages_out_unset_tests.rs"]
mod messages_out_unset_tests;

#[cfg(test)]
#[path = "native/pattern_slot_tests.rs"]
mod pattern_slot_tests;

#[cfg(test)]
#[path = "native/prefix_apply_span_tests.rs"]
mod prefix_apply_span_tests;

#[cfg(test)]
#[path = "native/prime_syntax_conversion_tests.rs"]
mod prime_syntax_conversion_tests;
