//! Special functions in double precision, for the many values that the check of
//! an antiderivative needs: a value here comes with a bound on its error, and
//! where there is none, `evalf` has to find it.
use num_complex::Complex64;

use crate::expr::{Compound, Expr, Func, Node, Special};

mod elliptic;
mod euler;
mod polylog;
mod repeated;
pub(super) mod root_sum;
mod series;
mod tanh_sinh;

/// A value and a bound on its error.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Value {
    pub(super) z: Complex64,
    pub(super) error: f64,
}

/// The relative error of a sum by the rounding of its terms, which come from
/// powers and roots of rounded numbers.
const ROUNDING: f64 = 2e-14;

/// How much more the rounding of a lower parameter `c` counts where `c + j` is
/// almost 0 for a natural number `j`.
fn beside_a_pole(c: Complex64) -> f64 {
    let j = (-c.re).round().max(0.0);
    (c.norm() + j + 1.0) / (c + j).norm().min(1.0)
}

/// The relative errors that an argument may have, the least that holds.
const ARGUMENT: [f64; 4] = [1e-14, 1e-13, 1e-12, 4e-11];

/// The value of `e` when its error is at most `accepted` next to its size,
/// however small that is.
pub(super) fn within(
    e: &Expr,
    values: &[(Expr, Expr)],
    other: &mut dyn FnMut(&Expr) -> Option<Complex64>,
    accepted: f64,
) -> Option<Complex64> {
    within_with(e, values, &[], other, accepted)
}

/// [`within`] with further symbols whose values have errors: those count too.
pub(super) fn within_with(
    e: &Expr,
    values: &[(Expr, Expr)],
    known: &[(Expr, Complex64, f64)],
    other: &mut dyn FnMut(&Expr) -> Option<Complex64>,
    accepted: f64,
) -> Option<Complex64> {
    use crate::meijer::probe_float::value_and_error;
    let (z, error) = value_and_error(e, values, known, other)?;
    (error <= accepted * z.norm()).then_some(z)
}

fn known(f: Func) -> bool {
    use Func::*;
    matches!(
        f,
        Hyper | Appellf1 | EllipticK | EllipticF | EllipticE | EllipticPi | Polylog | OwensT
    )
}

/// The outermost functions in `e` that [`value`] knows, and sums over roots.
pub(super) fn functions(e: &Expr) -> Vec<Expr> {
    let mut found = vec![];
    let mut rest = vec![e.clone()];
    while let Some(n) = rest.pop() {
        match n.node() {
            Node::Func(f, _) if known(*f) => {
                if !found.contains(&n) {
                    found.push(n);
                }
            }
            Node::Compound(Compound::RootSum, _) => {
                if !found.contains(&n) {
                    found.push(n);
                }
            }
            _ => rest.extend(n.args().iter().cloned()),
        }
    }
    found
}

/// The value of one of the [`functions`] with its symbols at the `values`,
/// `None` where double precision has none.
pub(super) fn value(e: &Expr, values: &[(Expr, Expr)]) -> Option<Value> {
    let Node::Func(f, args) = e.node() else {
        return root_sum::value(e, values);
    };
    let (args, upper): (Vec<Expr>, usize) = if *f == Func::Hyper {
        let (upper, lower, z) = crate::build::hyper_node::hyper_parts(args);
        let count = upper.len();
        let all = upper.iter().chain(lower.iter()).chain([z]);
        (all.cloned().collect(), count)
    } else {
        (args.to_vec(), 0)
    };
    let at = |zs: &[Complex64]| {
        if *f == Func::Hyper {
            hypergeometric(&zs[..upper], &zs[upper..zs.len() - 1], zs[zs.len() - 1])
        } else {
            by_quadrature(*f, zs)
        }
    };
    let near = args.iter().map(|a| argument(a, values));
    let mut near: Vec<Value> = near.collect::<Option<_>>()?;
    if *f == Func::OwensT && turned(&args[1], values) == Some(true) {
        // On a cut, or between the two: not on a side of it by rounding.
        near[1].z.re = 0.0;
    }
    let mut zs: Vec<Complex64> = near.iter().map(|v| v.z).collect();
    let mut found = at(&zs)?;
    // The errors of the arguments, as far as they reach the value.
    for (k, v) in near.iter().enumerate().filter(|(_, v)| v.error > 0.0) {
        zs[k] = moved(v.z);
        let change = (at(&zs)?.z - found.z).norm();
        found.error += change / (zs[k] - v.z).norm() * v.error;
        zs[k] = v.z;
    }
    Some(found)
}

fn hypergeometric(upper: &[Complex64], lower: &[Complex64], z: Complex64) -> Option<Value> {
    (upper.len() <= lower.len() + 1)
        .then(|| series::hyper(upper, lower, z))
        .flatten()
        .or_else(|| match (upper, lower) {
            ([a, b], [c]) => euler::hyper(*a, *b, *c, z),
            _ => repeated::hyper(upper, lower, z)
                .or_else(|| series::near_the_circle(upper, lower, z)),
        })
}

/// A point close to `z`, on the same side of any cut: a real number stays
/// real, and an angle on the edge of `-pi/2..pi/2` stays there.
fn moved(z: Complex64) -> Complex64 {
    const STEP: f64 = 1e-6;
    if z.re.abs() == std::f64::consts::FRAC_PI_2 {
        return Complex64::new(z.re, z.im * (1.0 - STEP));
    }
    z * (1.0 - STEP)
}

/// The value of an argument, with no error where that is only the rounding
/// that [`ROUNDING`] is for. The arcsine of a real number past 1 is on the cut
/// and not on one side or the other: it has the value from below. Any other
/// function has a value on a cut only for arguments that are real by form.
fn argument(e: &Expr, values: &[(Expr, Expr)]) -> Option<Value> {
    let number = |e: &Expr| {
        use crate::meijer::probe_float::value_and_error;
        let (mut z, error) = value_and_error(e, values, &[], &mut |_| None)?;
        let accepted = |bound: &f64| error <= bound * z.norm();
        let accepted = ARGUMENT.into_iter().find(accepted)?;
        if z.im == 0.0 && !real(e, values) {
            // The parts of the terms cancel here, but rounding decides
            // the sign: this keeps the value off a cut.
            z.im = f64::EPSILON / 16.0 * z.re;
        }
        let error = if accepted > ARGUMENT[0] {
            accepted * z.norm()
        } else {
            0.0
        };
        Some(Value { z, error })
    };
    number(e).or_else(|| match e.node() {
        Node::Func(Func::Asin, args) if real(&args[0], values) => {
            let v = number(&args[0])?;
            let (s, z) = (v.z.re, Complex64::from(v.z.re).asin());
            // The derivative is `1/sqrt(1 - s**2)`.
            (s.abs() > 1.0 + 1e-9).then(|| Value {
                z,
                error: v.error / (s * s - 1.0).sqrt(),
            })
        }
        // Past `I` and `-I` on the cut: from the right and from the left.
        Node::Func(Func::Atan, args) if turned(&args[0], values) == Some(true) => {
            let v = number(&args[0])?;
            let y = v.z.im;
            (y.abs() > 1.0 + 1e-9).then(|| Value {
                z: Complex64::new(std::f64::consts::FRAC_PI_2.copysign(y), (1.0 / y).atanh()),
                error: v.error / (y * y - 1.0),
            })
        }
        Node::Mul(factors) => {
            let one = Value {
                z: 1.0.into(),
                error: 0.0,
            };
            factors.iter().try_fold(one, |v, e| {
                let w = argument(e, values)?;
                let error = v.error * w.z.norm() + w.error * v.z.norm() + v.error * w.error;
                Some(Value {
                    z: v.z * w.z,
                    error,
                })
            })
        }
        _ => None,
    })
}

/// Whether `e` is real by its form, however it is rounded.
fn real(e: &Expr, values: &[(Expr, Expr)]) -> bool {
    turned(e, values) == Some(false)
}

/// Whether `e` is a multiple of `I` by a real number by its form, however it is
/// rounded, or real; `None` where it doesn't tell.
fn turned(e: &Expr, values: &[(Expr, Expr)]) -> Option<bool> {
    let number = |e: &Expr| within(e, values, &mut |_| None, ARGUMENT[3]);
    match e.node() {
        Node::Number(_) | Node::Special(Special::Pi | Special::E) => Some(false),
        Node::Special(Special::ImaginaryUnit) => Some(true),
        Node::Symbol(_) => values
            .iter()
            .any(|(s, v)| s == e && real(v, &[]))
            .then_some(false),
        Node::Add(terms) => {
            let first = turned(terms.first()?, values)?;
            let all = terms.iter().all(|t| turned(t, values) == Some(first));
            all.then_some(first)
        }
        Node::Mul(factors) => factors
            .iter()
            .try_fold(false, |turn, e| Some(turn != turned(e, values)?)),
        Node::Pow([base, exponent]) => {
            let turn = turned(base, values)?;
            if let Some(n) = exponent.as_number().and_then(|n| n.as_integer()) {
                return Some(turn && !n.is_even());
            }
            if turn || !real(exponent, values) {
                return None;
            }
            let base = number(base)?.re;
            if base > 1e-9 {
                return Some(false);
            }
            let halves = exponent.as_number()?.to_f64() * 2.0;
            (base < -1e-9 && halves.fract() == 0.0).then_some(true)
        }
        Node::Func(f, args) => {
            use Func::*;
            let everywhere = matches!(
                f,
                Sin | Cos | Tan | Cot | Sec | Csc | Sinh | Cosh | Tanh | Coth | Exp | Atan | Asinh
            );
            let [u] = &args[..] else {
                return None;
            };
            let positive = || number(u).is_some_and(|z| z.re > 1e-9);
            (real(u, values) && (everywhere || *f == Log && positive())).then_some(false)
        }
        _ => None,
    }
}

/// Whether the function has a value there, as it does for finite arguments
/// away from the points where it may be infinite or undefined.
pub(super) fn exists(e: &Expr, values: &[(Expr, Expr)]) -> bool {
    let number = |e: &Expr| within(e, values, &mut |_| None, ARGUMENT[3]);
    let one = Complex64::from(1.0);
    let away = |z: Complex64, from: Complex64| (z - from).norm() > 1e-6;
    let pole = |c: Complex64| c.re < 0.5 && !away(c, c.re.round().into());
    let Node::Func(f, args) = e.node() else {
        return false;
    };
    if *f == Func::Hyper {
        let (upper, lower, z) = crate::build::hyper_node::hyper_parts(args);
        let upper = upper.iter().all(|a| number(a).is_some());
        return upper
            && lower.iter().all(|b| number(b).is_some_and(|b| !pole(b)))
            && number(z).is_some_and(|z| away(z, one));
    }
    let Some(args) = args.iter().map(number).collect::<Option<Vec<_>>>() else {
        return false;
    };
    match (f, &args[..]) {
        (Func::Appellf1, &[_, _, _, c, x, y]) => {
            !pole(c) && away(x, one) && away(y, one) && away(x, y)
        }
        (Func::EllipticK | Func::EllipticE, &[m]) => away(m, one),
        (Func::Polylog, &[_, z]) => away(z, one),
        (Func::OwensT, &[_, a]) => away(a * a, -one),
        (Func::EllipticPi, &[n, m]) => away(n, one) && away(m, one),
        (Func::EllipticF | Func::EllipticE | Func::EllipticPi, &[.., phi, m]) => {
            let square = phi.sin() * phi.sin();
            away(m * square, one) && (args.len() < 3 || away(args[0] * square, one))
        }
        _ => false,
    }
}

/// Whether an argument of the function may lie on one of its cuts, where the
/// formula for its derivative can have the other sign than the change of its
/// values. Yes, where an argument has no value. The logarithms in a sum over
/// roots have the same derivative on both sides.
pub(super) fn on_a_cut(e: &Expr, values: &[(Expr, Expr)]) -> bool {
    let number = |e: &Expr| within(e, values, &mut |_| None, ARGUMENT[3]);
    let one = Complex64::from(1.0);
    // Of a root or a logarithm of `z`.
    let negative = |z: Complex64| z.re < 0.0 && z.im.abs() <= 1e-9 * z.norm();
    let Node::Func(f, args) = e.node() else {
        return false;
    };
    let args: Vec<Expr> = if *f == Func::Hyper {
        vec![crate::build::hyper_node::hyper_parts(args).2.clone()]
    } else {
        args.to_vec()
    };
    let Some(args) = args.iter().map(number).collect::<Option<Vec<_>>>() else {
        return true;
    };
    match (f, &args[..]) {
        (Func::Hyper, &[z]) | (Func::Polylog, &[_, z]) => negative(one - z),
        (Func::Appellf1, &[.., x, y]) => negative(one - x) || negative(one - y),
        (Func::OwensT, &[_, a]) => negative(one + a * a),
        (Func::EllipticK | Func::EllipticE, &[m]) => negative(one - m),
        (Func::EllipticPi, &[n, m]) => negative(one - n) || negative(one - m),
        (Func::EllipticF | Func::EllipticE | Func::EllipticPi, &[.., phi, m]) => {
            let square = phi.sin() * phi.sin();
            negative(one - square)
                || negative(one - m * square)
                || args.len() == 3 && negative(one - args[0] * square)
        }
        _ => true,
    }
}

/// Owen's T function by its multiprecision evaluation.
fn owens_t(h: Complex64, a: Complex64) -> Option<Value> {
    use bela_mp::mpf::{Mpf, Rnd, from_float, to_float};
    use bela_mp::special::Num;
    let exact = |x: f64| from_float(x, 53, Rnd::Nearest);
    let number = |z: Complex64| {
        if z.im == 0.0 {
            Num::R(exact(z.re))
        } else {
            Num::C((exact(z.re), exact(z.im)))
        }
    };
    let double = |x: &Mpf| to_float(x, Rnd::Nearest);
    let z = match bela_mp::special::owens_t_quickly(&number(h), &number(a), 53).ok()? {
        Num::R(x) => double(&x).into(),
        Num::C((re, im)) => Complex64::new(double(&re), double(&im)),
    };
    // It is 0 for a = 0 only, and else too small for a double.
    (z.is_finite() && z != Complex64::from(0.0)).then(|| Value {
        z,
        error: 2.0 * f64::EPSILON * z.norm() + ARGUMENT[0] * owens_t_changes(h, a),
    })
}

/// A bound on `|h*dT/dh| + |a*dT/da|` for `T(h, a)`: how much its value changes
/// next to the relative changes of its arguments.
fn owens_t_changes(h: Complex64, a: Complex64) -> f64 {
    use std::f64::consts::PI;
    let (square, one) = (h * h, Complex64::from(1.0));
    let near = (-square / 2.0).exp().norm();
    let far = (-square * (one + a * a) / 2.0).exp().norm();
    // `dT/dh` is `-exp(-h**2/2)*erf(w)/sqrt(8*pi)` with `w = a*h/sqrt(2)`, and
    // `|erf(w)|` is at most `2*|w|/sqrt(pi)` times the larger of 1 and
    // `|exp(-w**2)|`, and at most 2 where the real part of `w**2` isn't negative.
    let mut along_h = (a * square).norm() * near.max(far) / (2.0 * PI);
    if (a * a * square).re >= 0.0 {
        along_h = along_h.min(h.norm() * near / (2.0 * PI).sqrt());
    }
    let along_a = a.norm() * far / (2.0 * PI * (one + a * a).norm());
    let both = along_h + along_a;
    if both.is_nan() { f64::INFINITY } else { both }
}

/// The functions other than `hyper`.
fn by_quadrature(f: Func, args: &[Complex64]) -> Option<Value> {
    let half_turn = Complex64::from(std::f64::consts::FRAC_PI_2);
    match (f, args) {
        (Func::Appellf1, &[a, b1, b2, c, x, y]) => {
            series::appell(a, b1, b2, c, x, y).or_else(|| euler::appell(a, b1, b2, c, x, y))
        }
        (Func::EllipticK, &[m]) => elliptic::first(half_turn, m),
        (Func::EllipticF, &[phi, m]) => elliptic::first(phi, m),
        (Func::EllipticE, &[m]) => elliptic::second(half_turn, m),
        (Func::EllipticE, &[phi, m]) => elliptic::second(phi, m),
        (Func::EllipticPi, &[n, m]) => elliptic::third(n, half_turn, m),
        (Func::EllipticPi, &[n, phi, m]) => elliptic::third(n, phi, m),
        (Func::Polylog, &[s, z]) => polylog::value(s, z),
        (Func::OwensT, &[h, a]) => owens_t(h, a),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// About 2,300 values from mpmath: parameters of both signs, close to
    /// integers, and complex; arguments inside the disk of the series, close
    /// to 1, and past it beside and on the cut. The error is never more than its
    /// bound, which is small for most of them.
    #[test]
    fn the_values_agree_with_mpmath() {
        let (mut wrong, mut counts) = (vec![], std::collections::BTreeMap::new());
        for line in include_str!("../../../tests/data/special_values.txt").lines() {
            let (name, rest) = line.split_once(' ').unwrap();
            let rest: Vec<f64> = rest.split(' ').map(|n| n.parse().unwrap()).collect();
            let mut z: Vec<_> = rest.chunks(2).map(|z| Complex64::new(z[0], z[1])).collect();
            let wanted = z.pop().unwrap();
            let value = match name {
                "2F1" => euler::hyper(z[0], z[1], z[2], z[3]),
                "3F2" => repeated::hyper(&z[..3], &z[3..5], z[5]),
                "4F3" => repeated::hyper(&z[..4], &z[4..7], z[7]),
                "F1" => euler::appell(z[0], z[1], z[2], z[3], z[4], z[5]),
                "EF" => by_quadrature(Func::EllipticF, &z),
                "EE" => by_quadrature(Func::EllipticE, &z),
                "EP" => by_quadrature(Func::EllipticPi, &z),
                "ES" => by_quadrature(Func::EllipticF, &[z[0].asin(), z[1]]),
                "EN" => by_quadrature(Func::EllipticPi, &[z[0], z[1].asin(), z[2]]),
                "LI" => by_quadrature(Func::Polylog, &z),
                _ => panic!("{line}"),
            };
            let count = counts.entry(name).or_insert([0, 0]);
            count[1] += 1;
            if let Some(value) = value {
                count[0] += usize::from(value.error <= 1e-9 * wanted.norm());
                if (value.z - wanted).norm() > value.error + f64::EPSILON * wanted.norm() {
                    wrong.push(format!("{line}: {value:?}"));
                }
            }
        }
        println!("values found: {counts:?}");
        assert!(wrong.is_empty(), "{} wrong: {wrong:#?}", wrong.len());
        assert!(counts.values().all(|[found, all]| 2 * found > *all));
    }

    #[test]
    fn arguments_on_a_cut_are_found() {
        let c = crate::expr::Context::new();
        crate::test_support::install_subsystems();
        let on = |s: &str| on_a_cut(&bela_parsing::sympy::parse_expr(&c, s).unwrap(), &[]);
        for s in [
            "polylog(2, 3)",
            "hyper((1/3, 1/2), (3/4,), 5/2)",
            "appellf1(1, 1/2, 1/3, 2, -1, 4)",
            "elliptic_f(asin(2), 1/3)",
            "elliptic_e(1, 5)",
            "elliptic_pi(6, 1, 1/2)",
        ] {
            assert!(on(s), "{s}");
        }
        for s in [
            "polylog(2, -3)",
            "polylog(2, 3 + I/5)",
            "hyper((1/3, 1/2), (3/4,), -5/2)",
            "appellf1(1, 1/2, 1/3, 2, -1, -4)",
            "elliptic_f(2, 1/3)",
            "elliptic_e(1/5, 5)",
            "elliptic_pi(-6, 1, 1/2)",
        ] {
            assert!(!on(s), "{s}");
        }
    }

    fn found(s: &str, re: f64, im: f64) {
        let c = crate::expr::Context::new();
        crate::test_support::install_subsystems();
        let e = bela_parsing::sympy::parse_expr(&c, s).unwrap();
        let v = value(&e, &[]).unwrap_or_else(|| panic!("no value of {s}"));
        let wanted = Complex64::new(re, im);
        assert!((v.z - wanted).norm() < 1e-11, "{s}: {v:?}");
    }

    /// The values are from mpmath. The first two have a singularity close to the
    /// line on either side of it.
    #[test]
    fn singularities_beside_the_line_take_another_way() {
        let y = "9998/10000 - 99*I/10000";
        let f = format!("appellf1(1/2, 8/5, 2/5, 3/2, 2277/1000 - 226*I/10000, {y})");
        found(&f, -0.300_718_235_374_376_02, -0.587_969_984_146_019_4);
        let f = "appellf1(3/2, 8/5, 2/5, 5/2, 2277/1000 + 226*I/10000, -31/10)";
        found(f, -0.853_990_482_253_461_1, 0.247_408_752_344_748_6);
        let f = "appellf1(33/10, 1, -103/50, 43/10, 31/10 - I/100, 36/100 + 42*I/100)";
        found(f, -0.451_935_566_338_860_04, 0.183_629_788_469_992_34);
    }

    /// A pole beside the line, on one side of it or on the other, and a branch
    /// point farther from it on either side.
    #[test]
    fn a_way_between_singularities_on_both_sides() {
        for (phi, re, im) in [
            (
                "1009/1000 + 19*I/25",
                4.263_144_898_385_092,
                -0.347_825_027_762_863_7,
            ),
            (
                "503/500 + 19*I/25",
                2.930_608_993_812_734_7,
                3.078_847_588_428_367_3,
            ),
            (
                "132/125 + 223*I/250",
                2.907_579_727_130_127,
                -0.896_276_543_858_004_3,
            ),
        ] {
            found(
                &format!("elliptic_pi(14/27 - I/2, {phi}, 1/27 - I)"),
                re,
                im,
            );
        }
    }

    /// For an imaginary number past `I`, the arctangent is on its cut.
    #[test]
    fn amplitudes_on_the_cut_of_the_arctangent() {
        let (re, im) = (3.263_813_592_156_876, 1.062_272_167_962_961_5);
        found("elliptic_f(2*atan(2*I), 1/7)", re, im);
        let (re, im) = (3.026_193_304_375_826, 1.137_410_344_211_744_2);
        found("elliptic_e(2*atan(2*I), 1/7)", re, im);
        let (re, im) = (1.631_906_796_078_438, 0.598_734_599_385_295_2);
        found("elliptic_f(atan(2*I), 1/7)", re, im);
        let (re, im) = (4.012_941_719_241_356, 0.928_584_403_331_376_5);
        found("elliptic_pi(1/3, 2*atan(sqrt(-4)), 1/7)", re, im);
    }

    #[test]
    fn real_and_imaginary_forms() {
        let c = crate::expr::Context::new();
        crate::test_support::install_subsystems();
        let turn = |s: &str| turned(&bela_parsing::sympy::parse_expr(&c, s).unwrap(), &[]);
        for s in [
            "tan(3)*atan(5)",
            "sqrt(-2)*sqrt(-3)",
            "(3*I)**2",
            "log(5)*sqrt(7)",
            "exp(-pi)",
        ] {
            assert_eq!(turn(s), Some(false), "{s}");
        }
        for s in [
            "sqrt(-tan(1))",
            "I*sin(4)",
            "(2*I)**3",
            "(-5)**(3/2)",
            "I + sqrt(-2)",
        ] {
            assert_eq!(turn(s), Some(true), "{s}");
        }
        for s in ["1 + I", "(-2)**(1/3)", "log(-2)", "asin(3)"] {
            assert_eq!(turn(s), None, "{s}");
        }
    }

    /// The bound of a value holds for arguments with a rounding error, also for
    /// large ones, where that counts much more than the rounding of the value.
    #[test]
    fn owens_t_counts_the_rounding_of_its_arguments() {
        let parts = [-7.5, -1.25, -0.3, 0.0, 0.6, 2.5, 6.0];
        let all = || {
            let pairs = parts.iter().flat_map(|re| parts.map(|im| (*re, im)));
            pairs.map(|(re, im)| Complex64::new(re, im))
        };
        let mut values = 0;
        for (h, a) in all().flat_map(|h| all().map(move |a| (h, a))) {
            let Some(there) = owens_t(h, a) else {
                continue;
            };
            values += 1;
            // A turn would leave the cut, where the value jumps.
            let cut = a.re == 0.0 && a.im.abs() > 1.0;
            for turn in [Complex64::from(1.0), Complex64::i()] {
                let moved = |z: Complex64| z * (1.0 + 1e-6 * turn);
                for (h, a) in [
                    (moved(h), a),
                    (h, if cut { a * (1.0 + 1e-6) } else { moved(a) }),
                ] {
                    let Some(near) = owens_t(h, a) else {
                        continue;
                    };
                    let change = (near.z - there.z).norm() * ARGUMENT[0] / 1e-6;
                    assert!(
                        change <= 1.01 * there.error + 1e-24 * there.z.norm(),
                        "{h} {a}: {change} {}",
                        there.error
                    );
                }
            }
        }
        assert!(values > 1_500, "{values}");
    }
}
