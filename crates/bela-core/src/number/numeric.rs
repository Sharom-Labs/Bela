//! Approximate complex values of expressions without free symbols.
//!
//! SymPy decides facts such as `sin(2).is_positive` by evaluating numeric
//! expressions with `evalf`. This module plays that role with `f64`
//! arithmetic, which is enough to decide signs that aren't close to zero.

use num_complex::Complex64;
use num_traits::ToPrimitive as _;

use crate::expr::{Expr, Func, Node, Special};
use crate::hash::ExprMap;
use crate::number::{Number, hyperbolic};
use crate::traverse::post_order;

/// The value of `e` as a complex number, or `None` if `e` has free symbols,
/// contains an infinity or NaN, or doesn't evaluate to a finite value.
pub fn complex_value(e: &Expr) -> Option<Complex64> {
    value(e, false)
}

/// A numerical probe using the estimates returned by `evalf`. Callers need
/// their own tolerance; this is not the public `complex()` conversion.
pub fn complex_value_evalf(c: &crate::expr::Context, e: &Expr) -> Option<Complex64> {
    complex_value_evalf_bounded(c, e, usize::MAX)
}

/// Whether the value of a number refutes one of `facts` (that it is real, or
/// has a given sign) where the assumptions don't know. Only a part with digits
/// counts: one without can be a zero that rounding hides, as in
/// `log(2 + I) + log(2 - I) - log(5)`.
pub fn refuted_by_value(e: &Expr, facts: &[crate::assume::Fact]) -> bool {
    use crate::assume::Fact;
    let signs: Vec<f64> = facts
        .iter()
        .filter_map(|fact| match fact {
            Fact::Real | Fact::ExtendedReal => Some(0.0),
            Fact::Positive
            | Fact::Nonnegative
            | Fact::ExtendedPositive
            | Fact::ExtendedNonnegative => Some(1.0),
            Fact::Negative
            | Fact::Nonpositive
            | Fact::ExtendedNegative
            | Fact::ExtendedNonpositive => Some(-1.0),
            _ => None,
        })
        .collect();
    if signs.is_empty() || !crate::assume::is_number(e) || crate::build::deferred_error_pending() {
        return false;
    }
    let value = e
        .context()
        .evalf(e, 30, &crate::build::evalf::EvalfOptions::default())
        .ok()
        .filter(|v| complex_value(v).is_some())
        .and_then(|v| e.context().as_real_imag(&v, true, None));
    let _ = crate::build::take_deferred_error();
    let Some((re, im)) = value else {
        return false;
    };
    let with_digits = |part: &Expr| match part.as_number() {
        Some(Number::Float(f)) if f.prec() <= 1 => None,
        number => number.map(Number::to_f64),
    };
    let (re, im) = (with_digits(&re), with_digits(&im));
    // Beside the other part this one can be its rounding.
    let small = |other: Option<f64>| 1e-12 * other.unwrap_or(0.0).abs();
    im.is_some_and(|im| im.abs() > small(re))
        || re.is_some_and(|re| signs.iter().any(|sign| re * sign < -small(im)))
}

/// [`complex_value_evalf`], except that `None` is returned, undecided,
/// when `evalf` leaves an expression of more than `max_nodes` distinct
/// nodes: splitting that into real and imaginary parts is symbolic work
/// that can take minutes (`(x/2)**((-7)**c)` at a complex `c`). A value
/// `evalf` reduces to a number is unaffected.
pub fn complex_value_evalf_bounded(
    c: &crate::expr::Context,
    e: &Expr,
    max_nodes: usize,
) -> Option<Complex64> {
    let v = c
        .evalf(e, 15, &crate::build::evalf::EvalfOptions::default())
        .unwrap_or_else(|_| e.clone());
    if max_nodes != usize::MAX && post_order(std::slice::from_ref(&v)).len() > max_nodes {
        return None;
    }
    let (re, im) = c.as_real_imag(&v, true, None)?;
    let float = |p: &Expr| match p.node() {
        Node::Number(n) => Some(n.to_f64()),
        Node::Special(Special::NaN) => Some(f64::NAN),
        Node::Special(Special::Infinity) => Some(f64::INFINITY),
        Node::Special(Special::NegativeInfinity) => Some(f64::NEG_INFINITY),
        _ => None,
    };
    Some(Complex64::new(float(&re)?, float(&im)?))
}

/// `parts` of the evaluated `original`, for a conversion to primitive numbers.
/// A component without digits is only a bound: a zero that rounding hides, or
/// a value whose side of a cut stayed open. It is replaced by zero where the
/// original is exactly zero on that axis, and stands where the bound cannot
/// matter: beside a known component it is below the last digit of, or because
/// it goes down with the precision. `None` when a component is unknown.
pub fn resolve_evalf_components(original: &Expr, parts: [&Expr; 2]) -> Option<[Expr; 2]> {
    let bound = |part: &Expr| match part.as_number() {
        Some(n @ Number::Float(f)) if f.prec() <= 1 => Some(n.to_f64().abs()),
        _ => None,
    };
    let bounds = parts.map(bound);
    if bounds == [None, None] {
        return Some(parts.map(Clone::clone));
    }
    if original.has_opaque() || crate::build::deferred_error_pending() {
        return None;
    }
    let lost = bounds.map(|b| b.is_some());
    if exactly_zero(original, lost) {
        return Some([0, 1].map(|i| {
            if lost[i] {
                original.context().zero()
            } else {
                parts[i].clone()
            }
        }));
    }
    let own = parts.map(Clone::clone);
    let negligible = |lost: usize| match (bounds[lost], bounds[1 - lost]) {
        (None, _) => true,
        (Some(b), None) => {
            let known = parts[1 - lost]
                .as_number()
                .map_or(0.0, |n| n.to_f64().abs());
            b <= known * f64::EPSILON
        }
        (Some(_), Some(_)) => false,
    };
    if negligible(0) && negligible(1) {
        return Some(own);
    }
    if lost == [true, true]
        && crate::ext::certified_sign::algebraic_zero(original) == Ok(Some(true))
    {
        return Some([0, 1].map(|_| original.context().zero()));
    }
    // Terms that cancel leave as much as the working precision does; the open
    // side of a cut leaves the whole value at any precision.
    const MORE_DIGITS: i64 = 130;
    const AT_LEAST: f64 = 1e-15;
    let options = crate::build::evalf::EvalfOptions {
        maxn: MORE_DIGITS,
        ..Default::default()
    };
    let c = original.context();
    let again = c.evalf(original, 15, &options).ok()?;
    let (re, im) = c.as_real_imag(&again, true, None)?;
    let vanishes = |lost: usize, now: &Expr| match bounds[lost] {
        None => true,
        Some(before) => now.is_zero() || bound(now).is_some_and(|now| now <= before * AT_LEAST),
    };
    (vanishes(0, &re) && vanishes(1, &im)).then_some(own)
}

/// Whether the small exact expression `e` is proved zero on all `axes` (the
/// real and the imaginary one).
fn exactly_zero(e: &Expr, axes: [bool; 2]) -> bool {
    let nodes = post_order(std::slice::from_ref(e));
    if nodes.len() > 64
        || nodes
            .iter()
            .any(|e| matches!(e.as_number(), Some(Number::Float(_))))
    {
        return false;
    }
    let exact = bela_par::work::limited(16_384, || e.context().as_real_imag(e, true, None));
    let Some((exact, _)) = exact else {
        let _ = crate::build::take_pending_error();
        return false;
    };
    exact.is_some_and(|(re, im)| (!axes[0] || re.is_zero()) && (!axes[1] || im.is_zero()))
}

/// Like [`complex_value`], but values that overflow become infinities (as
/// Python's `complex()` of a huge SymPy number gives `inf`).
pub fn complex_value_overflowing(e: &Expr) -> Option<Complex64> {
    value(e, true)
}

fn value(e: &Expr, allow_overflow: bool) -> Option<Complex64> {
    if let Node::Number(n) = e.node() {
        return Some(Complex64::new(n.to_f64(), 0.0));
    }
    let mut memo: ExprMap<Complex64> = ExprMap::default();
    for n in post_order(std::slice::from_ref(e)) {
        let v = node_value(&n, &memo)?;
        let ok = if allow_overflow {
            !(v.re.is_nan() || v.im.is_nan())
        } else {
            v.re.is_finite() && v.im.is_finite()
        };
        if !ok {
            return None;
        }
        memo.insert(n, v);
    }
    memo.get(e).copied()
}

/// `f(x)` in real arithmetic when `x` is real and in `f`'s real domain, so
/// that real results have an imaginary part of exactly zero.
fn real_func(f: Func, x: Complex64) -> Option<f64> {
    if x.im != 0.0 || f.is_special_fn() || f.is_codegen_fn() || f.is_transform() {
        return None;
    }
    let r = x.re;
    let ok = match f {
        Func::Asin | Func::Acos => (-1.0..=1.0).contains(&r),
        Func::Acosh => r >= 1.0,
        Func::Atanh => r > -1.0 && r < 1.0,
        Func::Log => r > 0.0,
        Func::Acoth => r.abs() > 1.0,
        Func::Atan2
        | Func::Mod
        | Func::Re
        | Func::Im
        | Func::Conjugate
        | Func::Adjoint
        | Func::Transpose
        | Func::Arg
        | Func::Sign
        | Func::Abs
        | Func::Heaviside
        | Func::DiracDelta
        | Func::Min
        | Func::Max
        | Func::Piecewise
        | Func::Factorial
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
        | Func::KroneckerSymbol => false,
        _ => true,
    };
    if !ok {
        return None;
    }
    let v = crate::eval::apply(f, &[r]);
    (!v.is_nan()).then_some(v)
}

fn node_value(e: &Expr, memo: &ExprMap<Complex64>) -> Option<Complex64> {
    let arg = |i: usize| memo.get(&e.args()[i]).copied();
    let real = |v: f64| Complex64::new(v, 0.0);
    Some(match e.node() {
        Node::Number(n) => real(n.to_f64()),
        Node::Symbol(_) | Node::Compound(..) | Node::Opaque(..) | Node::Str(_) => return None,
        Node::Apply(h, xs) => {
            let z: Option<Vec<Complex64>> = xs.iter().map(|x| memo.get(x).copied()).collect();
            return h.def()?.value(&z?);
        }
        Node::Special(s) => match s {
            Special::ImaginaryUnit => Complex64::new(0.0, 1.0),
            s => real(s.f64_value()?),
        },
        Node::Add(xs) => {
            let mut acc = Complex64::new(0.0, 0.0);
            for x in xs.iter() {
                acc += memo.get(x).copied()?;
            }
            acc
        }
        Node::Mul(xs) => {
            let mut acc = Complex64::new(1.0, 0.0);
            for x in xs.iter() {
                acc *= memo.get(x).copied()?;
            }
            acc
        }
        Node::Pow(_) => power(arg(0)?, arg(1)?),
        // An unevaluated integral transform has no value.
        Node::Func(f, _) if f.is_transform() => return None,
        Node::Func(f, _) => {
            let x = arg(0)?;
            if let Some(v) = real_func(*f, x) {
                return Some(real(v));
            }
            match f {
                // The functions of `sympy.codegen`: real values only.
                f if f.is_codegen_fn() => {
                    let z: Option<Vec<Complex64>> = (0..e.args().len()).map(arg).collect();
                    let z = z?;
                    if z.iter().any(|v| v.im != 0.0) {
                        return None;
                    }
                    let re: Vec<f64> = z.iter().map(|v| v.re).collect();
                    let v = crate::eval::apply(*f, &re);
                    return v.is_finite().then(|| real(v));
                }
                f if f.is_special_fn() => {
                    let z: Option<Vec<Complex64>> = (0..e.args().len()).map(arg).collect();
                    let v = crate::special::special_value(*f, &z?)?;
                    if !v.re.is_finite() || !v.im.is_finite() {
                        return None;
                    }
                    return Some(v);
                }
                Func::Sin => x.sin(),
                Func::Cos => x.cos(),
                Func::Tan => hyperbolic::tan(x),
                Func::Asin => x.asin(),
                Func::Acos => x.acos(),
                Func::Atan => x.atan(),
                Func::Sinh => x.sinh(),
                Func::Cosh => x.cosh(),
                Func::Tanh => hyperbolic::tanh(x),
                Func::Exp => x.exp(),
                Func::Log => {
                    if x == Complex64::new(0.0, 0.0) {
                        return None;
                    }
                    x.ln()
                }
                Func::Abs => real(x.norm()),
                Func::Asinh => x.asinh(),
                Func::Acosh => x.acosh(),
                Func::Atanh => x.atanh(),
                Func::Cot => hyperbolic::tan(x).inv(),
                Func::Coth => hyperbolic::tanh(x).inv(),
                Func::Acot => {
                    if x == Complex64::new(0.0, 0.0) {
                        real(std::f64::consts::FRAC_PI_2)
                    } else {
                        x.inv().atan()
                    }
                }
                Func::Acoth => x.inv().atanh(),
                Func::Sec => hyperbolic::sec(x),
                Func::Csc => hyperbolic::csc(x),
                Func::Sech => hyperbolic::sech(x),
                Func::Csch => hyperbolic::csch(x),
                Func::Asec => x.inv().acos(),
                Func::Acsc => x.inv().asin(),
                Func::Asech => x.inv().acosh(),
                Func::Acsch => x.inv().asinh(),
                Func::Re => real(x.re),
                Func::Im => real(x.im),
                Func::Conjugate | Func::Adjoint => x.conj(),
                Func::Transpose => x,
                Func::Arg => {
                    if x == Complex64::new(0.0, 0.0) {
                        return None;
                    }
                    real(x.arg())
                }
                Func::Sign => {
                    if x == Complex64::new(0.0, 0.0) {
                        real(0.0)
                    } else {
                        x / x.norm()
                    }
                }
                Func::Atan2 => {
                    let y = x;
                    let x = arg(1)?;
                    if y.im != 0.0 || x.im != 0.0 {
                        return None;
                    }
                    real(y.re.atan2(x.re))
                }
                Func::Piecewise => return None,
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
                    let z: Option<Vec<Complex64>> = (0..e.args().len()).map(arg).collect();
                    let v = crate::special::value(*f, &z?)?;
                    if !v.re.is_finite() || !v.im.is_finite() {
                        return None;
                    }
                    v
                }
                Func::KroneckerDelta => return None,
                Func::Min | Func::Max => {
                    let mut v = vec![];
                    for i in 0..e.args().len() {
                        let a = arg(i)?;
                        if a.im != 0.0 {
                            return None;
                        }
                        v.push(a.re);
                    }
                    real(crate::eval::apply(*f, &v))
                }
                Func::Heaviside | Func::DiracDelta => {
                    if x.im != 0.0 {
                        return None;
                    }
                    let mut v = vec![x.re];
                    if e.args().len() > 1 {
                        let h = arg(1)?;
                        if h.im != 0.0 {
                            return None;
                        }
                        v.push(h.re);
                    }
                    real(crate::eval::apply(*f, &v))
                }
                // Componentwise on complex arguments, as SymPy defines them.
                Func::Floor => Complex64::new(x.re.floor(), x.im.floor()),
                Func::Ceiling => Complex64::new(x.re.ceil(), x.im.ceil()),
                Func::Frac => Complex64::new(x.re - x.re.floor(), x.im - x.im.floor()),
                Func::Mod => {
                    let q = arg(1)?;
                    if x.im != 0.0 || q.im != 0.0 {
                        return None;
                    }
                    real(crate::eval::py_mod(x.re, q.re))
                }
                _ => unreachable!("special functions are handled above"),
            }
        }
    })
}

/// The principal value of `b**e`, exact for real bases and integer exponents.
fn power(b: Complex64, e: Complex64) -> Complex64 {
    if e.im == 0.0 && e.re.fract() == 0.0 && e.re.abs() <= 64.0 {
        return b.powi(e.re.to_i32().expect("small integral exponent"));
    }
    if b.im == 0.0 && e.im == 0.0 && b.re >= 0.0 {
        return Complex64::new(b.re.powf(e.re), 0.0);
    }
    if b == Complex64::new(0.0, 0.0) {
        return if e.re > 0.0 {
            b
        } else {
            Complex64::new(f64::NAN, f64::NAN)
        };
    }
    b.powc(e)
}
