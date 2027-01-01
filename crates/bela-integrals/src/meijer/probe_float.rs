//! Probe values in `f64` with a bound on their error.
//!
//! A branch probe needs a value to about ten digits, and nearly every one is
//! that accurate in double precision. Each operation here carries a bound on
//! the distance to the exact value of the principal branch; a value whose
//! side of a branch cut the bound leaves open and a value too close to a pole
//! have no answer, and `evalf` decides. A function without a rule, such as
//! `gamma(a)`, is evaluated by itself and the rest around it here.
use crate::expr::{Expr, Func, Node, Special};
use num_complex::Complex64;
use std::f64::consts::{FRAC_PI_2, PI};

/// Rounding of one operation relative to its result: more than the few units
/// in the last place that the functions used lose.
const ROUND: f64 = 8.0 * f64::EPSILON;
/// Relative errors stay below `SMALL`, so that an error passes through a
/// reciprocal, a logarithm or an exponential to first order times `BEYOND`:
/// `1/(1 - r)` and `(e**r - 1)/r` are less than that.
const SMALL: f64 = 1e-3;
const BEYOND: f64 = 1.0 + 2.0 * SMALL;
/// Values outside `1/LARGE..LARGE` are left to `evalf`: no operation here
/// overflows or loses digits to underflow.
const LARGE: f64 = 1e100;
/// The largest error of a value that is used, relative where it is above 1:
/// a probe tells values apart that differ by 1e-10.
const ACCEPTED: f64 = 4e-11;
/// The largest exponent raised to by multiplication.
const MAX_POWER: i64 = 1024;

/// A number within `err` of the exact value; `real` when that is known to be
/// real, and then the imaginary part is zero.
#[derive(Clone, Copy, Debug)]
struct Near {
    z: Complex64,
    err: f64,
    real: bool,
}

const I: Near = Near {
    z: Complex64 { re: 0.0, im: 1.0 },
    err: 0.0,
    real: false,
};

impl Near {
    /// `z` computed by one operation from values contributing `err`.
    fn new(z: Complex64, err: f64, real: bool) -> Option<Near> {
        let size = z.norm();
        let kept = size == 0.0 || (1.0 / LARGE..LARGE).contains(&size);
        (kept && err.is_finite()).then(|| Near {
            z: if real { Complex64::new(z.re, 0.0) } else { z },
            err: err + ROUND * size,
            real,
        })
    }
    fn real(v: f64) -> Option<Near> {
        Near::new(Complex64::new(v, 0.0), 0.0, true)
    }
    fn int(v: i32) -> Near {
        Near {
            z: Complex64::new(f64::from(v), 0.0),
            err: 0.0,
            real: true,
        }
    }
    /// The number, if its error is within the bound.
    fn accepted(self, bound: f64) -> Option<Complex64> {
        (self.err <= bound * self.z.norm().max(1.0)).then_some(self.z)
    }
    fn neg(self) -> Near {
        Near { z: -self.z, ..self }
    }
    fn add(self, o: Near) -> Option<Near> {
        let rounding = ROUND * (self.z.norm() + o.z.norm());
        Near::new(
            self.z + o.z,
            self.err + o.err + rounding,
            self.real && o.real,
        )
    }
    fn sub(self, o: Near) -> Option<Near> {
        self.add(o.neg())
    }
    fn mul(self, o: Near) -> Option<Near> {
        let err = self.z.norm() * o.err + o.z.norm() * self.err + self.err * o.err;
        Near::new(self.z * o.z, err, self.real && o.real)
    }
    /// The error relative to the value; `None` near zero.
    fn relative(self) -> Option<f64> {
        let r = self.err / self.z.norm();
        (r < SMALL).then_some(BEYOND * r)
    }
    fn inv(self) -> Option<Near> {
        let r = self.relative()?;
        let z = self.z.inv();
        Near::new(z, r * z.norm(), self.real)
    }
    fn div(self, o: Near) -> Option<Near> {
        self.mul(o.inv()?)
    }
    /// The principal logarithm.
    fn ln(self) -> Option<Near> {
        let r = self.relative()?;
        let size = self.z.norm().ln();
        let (angle, real) = if self.real {
            (if self.z.re > 0.0 { 0.0 } else { PI }, self.z.re > 0.0)
        } else if self.z.re <= self.err && self.z.im.abs() <= self.err {
            // On the cut, or on one side of it or the other.
            return None;
        } else {
            (self.z.arg(), false)
        };
        Near::new(Complex64::new(size, angle), r + ROUND, real)
    }
    fn exp(self) -> Option<Near> {
        if self.err > SMALL || self.z.re.abs() > 230.0 {
            return None;
        }
        // The angle's reduction by multiples of pi is exact.
        let z = self.z.exp();
        Near::new(z, BEYOND * self.err * z.norm(), self.real)
    }
    fn powi(self, n: i64) -> Option<Near> {
        if n < 0 {
            return self.powi(-n)?.inv();
        }
        let (mut out, mut square, mut n) = (Near::int(1), self, n);
        while n > 0 {
            if n & 1 == 1 {
                out = out.mul(square)?;
            }
            n >>= 1;
            if n > 0 {
                square = square.mul(square)?;
            }
        }
        Some(out)
    }
    /// The principal power.
    fn pow(self, k: Near) -> Option<Near> {
        k.mul(self.ln()?)?.exp()
    }
    fn sqrt(self) -> Option<Near> {
        if self.z.norm() == 0.0 && self.err == 0.0 {
            return Some(self);
        }
        self.pow(Near::real(0.5)?)
    }
    /// `(e**z + sign*e**-z)/2`.
    fn hyperbolic(self, sign: i32) -> Option<Near> {
        let (a, b) = (self.exp()?, self.neg().exp()?);
        a.add(b.mul(Near::int(sign))?)?.mul(Near::real(0.5)?)
    }
    fn sinh(self) -> Option<Near> {
        self.hyperbolic(-1)
    }
    fn cosh(self) -> Option<Near> {
        self.hyperbolic(1)
    }
    fn times_i(self) -> Near {
        Near {
            z: Complex64::new(-self.z.im, self.z.re),
            real: false,
            ..self
        }
    }
    /// The real part of a value known to be real.
    fn known_real(self, real: bool) -> Near {
        if real {
            Near {
                z: Complex64::new(self.z.re, 0.0),
                real,
                ..self
            }
        } else {
            self
        }
    }
    fn sin(self) -> Option<Near> {
        let v = self.times_i().sinh()?.times_i().neg();
        Some(v.known_real(self.real))
    }
    fn cos(self) -> Option<Near> {
        Some(self.times_i().cosh()?.known_real(self.real))
    }
    // The inverse functions by their defining logarithms, whose only cuts
    // are those of the principal branches.
    fn asinh(self) -> Option<Near> {
        if self.z.re < 0.0 {
            // Odd, and `z + sqrt(z**2 + 1)` cancels to the left.
            return Some(self.neg().asinh()?.neg());
        }
        let root = self.mul(self)?.add(Near::int(1))?.sqrt()?;
        self.add(root)?.ln()
    }
    fn acosh(self) -> Option<Near> {
        let above = self.add(Near::int(1))?.sqrt()?;
        let below = self.sub(Near::int(1))?.sqrt()?;
        self.add(above.mul(below)?)?.ln()
    }
    fn atanh(self) -> Option<Near> {
        let one = Near::int(1);
        let above = one.add(self)?.ln()?;
        above.sub(one.sub(self)?.ln()?)?.mul(Near::real(0.5)?)
    }
    fn asin(self) -> Option<Near> {
        Some(self.times_i().asinh()?.times_i().neg())
    }
    fn acos(self) -> Option<Near> {
        Near::real(FRAC_PI_2)?.sub(self.asin()?)
    }
    fn atan(self) -> Option<Near> {
        let v = self.times_i().atanh()?.times_i().neg();
        Some(v.known_real(self.real))
    }
}

fn function(f: Func, x: Near) -> Option<Near> {
    match f {
        Func::Exp => x.exp(),
        Func::Log => x.ln(),
        Func::Sin => x.sin(),
        Func::Cos => x.cos(),
        Func::Tan => x.sin()?.div(x.cos()?),
        Func::Cot => x.cos()?.div(x.sin()?),
        Func::Sec => x.cos()?.inv(),
        Func::Csc => x.sin()?.inv(),
        Func::Sinh => x.sinh(),
        Func::Cosh => x.cosh(),
        Func::Tanh => x.sinh()?.div(x.cosh()?),
        Func::Coth => x.cosh()?.div(x.sinh()?),
        Func::Sech => x.cosh()?.inv(),
        Func::Csch => x.sinh()?.inv(),
        Func::Asin => x.asin(),
        Func::Acos => x.acos(),
        Func::Atan => x.atan(),
        Func::Asinh => x.asinh(),
        Func::Acosh => x.acosh(),
        Func::Atanh => x.atanh(),
        Func::Acot => x.inv()?.atan(),
        Func::Asec => x.inv()?.acos(),
        Func::Acsc => x.inv()?.asin(),
        Func::Acoth => x.inv()?.atanh(),
        Func::Asech => x.inv()?.acosh(),
        Func::Acsch => x.inv()?.asinh(),
        Func::Abs => Near::new(Complex64::new(x.z.norm(), 0.0), x.err, true),
        _ => None,
    }
}

fn node_value(
    e: &Expr,
    values: &[(Expr, Near)],
    at: impl Fn(usize) -> Option<Near>,
    other: &mut dyn FnMut(&Expr) -> Option<Complex64>,
) -> Option<Near> {
    match e.node() {
        Node::Number(n) => Near::real(n.to_f64()),
        Node::Special(Special::ImaginaryUnit) => Some(I),
        Node::Special(s) => Near::real(s.f64_value()?),
        Node::Symbol(_) => values.iter().find(|(s, _)| s == e).map(|(_, v)| *v),
        Node::Add(xs) => (0..xs.len()).try_fold(Near::int(0), |sum, i| sum.add(at(i)?)),
        Node::Mul(xs) => (0..xs.len()).try_fold(Near::int(1), |product, i| product.mul(at(i)?)),
        Node::Pow([_, k]) => match k.as_number().and_then(|k| k.as_integer()) {
            Some(n) => at(0)?.powi(n.to_i64().filter(|n| n.abs() <= MAX_POWER)?),
            None => at(0)?.pow(at(1)?),
        },
        Node::Func(f, _) if by_itself(*f) => {
            let z = other(e)?;
            // `other` is right to 15 digits.
            Near::new(z, 1e-14 * z.norm(), false)
        }
        Node::Func(f, args) if args.len() == 1 => function(*f, at(0)?),
        _ => None,
    }
}

/// The functions evaluated by `evalf` on their own.
fn by_itself(f: Func) -> bool {
    matches!(
        f,
        Func::Gamma
            | Func::Lowergamma
            | Func::Uppergamma
            | Func::Polylog
            | Func::Erf
            | Func::Erfc
            | Func::Erfi
            | Func::Ei
            | Func::Expint
            | Func::Besselj
            | Func::Bessely
            | Func::Besseli
            | Func::Besselk
    )
}

fn evaluate(
    e: &Expr,
    values: &[(Expr, Near)],
    other: &mut dyn FnMut(&Expr) -> Option<Complex64>,
) -> Option<Near> {
    let mut known = crate::hash::ExprMap::default();
    for n in crate::traverse::post_order(std::slice::from_ref(e)) {
        let v = node_value(&n, values, |i| known.get(&n.args()[i]).copied(), other)?;
        known.insert(n, v);
    }
    known.get(e).copied()
}

/// The value of `e` with the symbols of `values` at the numbers given for
/// them, when double precision shows it to [`ACCEPTED`]. `other` gives the
/// value there, right to 15 digits, of a function that has no rule here.
pub(crate) fn value_at(
    e: &Expr,
    values: &[(Expr, Expr)],
    other: &mut dyn FnMut(&Expr) -> Option<Complex64>,
) -> Option<Complex64> {
    value_within(e, values, other, ACCEPTED)
}

/// [`value_at`] with another bound on the error.
pub(crate) fn value_within(
    e: &Expr,
    values: &[(Expr, Expr)],
    other: &mut dyn FnMut(&Expr) -> Option<Complex64>,
    accepted: f64,
) -> Option<Complex64> {
    let values = values
        .iter()
        .map(|(s, p)| Some((s.clone(), evaluate(p, &[], &mut |_| None)?)))
        .collect::<Option<Vec<_>>>()?;
    evaluate(e, &values, other)?.accepted(accepted)
}

/// The value with the bound on its error, whatever that is. The `known` symbols
/// have values with errors of their own.
pub(crate) fn value_and_error(
    e: &Expr,
    values: &[(Expr, Expr)],
    known: &[(Expr, Complex64, f64)],
    other: &mut dyn FnMut(&Expr) -> Option<Complex64>,
) -> Option<(Complex64, f64)> {
    let mut all = Vec::with_capacity(values.len() + known.len());
    for (s, p) in values {
        all.push((s.clone(), evaluate(p, &[], &mut |_| None)?));
    }
    for (s, z, err) in known {
        let near = Near::new(*z, *err, z.im == 0.0)?;
        all.push((s.clone(), near));
    }
    let Near { z, err, .. } = evaluate(e, &all, other)?;
    Some((z, err))
}

/// [`value_at`] for one expression at many values of one symbol: what doesn't
/// contain it is evaluated only once.
pub(crate) struct Along {
    /// The nodes that contain the symbol, with the places of their arguments.
    moving: Vec<(usize, Expr, Vec<usize>)>,
    /// The values of all nodes, the last one that of the expression.
    values: Vec<Near>,
    symbol: Option<usize>,
}

impl Along {
    /// `None` where a part without the symbol `x` has no value.
    pub(crate) fn new(e: &Expr, x: &Expr, fixed: &[(Expr, Expr)]) -> Option<Along> {
        let fixed = fixed
            .iter()
            .map(|(s, p)| Some((s.clone(), evaluate(p, &[], &mut |_| None)?)))
            .collect::<Option<Vec<_>>>()?;
        let mut along = Along {
            moving: vec![],
            values: vec![],
            symbol: None,
        };
        let mut moves: Vec<bool> = vec![];
        let mut places = crate::hash::ExprMap::default();
        for (place, n) in crate::traverse::post_order(std::slice::from_ref(e))
            .into_iter()
            .enumerate()
        {
            let args: Vec<usize> = n.args().iter().map(|a| places[a]).collect();
            let is_symbol = n == *x;
            moves.push(is_symbol || args.iter().any(|a| moves[*a]));
            let value = if is_symbol {
                along.symbol = Some(place);
                Near::int(0)
            } else if moves[place] {
                along.moving.push((place, n.clone(), args));
                Near::int(0)
            } else {
                node_value(&n, &fixed, |i| Some(along.values[args[i]]), &mut |_| None)?
            };
            along.values.push(value);
            places.insert(n, place);
        }
        Some(along)
    }

    pub(crate) fn at(&mut self, u: f64) -> Option<Complex64> {
        if let Some(place) = self.symbol {
            self.values[place] = Near::real(u)?;
        }
        for (place, n, args) in &self.moving {
            let value = node_value(n, &[], |i| Some(self.values[args[i]]), &mut |_| None)?;
            self.values[*place] = value;
        }
        self.values.last()?.accepted(ACCEPTED)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Context;
    #[allow(unused_imports)]
    use crate::prelude::*;

    /// Points around the cuts, poles and zeros of the functions, and on them.
    fn points(c: &Context) -> Vec<Expr> {
        let mut out = vec![];
        for re in [-23, -10, -7, -1, 0, 1, 4, 10, 31] {
            for im in [-17, -10, -1, 0, 1, 10, 12] {
                let part = |n: i64| c.rat(n.into(), 10.into());
                let im = c.mul_(vec![part(im), c.imaginary_unit()]);
                out.push(c.add_(vec![part(re), im]));
            }
        }
        out
    }

    #[test]
    fn along_a_line_the_values_are_the_same() {
        crate::test_support::install_subsystems();
        let c = Context::new();
        let (x, a) = (c.symbol("x"), c.symbol("a"));
        let e = c.add_(vec![
            c.func_(Func::Log, vec![c.mul_(vec![a.clone(), x.clone()])]),
            c.func_(Func::Sin, vec![a.clone()]),
            c.pow_(
                &c.add_(vec![x.clone(), a.clone()]),
                &c.rat(1.into(), 2.into()),
            ),
        ]);
        let fixed = [(a, c.rat(7.into(), 3.into()))];
        for e in [e, x.clone(), c.pi()] {
            let mut along = Along::new(&e, &x, &fixed).expect("the parts have values");
            for u in [-2.5, -0.5, 0.0, 0.25, 3.0] {
                let mut values = fixed.to_vec();
                let number = crate::number::Number::float(u).expect("finite");
                values.push((x.clone(), c.number(number)));
                assert_eq!(along.at(u), value_at(&e, &values, &mut |_| None));
            }
        }
    }

    /// Every value given agrees with `evalf`, and few are not given.
    fn agrees(c: &Context, name: &str, e: &Expr, x: &Expr) {
        let (mut given, mut total) = (0, 0);
        for p in points(c) {
            let exact = c
                .subs(e, x, &p)
                .ok()
                .and_then(|v| crate::numeric::complex_value_evalf(c, &v))
                .filter(|z| z.re.is_finite() && z.im.is_finite());
            drop(crate::build::take_pending_error());
            let near = value_at(e, &[(x.clone(), p.clone())], &mut |_| None);
            total += 1;
            let Some(near) = near else { continue };
            given += 1;
            let exact = exact.unwrap_or_else(|| panic!("{name} at {p:?}: no value, not {near}"));
            let distance = (near - exact).norm();
            assert!(
                distance <= ACCEPTED * exact.norm().max(1.0),
                "{name} at {p:?}: {near}, not {exact}"
            );
        }
        assert!(given * 2 >= total, "{name}: only {given} of {total}");
    }

    #[test]
    fn functions_take_their_principal_values() {
        crate::test_support::install_subsystems();
        let c = Context::new();
        let x = c.symbol("x");
        for f in [
            Func::Exp,
            Func::Log,
            Func::Sin,
            Func::Cos,
            Func::Tan,
            Func::Cot,
            Func::Sec,
            Func::Csc,
            Func::Sinh,
            Func::Cosh,
            Func::Tanh,
            Func::Coth,
            Func::Sech,
            Func::Csch,
            Func::Asin,
            Func::Acos,
            Func::Atan,
            Func::Asinh,
            Func::Acosh,
            Func::Atanh,
            Func::Acot,
            Func::Asec,
            Func::Acsc,
            Func::Acoth,
            Func::Asech,
            Func::Acsch,
            Func::Abs,
        ] {
            agrees(&c, &format!("{f:?}"), &c.func_(f, vec![x.clone()]), &x);
        }
    }

    #[test]
    fn powers_take_their_principal_values() {
        crate::test_support::install_subsystems();
        let c = Context::new();
        let x = c.symbol("x");
        let shifted = c.add_(vec![c.mul_(vec![x.clone(), x.clone()]), c.int(-1)]);
        for (n, d) in [(1, 2), (-1, 2), (2, 3), (-7, 3), (3, 1), (-2, 1), (0, 1)] {
            let k = c.rat(n.into(), d.into());
            agrees(&c, &format!("x**({n}/{d})"), &c.pow_(&x, &k), &x);
            agrees(
                &c,
                &format!("(x**2-1)**({n}/{d})"),
                &c.pow_(&shifted, &k),
                &x,
            );
        }
        agrees(&c, "x**x", &c.pow_(&x, &x), &x);
    }

    /// Next to a cut the side is known only up to the error of the argument.
    #[test]
    fn an_undecided_side_of_a_cut_has_no_value() {
        crate::test_support::install_subsystems();
        let c = Context::new();
        let x = c.symbol("x");
        let e = c.func_(Func::Log, vec![c.mul_(vec![x.clone(), x.clone()])]);
        // The square of 3*I/10 is -9/100, computed here as a complex number.
        let p = c.mul_(vec![c.rat(3.into(), 10.into()), c.imaginary_unit()]);
        assert_eq!(value_at(&e, &[(x, p)], &mut |_| None), None);
    }
}
