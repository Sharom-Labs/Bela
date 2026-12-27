//! Approximate complex values of expressions without free symbols.
//!
//! SymPy decides facts such as `sin(2).is_positive` by evaluating numeric
//! expressions with `evalf`. This module plays that role with `f64`
//! arithmetic, which is enough to decide signs that aren't close to zero.

use num_complex::Complex64;
use num_traits::ToPrimitive as _;

use crate::expr::{Expr, Func, Node, Special};
use crate::hash::ExprMap;
use crate::number::Number;
use crate::traverse::post_order;

/// The value of `e` as a complex number, or `None` if `e` has free symbols,
/// contains an infinity or NaN, or doesn't evaluate to a finite value.
pub fn complex_value(e: &Expr) -> Option<Complex64> {
    value(e, false)
}

/// `Expr.__complex__` where [`complex_value`] has no value: `self.evalf()`,
/// then `complex(float(re), float(im))` of its real and imaginary parts
/// (`complex(erf(zoo))` is `nan+nanj`). `None` for `TypeError`.
pub fn complex_value_evalf(c: &crate::expr::Context, e: &Expr) -> Option<Complex64> {
    complex_value_evalf_bounded(c, e, usize::MAX)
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
    let [re, im] = resolve_evalf_components(e, [&re, &im])?;
    let float = |p: &Expr| match p.node() {
        Node::Number(n) => Some(n.to_f64()),
        Node::Special(Special::NaN) => Some(f64::NAN),
        Node::Special(Special::Infinity) => Some(f64::INFINITY),
        Node::Special(Special::NegativeInfinity) => Some(f64::NEG_INFINITY),
        _ => None,
    };
    Some(Complex64::new(float(&re)?, float(&im)?))
}

/// A one-bit evalf component is only a bound. Convert it to zero only if
/// the original expression has an exactly zero component on that axis.
pub fn resolve_evalf_components(original: &Expr, parts: [&Expr; 2]) -> Option<[Expr; 2]> {
    let unknown =
        parts.map(|part| matches!(part.as_number(), Some(Number::Float(f)) if f.prec() <= 1));
    if !unknown.contains(&true) {
        return Some(parts.map(Clone::clone));
    }
    if original.has_opaque() || crate::build::deferred_error_pending() {
        return None;
    }
    let nodes = post_order(std::slice::from_ref(original));
    if nodes.len() > 64
        || nodes
            .iter()
            .any(|e| matches!(e.as_number(), Some(Number::Float(_))))
    {
        return None;
    }
    let c = original.context();
    let (exact, used) = bela_par::work::limited(16_384, || c.as_real_imag(original, true, None));
    if used.is_none() {
        let _ = crate::build::take_pending_error();
        return None;
    }
    let (re, im) = exact?;
    unknown
        .iter()
        .zip([&re, &im])
        .all(|(lost, exact)| !lost || exact.is_zero())
        .then(|| {
            [0, 1].map(|i| {
                if unknown[i] {
                    c.zero()
                } else {
                    parts[i].clone()
                }
            })
        })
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
                Func::Tan => x.tan(),
                Func::Asin => x.asin(),
                Func::Acos => x.acos(),
                Func::Atan => x.atan(),
                Func::Sinh => x.sinh(),
                Func::Cosh => x.cosh(),
                Func::Tanh => x.tanh(),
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
                Func::Cot => x.tan().inv(),
                Func::Coth => x.tanh().inv(),
                Func::Acot => {
                    if x == Complex64::new(0.0, 0.0) {
                        real(std::f64::consts::FRAC_PI_2)
                    } else {
                        x.inv().atan()
                    }
                }
                Func::Acoth => x.inv().atanh(),
                Func::Sec => x.cos().inv(),
                Func::Csc => x.sin().inv(),
                Func::Sech => x.cosh().inv(),
                Func::Csch => x.sinh().inv(),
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
