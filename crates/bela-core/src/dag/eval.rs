//! Numerical evaluation in `f64`, memoized over the DAG.

use crate::error::{Error, Result};
use crate::expr::{Expr, Func, Node, Symbol};
use crate::traverse::try_map_post_order;

/// Evaluate `roots` with `values[k].1` for the symbol `values[k].0`.
///
/// Symbols match by identity (name, assumptions and kind), never by name
/// alone: `Symbol('x', positive=True)` or a `Dummy('x')` is not the plain
/// `x`. A later entry for the same symbol replaces an earlier one. Keys that
/// aren't symbols are an error, and so are roots or keys from another
/// context. Both bindings (C `bela_evaluate`, Python `evaluate_floats`)
/// call this.
pub fn evaluate_at(roots: &[Expr], values: &[(Expr, f64)]) -> Result<Vec<f64>> {
    if let Some(first) = roots.first().or(values.first().map(|(k, _)| k)) {
        first
            .context()
            .check_all(roots.iter().chain(values.iter().map(|(k, _)| k)))?;
    }
    // Grouped by name, so a lookup compares full symbols only among
    // namesakes.
    let mut by_name: std::collections::HashMap<&str, Vec<(&Symbol, f64)>> =
        std::collections::HashMap::new();
    for (k, v) in values {
        let Node::Symbol(s) = k.node() else {
            return Err(Error::InvalidArgument(format!(
                "evaluate() keys must be symbols, not {k}"
            )));
        };
        let namesakes = by_name.entry(s.name()).or_default();
        match namesakes.iter_mut().find(|e| e.0 == s) {
            Some(e) => e.1 = *v,
            None => namesakes.push((s, *v)),
        }
    }
    evaluate(roots, &|s| {
        by_name
            .get(s.name())?
            .iter()
            .find(|e| e.0 == s)
            .map(|e| e.1)
    })
}

/// Evaluate `roots` with symbol values from `value`. Complex results and
/// special values evaluate to NaN; a symbol without a value is an error.
pub fn evaluate(roots: &[Expr], value: &dyn Fn(&Symbol) -> Option<f64>) -> Result<Vec<f64>> {
    try_map_post_order(roots, |node, args: Vec<f64>| {
        Ok(match node {
            Node::Number(n) => n.to_f64(),
            Node::Symbol(s) => value(s).ok_or_else(|| {
                Error::InvalidArgument(format!("no value for symbol {}", s.name()))
            })?,
            Node::Special(_) => f64::NAN,
            Node::Add(_) => args.iter().sum(),
            Node::Mul(_) => args.iter().product(),
            Node::Pow([_, e]) => match e
                .as_number()
                .and_then(|n| n.as_integer())
                .and_then(|i| i.to_i64())
            {
                Some(k) if i32::try_from(k).is_ok() => args[0].powi(k as i32),
                _ => args[0].powf(args[1]),
            },
            Node::Func(f, _) => apply(*f, &args),
            Node::Compound(k, _) => {
                return Err(Error::Unsupported(format!(
                    "numerical evaluation of {}",
                    k.name()
                )));
            }
            Node::Opaque(c, _) => {
                return Err(Error::Unsupported(format!(
                    "numerical evaluation of {}",
                    c.name()
                )));
            }
            Node::Str(_) => {
                return Err(Error::Unsupported("numerical evaluation of Str".into()));
            }
            Node::Apply(h, _) => {
                let z: Vec<num_complex::Complex64> = args
                    .iter()
                    .map(|&v| num_complex::Complex64::new(v, 0.0))
                    .collect();
                match h.def().and_then(|d| d.value(&z)) {
                    Some(v) if v.im == 0.0 => v.re,
                    Some(_) => f64::NAN,
                    None => {
                        return Err(Error::Unsupported(format!(
                            "numerical value of the function {}",
                            h.name()
                        )));
                    }
                }
            }
        })
    })
}

/// Python's `x % y` for floats: the remainder has the sign of `y`.
pub fn py_mod(x: f64, y: f64) -> f64 {
    if y == 0.0 {
        return f64::NAN;
    }
    let r = x % y;
    if r != 0.0 && ((r < 0.0) != (y < 0.0)) {
        r + y
    } else {
        r
    }
}

/// A function of `sympy.codegen` at `f64` arguments (NaN where it has
/// no numeric value).
fn codegen_value_f64(f: Func, a: &[f64]) -> f64 {
    let x = a[0];
    match f {
        Func::Expm1 => x.exp_m1(),
        Func::Log1p => x.ln_1p(),
        Func::Exp2 => x.exp2(),
        Func::Log2 => x.log2(),
        Func::Fma => x.mul_add(a[1], a[2]),
        Func::Log10 => x.log10(),
        Func::CSqrt => x.sqrt(),
        Func::CCbrt => x.cbrt(),
        Func::Hypot => x.hypot(a[1]),
        Func::Logaddexp => {
            let (m, d) = (x.max(a[1]), (x - a[1]).abs());
            m + (-d).exp().ln_1p()
        }
        Func::Logaddexp2 => {
            let (m, d) = (x.max(a[1]), (x - a[1]).abs());
            m + (-d).exp2().ln_1p() / std::f64::consts::LN_2
        }
        Func::Cosm1 => -2.0 * (x / 2.0).sin().powi(2),
        Func::Powm1 => (a[1] * x.ln()).exp_m1(),
        Func::NpMinimum => a.iter().copied().fold(f64::INFINITY, f64::min),
        Func::NpMaximum => a.iter().copied().fold(f64::NEG_INFINITY, f64::max),
        _ => f64::NAN,
    }
}

/// Apply a built-in function to `f64` arguments.
pub fn apply(f: Func, a: &[f64]) -> f64 {
    let x = a[0];
    match f {
        f if f.is_special_fn() => crate::special::special_value_f64(f, a),
        f if f.is_codegen_fn() => codegen_value_f64(f, a),
        f if f.is_transform() => f64::NAN,
        Func::Sin => x.sin(),
        Func::Cos => x.cos(),
        Func::Tan => x.tan(),
        Func::Asin => x.asin(),
        Func::Acos => x.acos(),
        Func::Atan => x.atan(),
        Func::Atan2 => x.atan2(a[1]),
        Func::Sinh => x.sinh(),
        Func::Cosh => x.cosh(),
        Func::Tanh => x.tanh(),
        Func::Exp => x.exp(),
        Func::Log => x.ln(),
        Func::Abs => x.abs(),
        Func::Asinh => x.asinh(),
        Func::Acosh => x.acosh(),
        Func::Atanh => x.atanh(),
        Func::Cot => 1.0 / x.tan(),
        Func::Coth => 1.0 / x.tanh(),
        Func::Acot => {
            if x == 0.0 {
                std::f64::consts::FRAC_PI_2
            } else {
                (1.0 / x).atan()
            }
        }
        Func::Acoth => (1.0 / x).atanh(),
        Func::Sec => 1.0 / x.cos(),
        Func::Csc => 1.0 / x.sin(),
        Func::Sech => 1.0 / x.cosh(),
        Func::Csch => 1.0 / x.sinh(),
        Func::Asec => (1.0 / x).acos(),
        Func::Acsc => (1.0 / x).asin(),
        Func::Asech => (1.0 / x).acosh(),
        Func::Acsch => (1.0 / x).asinh(),
        // Real arguments.
        Func::Re | Func::Conjugate | Func::Adjoint | Func::Transpose => x,
        Func::Im => 0.0,
        Func::Arg => {
            if x < 0.0 {
                std::f64::consts::PI
            } else {
                0.0
            }
        }
        Func::Sign => {
            if x > 0.0 {
                1.0
            } else if x < 0.0 {
                -1.0
            } else {
                0.0
            }
        }
        Func::Heaviside => {
            if x > 0.0 {
                1.0
            } else if x < 0.0 {
                0.0
            } else {
                a[1]
            }
        }
        Func::DiracDelta => {
            if x != 0.0 {
                0.0
            } else {
                f64::NAN
            }
        }
        Func::Max => a.iter().copied().fold(f64::NEG_INFINITY, f64::max),
        Func::Piecewise => f64::NAN,
        Func::Min => a.iter().copied().fold(f64::INFINITY, f64::min),
        Func::Floor => x.floor(),
        Func::Ceiling => x.ceil(),
        Func::Frac => x - x.floor(),
        Func::Mod => py_mod(x, a[1]),
        Func::Factorial
        | Func::Factorial2
        | Func::Binomial
        | Func::RisingFactorial
        | Func::FallingFactorial
        | Func::Gamma
        | Func::LogGamma
        | Func::Polygamma
        | Func::Zeta
        | Func::Beta
        | Func::Catalan
        | Func::Harmonic
        | Func::Jacobi
        | Func::Gegenbauer
        | Func::ChebyshevT
        | Func::ChebyshevU
        | Func::ChebyshevTRoot
        | Func::ChebyshevURoot
        | Func::Legendre
        | Func::AssocLegendre
        | Func::Hermite
        | Func::HermiteProb
        | Func::Laguerre
        | Func::AssocLaguerre
        | Func::Fibonacci
        | Func::Lucas
        | Func::Tribonacci
        | Func::Bernoulli
        | Func::Bell
        | Func::Euler
        | Func::Genocchi
        | Func::Andre
        | Func::Partition
        | Func::Motzkin
        | Func::Totient
        | Func::ReducedTotient
        | Func::Mobius
        | Func::Primenu
        | Func::Primeomega
        | Func::Primepi
        | Func::DivisorSigma
        | Func::UdivisorSigma
        | Func::LegendreSymbol
        | Func::JacobiSymbol
        | Func::KroneckerSymbol => {
            let z: Vec<num_complex::Complex64> = a
                .iter()
                .map(|&v| num_complex::Complex64::new(v, 0.0))
                .collect();
            match crate::special::value(f, &z) {
                Some(v) if v.im.abs() <= 1e-12 * v.re.abs() => v.re,
                _ => f64::NAN,
            }
        }
        Func::KroneckerDelta => {
            if a[0] == a[1] {
                1.0
            } else {
                0.0
            }
        }
        _ => unreachable!("special functions are handled above"),
    }
}

#[cfg(test)]
#[path = "eval/tests.rs"]
mod tests;
