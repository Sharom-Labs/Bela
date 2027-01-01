//! Two solutions of the linear equation, from what the cases find.
#[allow(unused_imports)]
use crate::prelude::*;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use super::cases::{Exponential, Form, Product};
use super::field::{Field, Fraction};
use super::poles::Normal;
use crate::Result;
use crate::expr::{Context, Expr, Func, Special};
use crate::ode::util::*;
use bela_polys::domain::Coef;
use bela_polytools::poly::Poly;

/// The work for one integral. A solution without it keeps the integral.
const INTEGRAL: u64 = 1_200_000;

/// Two solutions `y`, and `z1*z2' - z1'*z2` for their `z = y/multiplier`.
pub(super) struct Pair {
    pub values: [Expr; 2],
    pub wronskian: Option<Expr>,
}

/// `product(base**power) * exp(exponent) * rest`.
#[derive(Clone)]
pub(super) struct Factored {
    powers: Vec<(Expr, Expr)>,
    exponent: Expr,
    rest: Expr,
}

impl Factored {
    pub fn one(c: &Context) -> Factored {
        Factored {
            powers: vec![],
            exponent: c.zero(),
            rest: c.one(),
        }
    }

    /// Multiplied by `base**power`, for a monic polynomial `base`.
    pub fn with(mut self, f: &Field, base: &Poly, power: &Expr) -> Result<Factored> {
        if f.degree(base) < 1 {
            return Ok(self);
        }
        let c = f.c;
        let base = f.expression(&c.poly_clear_denoms(base, true)?.1);
        match self.powers.iter_mut().find(|(b, _)| *b == base) {
            Some((_, p)) => *p = cancel(c, &a2(c, p, power))?,
            None => self.powers.push((base, power.clone())),
        }
        Ok(self)
    }

    pub fn with_polynomial(mut self, f: &Field, p: &Poly, power: &Expr) -> Result<Factored> {
        for (base, n) in f.factors(p)? {
            self = self.with(f, &base, &m2(f.c, power, &int(f.c, n as i64)))?;
        }
        Ok(self)
    }

    /// Multiplied by `exp(scale*of)`; a logarithm of a rational function
    /// becomes a power.
    pub fn with_exponential(mut self, f: &Field, of: &Expr, scale: &Expr) -> Result<Factored> {
        let c = f.c;
        for term in add_args(c, &expand_mul(c, of)) {
            let factors = mul_args(c, &term);
            let logs: Vec<&Expr> = factors.iter().filter(|e| is_func(e, Func::Log)).collect();
            if let [logarithm] = logs[..] {
                let weight = div(c, &term, logarithm);
                if !has_free(c, &weight, &f.x)
                    && let Some((_, parts)) =
                        Field::of(c, &f.x, std::slice::from_ref(&logarithm.args()[0]))?
                    && let (Ok(num), Ok(den)) = (
                        c.poly_set_domain(&parts[0].num, &f.dom),
                        c.poly_set_domain(&parts[0].den, &f.dom),
                    )
                {
                    let weight = m2(c, &weight, scale);
                    self = self.with_polynomial(f, &num, &weight)?;
                    self = self.with_polynomial(f, &den, &neg(c, &weight))?;
                    continue;
                }
            }
            self.exponent = a2(c, &self.exponent, &m2(c, &term, scale));
        }
        Ok(self)
    }

    fn times(mut self, c: &Context, by: &Expr) -> Factored {
        self.rest = m2(c, &self.rest, by);
        self
    }

    fn to_power(&self, c: &Context, n: i64) -> Result<Factored> {
        let n = int(c, n);
        Ok(Factored {
            powers: self
                .powers
                .iter()
                .map(|(b, p)| (b.clone(), m2(c, p, &n)))
                .collect(),
            exponent: expand(c, &m2(c, &self.exponent, &n))?,
            rest: pow(c, &self.rest, &n),
        })
    }

    fn join(mut self, c: &Context, other: &Factored) -> Result<Factored> {
        for (base, power) in &other.powers {
            match self.powers.iter_mut().find(|(b, _)| b == base) {
                Some((_, p)) => *p = cancel(c, &a2(c, p, power))?,
                None => self.powers.push((base.clone(), power.clone())),
            }
        }
        self.exponent = expand(c, &a2(c, &self.exponent, &other.exponent))?;
        self.rest = m2(c, &self.rest, &other.rest);
        Ok(self)
    }

    pub fn expression(&self, c: &Context) -> Result<Expr> {
        let mut factors: Vec<Expr> = self.powers.iter().map(|(b, p)| pow(c, b, p)).collect();
        if !self.exponent.is_zero() {
            factors.push(exp(c, &self.exponent)?);
        }
        factors.push(self.rest.clone());
        Ok(mul(c, factors))
    }
}

/// The integral, evaluated if that succeeds within the limit.
pub(super) fn primitive(c: &Context, of: &Expr, x: &Expr) -> Result<Expr> {
    let (found, used) = bela_par::work::limited(INTEGRAL, || integrate(c, of, x));
    bela_core::interrupt::check_work()?;
    let failed = crate::build::take_pending_error().is_some();
    if let Ok(found) = found
        && used.is_some()
        && !failed
        && !has_integral(&found)
        && !has_infinity(&found)
        && !has_where(&found, |e| {
            is_kind(e, crate::expr::Compound::RootSum)
                || is_func(e, Func::Piecewise)
                || is_func(e, Func::ExpPolar)
        })
    {
        return Ok(found);
    }
    integral(c, of, x)
}

/// `exp(-Integral(p)/2)`, by which `y = multiplier*z`.
pub(super) fn multiplier(f: &Field, p: &Fraction) -> Result<Factored> {
    let c = f.c;
    if f.is_zero(p) {
        return Ok(Factored::one(c));
    }
    let inner = primitive(c, &f.fraction_expression(p), &f.x)?;
    Factored::one(c).with_exponential(f, &inner, &rat(c, -1, 2))
}

fn exponential(f: &Field, n: &Normal, e: &Exponential) -> Result<Factored> {
    let c = f.c;
    let mut out = Factored::one(c);
    for (pole, power) in n.poles.iter().zip(&e.powers) {
        out = out.with(f, &pole.factor, &f.constant(power))?;
    }
    out = out.with_polynomial(f, &e.polynomial, &c.one())?;
    out.exponent = expand(c, &f.fraction_expression(&e.exponent))?;
    if f.is_zero(&e.turn) {
        return Ok(out);
    }
    let turn = primitive(c, &f.fraction_expression(&e.turn), &f.x)?;
    out.with_exponential(f, &turn, &c.one())
}

/// The factor by which [`Factored::with_polynomial`] differs from `p`.
fn content(f: &Field, p: &Poly) -> Result<Expr> {
    let c = f.c;
    let shown = Factored::one(c).with_polynomial(f, p, &c.one())?;
    cancel(c, &div(c, &shown.expression(c)?, &f.expression(p)))
}

/// `z'/z` without the part of the polynomial.
fn slope_outside(f: &Field, n: &Normal, e: &Exponential) -> Result<Fraction> {
    let regular = n.logarithmic(f, &e.powers)?;
    let regular = f.sum(&regular, &f.derivative(&e.exponent)?)?;
    f.sum(&regular, &e.turn)
}

/// The second solution `z*Integral(1/z**2)` for `z = h*p`, if the integral is
/// known: `(value, factor)` for `value/h + z*factor`.
///
/// The zeros of `p` are no poles of the equation, so `1/z**2` has no residue
/// there, and with `v = -1/p'` modulo `p` the integral of `1/z**2 - (v/(p*h**2))'`
/// has only the singular points of `h`.
fn by_reduction(f: &Field, n: &Normal, e: &Exponential) -> Result<Option<(Expr, Expr)>> {
    let c = f.c;
    let p = &e.polynomial;
    let mut bare = e.clone();
    bare.polynomial = f.one();
    let weight = exponential(f, n, &bare)?.to_power(c, -2)?;
    let slope = f.slope(p)?;
    let v = f.scaled(&f.quotient_modulo(&f.one(), &slope, p)?, &f.int(-1));
    let over = |a: Poly, k: usize| f.fraction(a, c.poly_pow(p, k));
    let mut rest = f.sum(&over(f.one(), 2)?, &over(f.times(&v, &slope)?, 2)?)?;
    rest = f.sum(&rest, &f.times_int(&over(f.slope(&v)?, 1)?, -1))?;
    let outside = f.times_int(&slope_outside(f, n, e)?, 2);
    rest = f.sum(&rest, &f.product(&outside, &over(v.clone(), 1)?)?)?;
    let inner = if f.is_zero(&rest) {
        c.zero()
    } else {
        let of = m2(c, &weight.expression(c)?, &f.fraction_expression(&rest));
        primitive(c, &powsimp_exp_deep(c, &expand(c, &of)?), &f.x)?
    };
    Ok((!has_integral(&inner)).then(|| (f.expression(&v), inner)))
}

/// `a*b` with the powers and exponentials of `x` together.
fn tidy(c: &Context, a: &Expr, b: &Expr) -> Result<Expr> {
    if has_integral(b) || !is_add(b) {
        return Ok(m2(c, a, b));
    }
    let terms = add_args(c, b).iter().map(|t| m2(c, a, t)).collect();
    let spread = powsimp_exp_deep(c, &add(c, terms));
    let whole = m2(c, a, b);
    Ok(if c.count_ops(&spread) < c.count_ops(&whole) {
        spread
    } else {
        whole
    })
}

/// Case 1. A single solution gives the second one by reduction of order:
/// `z2 = z1*Integral(1/z1**2)`.
pub(super) fn from_exponentials(
    f: &Field,
    n: &Normal,
    found: &[Exponential],
    multiplier: &Factored,
) -> Result<Pair> {
    let c = f.c;
    let first = exponential(f, n, &found[0])?;
    if let [a, b] = found {
        let second = exponential(f, n, b)?;
        // z1*z2*(w2 - w1) is a constant.
        let mut both = first.clone().join(c, &second)?.expression(c)?;
        let slope = |e: &Exponential| -> Result<Fraction> {
            let slope = f.fraction(f.slope(&e.polynomial)?, e.polynomial.clone())?;
            f.sum(&slope_outside(f, n, e)?, &slope)
        };
        let gap = f.sum(&slope(b)?, &f.times_int(&slope(a)?, -1))?;
        both = m2(c, &both, &f.fraction_expression(&gap));
        let constant = cancel(c, &both)?;
        return Ok(Pair {
            values: [
                first.join(c, multiplier)?.expression(c)?,
                second.join(c, multiplier)?.expression(c)?,
            ],
            wronskian: (!has_free(c, &constant, &f.x) && !constant.is_zero()).then_some(constant),
        });
    }
    let inner = first.to_power(c, -2)?.expression(c)?;
    let value = first.join(c, multiplier)?.expression(c)?;
    let inner = if f.degree(&found[0].polynomial) < 1 {
        primitive(c, &inner, &f.x)?
    } else if let Some((plain, factor)) = by_reduction(f, n, &found[0])? {
        let mut bare = found[0].clone();
        bare.polynomial = f.one();
        let bare = exponential(f, n, &bare)?.to_power(c, -1)?;
        // The factors in `value` leave out the content of the polynomial.
        let content = content(f, &found[0].polynomial)?;
        let plain = m2(c, &plain, &content);
        let plain = bare.join(c, multiplier)?.times(c, &plain).expression(c)?;
        let second = a2(c, &plain, &tidy(c, &value, &factor)?);
        return Ok(Pair {
            values: [value, second],
            wronskian: Some(powi(c, &content, 2)),
        });
    } else {
        integral(c, &inner, &f.x)?
    };
    Ok(Pair {
        values: [value.clone(), tidy(c, &value, &inner)?],
        wronskian: Some(c.one()),
    })
}

/// Case 2: `z = sqrt(u)*exp(±w/2*Integral(1/u))`.
pub(super) fn from_product(
    f: &Field,
    n: &Normal,
    found: &Product,
    multiplier: &Factored,
) -> Result<Pair> {
    let c = f.c;
    let (mut inverse, mut root) = (Factored::one(c), multiplier.clone());
    for (pole, power) in n.poles.iter().zip(&found.powers) {
        inverse = inverse.with(f, &pole.factor, &rat(c, -power, 2))?;
        root = root.with(f, &pole.factor, &rat(c, *power, 4))?;
    }
    inverse = inverse.with_polynomial(f, &found.polynomial, &int(c, -1))?;
    root = root.with_polynomial(f, &found.polynomial, &rat(c, 1, 2))?;
    let square = f.constant(&found.wronskian_squared);
    let by = powi(c, &content(f, &found.polynomial)?, 2);
    let square = cancel(c, &m2(c, &square, &by))?;
    // Likewise that of the factors of the poles.
    let mut scale = c.one();
    for (pole, power) in n.poles.iter().zip(&found.powers) {
        let shown = f.c.poly_clear_denoms(&pole.factor, true)?.1;
        scale = m2(c, &scale, &pow(c, &c.poly_lc(&shown), &int(c, *power)));
    }
    let square = cancel(c, &m2(c, &square, &scale))?;
    let inner = primitive(c, &inverse.expression(c)?, &f.x)?;
    if square.is_zero() {
        let value = root.expression(c)?;
        return Ok(Pair {
            values: [value.clone(), m2(c, &value, &inner)],
            wronskian: Some(c.one()),
        });
    }
    if crate::assume::facts(&square).negative() == Some(true) {
        let rate = div(c, &sqrt(c, &neg(c, &square)), &int(c, 2));
        let angle = m2(c, &rate, &inner);
        let value = root.expression(c)?;
        return Ok(Pair {
            values: [
                m2(c, &value, &f1(c, Func::Sin, &angle)?),
                m2(c, &value, &f1(c, Func::Cos, &angle)?),
            ],
            wronskian: Some(neg(c, &rate)),
        });
    }
    let rate = div(c, &sqrt(c, &square), &int(c, 2));
    let first = root.clone().with_exponential(f, &inner, &rate)?;
    let second = root.with_exponential(f, &inner, &neg(c, &rate))?;
    Ok(Pair {
        values: [first.expression(c)?, second.expression(c)?],
        wronskian: Some(neg(c, &m2(c, &int(c, 2), &rate))),
    })
}

/// `degree*a*a'' - (degree - 1)*a'**2 - degree**2*r*a**2` for a form `a` of
/// that degree in two solutions of `z'' = r*z`: its Hessian, up to a constant.
fn hessian(f: &Field, a: &Fraction, r: &Fraction, degree: i64) -> Result<Fraction> {
    let slope = f.derivative(a)?;
    let mut out = f.times_int(&f.product(a, &f.derivative(&slope)?)?, degree);
    out = f.sum(&out, &f.times_int(&f.product(&slope, &slope)?, 1 - degree))?;
    let square = f.product(a, a)?;
    f.sum(
        &out,
        &f.times_int(&f.product(r, &square)?, -degree * degree),
    )
}

/// The square root of a rational function, squares outside.
fn root(f: &Field, a: &Fraction) -> Result<Expr> {
    let c = f.c;
    let mut out = Factored::one(c);
    out = out.with_polynomial(f, &a.num, &rat(c, 1, 2))?;
    out = out.with_polynomial(f, &a.den, &rat(c, -1, 2))?;
    let shown = out.expression(c)?;
    let constant = cancel(c, &div(c, &f.fraction_expression(a), &powi(c, &shown, 2)))?;
    Ok(m2(c, &sqrt(c, &constant), &shown))
}

/// Case 3: solutions from the invariant form of their group.
///
/// With `t = z1*z2*(z1**4 - z2**4)`, `W = z1**8 + 14*z1**4*z2**4 + z2**8`, the
/// forms `a, b = z1**4 ± 2*sqrt(3)*I*z1**2*z2**2 + z2**4` have `a*b = W` and
/// `a**3 - b**3 = 12*sqrt(3)*I*t**2`, and `z**4` follows from them by square
/// roots. For the icosahedron the solutions are hypergeometric functions of a
/// quotient of forms (F. Klein, Vorlesungen über das Ikosaeder, 1884).
pub(super) fn from_form(
    f: &Field,
    n: &Normal,
    found: &Form,
    multiplier: &Factored,
) -> Result<Option<Pair>> {
    let c = f.c;
    let r = &n.r;
    let mut square = f.whole(f.times(&found.polynomial, &found.polynomial)?);
    for (pole, e) in n.poles.iter().zip(&found.powers) {
        // The form has the power e*degree/12.
        let k = 2 * e * found.degree / 12;
        let power = c.poly_pow(&pole.factor, k.unsigned_abs() as usize);
        let power = if k < 0 {
            f.fraction(f.one(), power)?
        } else {
            f.whole(power)
        };
        square = f.product(&square, &power)?;
    }
    let half = f.ratio(1, 2)?;
    // v = t'/t from t**2, and t''/t = v' + v**2.
    let inverse = f.fraction(square.den.clone(), square.num.clone())?;
    let v = f.multiple(&f.product(&f.derivative(&square)?, &inverse)?, &half);
    let m = found.degree;
    let mut covariant = f.sum(&f.times_int(&f.derivative(&v)?, m), &f.product(&v, &v)?)?;
    covariant = f.sum(&covariant, &f.times_int(r, -m * m))?;
    let covariant = f.product(&covariant, &square)?;
    if f.is_zero(&covariant) {
        return Ok(None);
    }
    if m == 6 {
        let next = hessian(f, &covariant, r, 8)?;
        let Some(w) = f.constant_value(&f.product(&next, &inverse)?) else {
            return Ok(None);
        };
        // The sixth power of the Wronskian; t is scaled by it, which makes
        // the Wronskian's square equal to it too.
        let w = f.over(&w, &f.int(33600))?;
        let square = f.multiple(&square, &f.dom.mul(&w, &w));
        let product = f.multiple(&covariant, &f.dom.mul(&w, &f.ratio(-1, 5)?));
        let cube = f.product(&f.product(&product, &product)?, &product)?;
        let difference = f.times_int(&f.product(&square, &square)?, -108);
        let middle = root(f, &f.sum(&cube, &difference)?)?;
        let imaginary = c.special(Special::ImaginaryUnit);
        let term = mul(
            c,
            vec![
                int(c, 6),
                imaginary,
                sqrt(c, &int(c, 3)),
                f.fraction_expression(&square),
            ],
        );
        let a = pow(c, &a2(c, &middle, &term), &rat(c, 1, 3));
        let product = f.fraction_expression(&product);
        let b = div(c, &product, &a);
        let sum = a2(c, &a, &b);
        // (a**2 + a*b + b**2)/3
        let inside = div(c, &sub(c, &powi(c, &sum, 2), &product), &int(c, 3));
        let outside = multiplier.expression(c)?;
        let value = |sign: i64| {
            let part = m2(c, &rat(c, sign, 2), &sqrt(c, &inside));
            let fourth = a2(c, &m2(c, &rat(c, 1, 4), &sum), &part);
            m2(c, &outside, &pow(c, &fourth, &rat(c, 1, 4)))
        };
        return Ok(Some(Pair {
            values: [value(1), value(-1)],
            wronskian: None,
        }));
    }
    // t**5 = alpha*(Jacobian of t, H)**2 + beta*H**3, all rational for m = 12:
    // here for the squares, t'/t = v.
    let slope = f.derivative(&covariant)?;
    let jacobian = f.sum(
        &f.times_int(&slope, 12),
        &f.times_int(&f.product(&covariant, &v)?, -20),
    )?;
    let jacobian = f.product(&f.product(&jacobian, &jacobian)?, &square)?;
    let cube = f.product(&f.product(&covariant, &covariant)?, &covariant)?;
    let mut form = f.whole(found.polynomial.clone());
    for (pole, e) in n.poles.iter().zip(&found.powers) {
        let power = c.poly_pow(&pole.factor, e.unsigned_abs() as usize);
        let power = if *e < 0 {
            f.fraction(f.one(), power)?
        } else {
            f.whole(power)
        };
        form = f.product(&form, &power)?;
    }
    let fifth = f.product(&f.product(&square, &square)?, &form)?;
    let common = c.poly_lcm2(&c.poly_lcm2(&jacobian.den, &cube.den)?, &fifth.den)?;
    let columns = [&jacobian, &cube, &fifth]
        .map(|p| -> Result<Poly> { f.times(&p.num, &f.divided(&common, &p.den)?) })
        .into_iter()
        .collect::<Result<Vec<_>>>()?;
    let relations = f.relations(&columns)?;
    let [relation] = relations.as_slice() else {
        return Ok(None);
    };
    if relation.iter().any(Coef::is_zero) {
        return Ok(None);
    }
    let beta = f.over(&f.dom.neg(&relation[1]), &relation[2])?;
    let inverse = f.fraction(fifth.den.clone(), fifth.num.clone())?;
    let argument = f.multiple(&f.product(&cube, &inverse)?, &beta);
    let z = factor(c, &f.fraction_expression(&argument))?;
    let mut outside = multiplier.clone();
    for (pole, e) in n.poles.iter().zip(&found.powers) {
        outside = outside.with(f, &pole.factor, &rat(c, *e, 12))?;
    }
    outside = outside.with_polynomial(f, &found.polynomial, &rat(c, 1, 12))?;
    let hyper = |a: (i64, i64), b: (i64, i64), lower: (i64, i64)| {
        func(
            c,
            Func::Hyper,
            &[
                tuple(c, vec![rat(c, a.0, a.1), rat(c, b.0, b.1)]),
                tuple(c, vec![rat(c, lower.0, lower.1)]),
                z.clone(),
            ],
        )
    };
    let first = hyper((-1, 60), (11, 60), (2, 3))?;
    let second = m2(
        c,
        &pow(c, &z, &rat(c, 1, 3)),
        &hyper((19, 60), (31, 60), (4, 3))?,
    );
    Ok(Some(Pair {
        values: [
            outside.clone().times(c, &first).expression(c)?,
            outside.times(c, &second).expression(c)?,
        ],
        wronskian: None,
    }))
}

/// A particular solution of `y'' + p*y' + q*y = forcing` by variation of
/// parameters; the Wronskian of the `y` is that of the `z` times
/// `multiplier**2`.
pub(super) fn particular(
    f: &Field,
    pair: &Pair,
    multiplier: &Factored,
    forcing: &Expr,
) -> Result<Option<Expr>> {
    let c = f.c;
    let Some(wronskian) = &pair.wronskian else {
        return Ok(None);
    };
    let scale = multiplier.to_power(c, -2)?.expression(c)?;
    let scale = div(c, &m2(c, &scale, forcing), wronskian);
    let part = |by: &Expr| -> Result<Expr> {
        let inner = tidy(c, &scale, by)?;
        primitive(c, &powsimp_exp_deep(c, &inner), &f.x)
    };
    let [first, second] = &pair.values;
    let total = sub(
        c,
        &tidy(c, second, &part(first)?)?,
        &tidy(c, first, &part(second)?)?,
    );
    Ok(Some(if has_integral(&total) {
        total
    } else {
        let plain = expand(c, &powsimp_exp_deep(c, &expand(c, &total)?))?;
        let best = if c.count_ops(&plain) <= c.count_ops(&total) {
            plain
        } else {
            total
        };
        if has_func(&best, Func::Sin) && has_func(&best, Func::Cos) {
            let short = c.trigsimp(&best, "matching", false)?;
            if c.count_ops(&short) < c.count_ops(&best) {
                short
            } else {
                best
            }
        } else {
            best
        }
    }))
}
