//! Sums over the roots of a polynomial, whose coefficients may have
//! parameters: its roots are found in double precision for their values.
use num_complex::Complex64;

use super::{Value, argument, moved};
use crate::expr::{Compound, Expr, Node};
use crate::hash::ExprMap;
use crate::number::Number;
#[allow(unused_imports)]
use crate::prelude::*;

/// Beyond this degree `evalf` has to find the roots.
const DEGREE: usize = 24;
/// How often all roots are improved at most.
const STEPS: usize = 200;

/// The polynomial, its variable, the variable of the function, and the
/// function.
pub(in crate::rule_based) struct Parts {
    polynomial: Expr,
    generator: Expr,
    pub(in crate::rule_based) variable: Expr,
    pub(in crate::rule_based) body: Expr,
}

pub(in crate::rule_based) fn parts(e: &Expr) -> Option<Parts> {
    let Node::Compound(Compound::RootSum, args) = e.node() else {
        return None;
    };
    let c = e.context();
    let variables = c.lambda_variables(&args[1]).ok()?;
    let [variable] = &variables[..] else {
        return None;
    };
    Some(Parts {
        polynomial: args[0].clone(),
        generator: args[2].clone(),
        variable: variable.clone(),
        body: c.lambda_expr(&args[1]).ok()?,
    })
}

/// The coefficients of a sum of multiples of powers, the constant one first.
fn coefficients(parts: &Parts, values: &[(Expr, Expr)]) -> Option<Vec<Complex64>> {
    let t = &parts.generator;
    let terms = match parts.polynomial.node() {
        Node::Add(terms) => terms.to_vec(),
        _ => vec![parts.polynomial.clone()],
    };
    let mut found: Vec<Complex64> = vec![];
    for term in &terms {
        let factors = match term.node() {
            Node::Mul(factors) => factors.to_vec(),
            _ => vec![term.clone()],
        };
        let (mut power, mut z) = (0, Complex64::from(1.0));
        for factor in &factors {
            match factor.node() {
                _ if factor == t => power += 1,
                Node::Pow([base, n]) if base == t => {
                    power += usize::try_from(n.as_number()?.as_integer()?.to_i64()?).ok()?;
                }
                _ => z *= argument(factor, values)?.z,
            }
        }
        if power > DEGREE {
            return None;
        }
        if found.len() <= power {
            found.resize(power + 1, 0.0.into());
        }
        found[power] += z;
    }
    (found.len() > 1 && found.last()?.norm() > 0.0).then_some(found)
}

/// The roots, each with a bound on its error.
fn roots(p: &[Complex64]) -> Option<Vec<Value>> {
    let degree = p.len() - 1;
    // The value, the derivative, and the size of the terms.
    let at = |t: Complex64| {
        let start = (Complex64::from(0.0), Complex64::from(0.0), 0.0);
        p.iter().rev().fold(start, |(v, d, size), c| {
            (v * t + c, d * t + v, size * t.norm() + c.norm())
        })
    };
    // All roots are inside of this circle, and most near its half.
    let leading = p[degree].norm();
    let radius = (0..degree)
        .map(|k| (p[k].norm() / leading).powf(1.0 / (degree - k) as f64))
        .fold(0.0, f64::max);
    if !radius.is_finite() || radius == 0.0 {
        return None;
    }
    let mut found: Vec<Complex64> = (0..degree)
        .map(|k| {
            let angle = std::f64::consts::TAU * k as f64 / degree as f64 + 0.7;
            Complex64::from_polar(radius, angle)
        })
        .collect();
    // The method of Aberth and Ehrlich.
    for _ in 0..STEPS {
        let mut largest: f64 = 0.0;
        for k in 0..degree {
            let t = found[k];
            let (v, d, _) = at(t);
            if v.norm() == 0.0 {
                continue;
            }
            let others = found.iter().enumerate().filter(|(i, _)| *i != k);
            let pull: Complex64 = others.map(|(_, s)| (t - s).inv()).sum();
            let step = (d / v - pull).inv();
            if !step.is_finite() {
                return None;
            }
            found[k] = t - step;
            largest = largest.max(step.norm() / radius);
        }
        if largest < 1e-15 {
            break;
        }
    }
    let with_error = found.iter().map(|t| {
        let (v, d, size) = at(*t);
        let error = degree as f64 * (v.norm() + 1e-15 * degree as f64 * size) / d.norm();
        let mut z = *t;
        // Whether a root is real decides on which side of a cut the function
        // has its values. A pair of roots that are not would be this close.
        if z.im.abs() <= error {
            z.im = 0.0;
        }
        if z.re.abs() <= error {
            z.re = 0.0;
        }
        error.is_finite().then_some(Value { z, error })
    });
    let found: Vec<Value> = with_error.collect::<Option<_>>()?;
    let apart = found.iter().enumerate().all(|(i, a)| {
        let mut others = found[..i].iter();
        others.all(|b| (a.z - b.z).norm() > 4.0 * (a.error + b.error))
    });
    apart.then_some(found)
}

fn number(e: &Expr, z: Complex64) -> Option<Expr> {
    let c = e.context();
    let part = |x: f64| Some(c.number(Number::float(x)?));
    if z.im == 0.0 {
        return part(z.re);
    }
    let im = c.mul_(vec![part(z.im)?, c.imaginary_unit()]);
    if z.re == 0.0 {
        return Some(im);
    }
    Some(c.add_(vec![part(z.re)?, im]))
}

/// The value of a sum with its symbols at the `values`.
pub(super) fn value(e: &Expr, values: &[(Expr, Expr)]) -> Option<Value> {
    let parts = parts(e)?;
    let mut sum = Value {
        z: 0.0.into(),
        error: 0.0,
    };
    let mut there = values.to_vec();
    there.push((parts.variable.clone(), parts.variable.clone()));
    let mut size: f64 = 0.0;
    for root in roots(&coefficients(&parts, values)?)? {
        let mut at = |t: Complex64| {
            there.last_mut()?.1 = number(e, t)?;
            argument(&parts.body, &there)
        };
        let v = at(root.z)?;
        let near = moved(root.z);
        let slope = (at(near)?.z - v.z).norm() / (near - root.z).norm();
        sum.z += v.z;
        sum.error += v.error + slope * root.error;
        size += v.z.norm();
    }
    sum.error += super::ROUNDING * size;
    Some(sum)
}

/// The digits of the roots for `evalf`, more than it needs for a double.
const DIGITS: i64 = 40;

/// `e` with its symbols at the values `at`, and its sums written out for the
/// numerical roots. `e` itself if it has no sum. A sum with numbers in it isn't
/// built: that finds a rational function of the roots from the coefficients,
/// which can take very long.
pub(in crate::rule_based) fn at_roots(e: &Expr, at: &ExprMap<Expr>) -> Option<Expr> {
    use bela_polytools::prelude::*;
    let c = e.context();
    let mut sums: ExprMap<Expr> = ExprMap::default();
    for sum in super::functions(e) {
        let Some(parts) = parts(&sum) else {
            continue;
        };
        let polynomial = c.xreplace_one(&parts.polynomial, at);
        let generator = std::slice::from_ref(&parts.generator);
        let polynomial = c.poly_new(&polynomial, generator, None).ok()?;
        let roots = c.poly_nroots(&polynomial, DIGITS, 50, true).ok()?;
        let mut there = at.clone();
        let terms = roots.into_iter().map(|root| {
            there.insert(parts.variable.clone(), root);
            c.xreplace_one(&parts.body, &there)
        });
        sums.insert(sum.clone(), c.add_(terms.collect()));
    }
    if sums.is_empty() {
        return Some(e.clone());
    }
    let mut placeholders: ExprMap<Expr> = ExprMap::default();
    let mut back: ExprMap<Expr> = ExprMap::default();
    for (sum, value) in sums {
        let placeholder = c.dummy(Some("s"), &[], None).ok()?;
        placeholders.insert(sum, placeholder.clone());
        back.insert(placeholder, value);
    }
    let around = c.xreplace_one(&c.xreplace_one(e, &placeholders), at);
    Some(c.xreplace_one(&around, &back))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_roots_of_a_polynomial() {
        // (t - 1)*(t + 2)*(t**2 + 1)
        let p = [-2.0, 1.0, -1.0, 1.0, 1.0].map(Complex64::from);
        let mut found: Vec<Complex64> = roots(&p).unwrap().iter().map(|v| v.z).collect();
        found.sort_by(|a, b| (a.re, a.im).partial_cmp(&(b.re, b.im)).unwrap());
        let wanted = [(-2.0, 0.0), (0.0, -1.0), (0.0, 1.0), (1.0, 0.0)];
        for (z, (re, im)) in found.iter().zip(wanted) {
            assert!((z - Complex64::new(re, im)).norm() < 1e-13, "{z}");
        }
        // A double root has no error bound.
        assert!(roots(&[1.0, -2.0, 1.0].map(Complex64::from)).is_none());
    }

    #[test]
    fn a_sum_with_a_parameter() {
        let c = crate::expr::Context::new();
        let parse = |s: &str| bela_parsing::sympy::parse_expr(&c, s).unwrap();
        // `log(x - r) + log(x + r)` for `r = sqrt(a)`.
        let e = crate::test_support::root_sum(&c, "t**2 - a", "log(x - t)");
        let values = [(c.symbol("a"), parse("3")), (c.symbol("x"), parse("7/2"))];
        let v = value(&e, &values).unwrap();
        let wanted = (3.5f64 * 3.5 - 3.0).ln();
        assert!((v.z - wanted).norm() < 1e-13 && v.error < 1e-12, "{v:?}");
        // The same with more digits.
        let e = at_roots(&e, &values.into_iter().collect()).unwrap();
        let v = c.evalf(&e, 15, &Default::default()).unwrap();
        assert!(
            (v.as_number().unwrap().to_f64() - wanted).abs() < 1e-13,
            "{v}"
        );
    }
}
