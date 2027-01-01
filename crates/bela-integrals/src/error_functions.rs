//! `P(x)*exp(a*x + b)*erf(c*x + d)` by parts, and the same with `erfc` or `erfi`:
//! where `R*exp(a*x + b)` is the antiderivative of the other factors, with a
//! polynomial `R`, the rest has the derivative of the error function, which is a
//! Gaussian, and the integral of a polynomial times a Gaussian is known.
#[allow(unused_imports)]
use crate::prelude::*;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use crate::assume::facts;
use crate::error::{Error, Result};
use crate::expr::{Compound, Context, Expr, Func, Node, Special};
use crate::{has, has_node};

/// The work for an integral with its check.
const WORK: u64 = 3_000_000;
/// The highest power of `x`.
const DEGREE: usize = 20;

fn is_error_function(e: &Expr) -> bool {
    matches!(e.node(), Node::Func(Func::Erf | Func::Erfc | Func::Erfi, _))
}

/// The coefficients of the polynomial `e`, from that of 1 upwards.
fn coefficients(c: &Context, e: &Expr, x: &Expr) -> Result<Option<Vec<Expr>>> {
    let Some(p) = c.as_poly_opt(e, std::slice::from_ref(x))? else {
        return Ok(None);
    };
    let mut all = c.poly_all_coeffs(&p)?;
    all.reverse();
    Ok((all.len() <= DEGREE + 1 && !all.iter().any(|e| has(e, x))).then_some(all))
}

/// `u` and `v` in `u*x + v`.
fn line(c: &Context, e: &Expr, x: &Expr) -> Result<Option<(Expr, Expr)>> {
    Ok(match coefficients(c, e, x)?.as_deref() {
        Some([v, u]) => Some((u.clone(), v.clone())),
        Some([v]) => Some((c.zero(), v.clone())),
        _ => None,
    })
}

fn polynomial(c: &Context, coefficients: &[Expr], x: &Expr) -> Expr {
    let terms = coefficients.iter().enumerate();
    c.add_(
        terms
            .map(|(k, e)| c.mul_(vec![e.clone(), c.pow_(x, &c.int(k as i64))]))
            .collect(),
    )
}

/// `n/d` in lowest terms.
fn quotient(c: &Context, n: &Expr, d: &Expr) -> Result<Expr> {
    c.cancel(&c.div_(n, d), &[])
}

/// The polynomial `R` with `R' + a*R = p`, for an `a` other than 0, or the
/// antiderivative of `p` for `None`.
fn outer(c: &Context, p: &[Expr], a: Option<&Expr>) -> Result<Vec<Expr>> {
    let Some(a) = a else {
        let terms = p.iter().enumerate();
        return Ok(std::iter::once(c.zero())
            .chain(terms.map(|(k, e)| c.div_(e, &c.int(k as i64 + 1))))
            .collect());
    };
    let mut r = vec![c.zero(); p.len()];
    for k in (0..p.len()).rev() {
        let above = match r.get(k + 1) {
            Some(e) => c.mul_(vec![c.int(k as i64 + 1), e.clone()]),
            None => c.zero(),
        };
        r[k] = quotient(c, &c.sub_(&p[k], &above), a)?;
    }
    Ok(r)
}

/// `q` and a number `n` with `q' + (u*x + v)*q + n = p`, for a `u` other than 0:
/// where `u*x + v` is the derivative of `w`, the integral of `p*exp(w)` is
/// `q*exp(w)` and `n` times that of `exp(w)`.
fn reduced(c: &Context, p: &[Expr], u: &Expr, v: &Expr) -> Result<(Vec<Expr>, Expr)> {
    let mut rest = p.to_vec();
    let mut q = vec![c.zero(); p.len().saturating_sub(1)];
    for k in (1..p.len()).rev() {
        let e = quotient(c, &rest[k], u)?;
        rest[k - 1] = c.sub_(&rest[k - 1], &c.mul_(vec![e.clone(), v.clone()]));
        if k >= 2 {
            let slope = c.mul_(vec![c.int(k as i64 - 1), e.clone()]);
            rest[k - 2] = c.sub_(&rest[k - 2], &slope);
        }
        q[k - 1] = e;
    }
    Ok((q, c.cancel(&rest[0], &[])?))
}

/// `p*exp(a*x + b)*function(s*x + d)` with the coefficients of `p`.
struct Product {
    p: Vec<Expr>,
    a: Expr,
    b: Expr,
    function: Func,
    s: Expr,
    d: Expr,
}

fn product(c: &Context, f: &Expr, x: &Expr) -> Result<Option<Product>> {
    let Node::Mul(factors) = f.node() else {
        return Ok(None);
    };
    let (mut polynomial, mut exponents, mut functions) = (vec![], vec![], vec![]);
    for factor in factors {
        match factor.node() {
            Node::Func(Func::Exp, u) => exponents.push(u[0].clone()),
            Node::Func(function @ (Func::Erf | Func::Erfc | Func::Erfi), u) => {
                functions.push((*function, u[0].clone()));
            }
            _ => polynomial.push(factor.clone()),
        }
    }
    let [(function, argument)] = &functions[..] else {
        return Ok(None);
    };
    if exponents.is_empty() {
        return Ok(None);
    }
    let Some(p) = coefficients(c, &c.mul_(polynomial), x)? else {
        return Ok(None);
    };
    let Some((a, b)) = line(c, &c.add_(exponents), x)? else {
        return Ok(None);
    };
    Ok(line(c, argument, x)?.map(|(s, d)| Product {
        p,
        a,
        b,
        function: *function,
        s,
        d,
    }))
}

impl Product {
    /// The antiderivative for an `s` other than 0. `a` is 0 if `flat`.
    fn by_parts(&self, c: &Context, x: &Expr, flat: bool) -> Result<Expr> {
        let Self { b, s, d, .. } = self;
        let a = if flat { c.zero() } else { self.a.clone() };
        // `exp(sign*u**2)` and its coefficient in the derivative by `u`.
        let (sign, factor, primitive) = match self.function {
            Func::Erfi => (c.one(), c.int(2), Func::Erfi),
            Func::Erfc => (c.int(-1), c.int(-2), Func::Erf),
            _ => (c.int(-1), c.int(2), Func::Erf),
        };
        let r = outer(c, &self.p, (!flat).then_some(&a))?;
        let exponent = c.add_(vec![c.mul_(vec![a.clone(), x.clone()]), b.clone()]);
        let u = c.add_(vec![c.mul_(vec![s.clone(), x.clone()]), d.clone()]);
        // The derivative of `w = a*x + b + sign*u**2` is `slope*x + start`.
        let twice = c.mul_(vec![c.int(2), sign.clone(), s.clone()]);
        let slope = c.mul_(vec![twice.clone(), s.clone()]);
        let start = c.add_(vec![c.mul_(vec![twice, d.clone()]), a.clone()]);
        let (q, n) = reduced(c, &r, &slope, &start)?;
        let square = c.mul_(vec![sign.clone(), c.pow_(&u, &c.int(2))]);
        let w = c.expand(&c.add_(vec![exponent.clone(), square]))?;
        // `w = sign*(u + sign*shift)**2 + peak` with `shift = a/(2*s)`.
        let shift = c.div_(&a, &c.mul_(vec![c.int(2), s.clone()]));
        let peak = c.add_(vec![
            b.clone(),
            c.neg_(&c.mul_(vec![c.int(2), d.clone(), shift.clone()])),
            c.neg_(&c.mul_(vec![sign.clone(), c.pow_(&shift, &c.int(2))])),
        ]);
        let moved = c.add_(vec![u.clone(), c.mul_(vec![sign, shift])]);
        let root = c.pow_(&c.special(Special::Pi), &c.neg_(&c.half()));
        let gaussian = c.mul_(vec![
            c.neg_(&factor),
            root,
            s.clone(),
            c.factor_terms(&polynomial(c, &q, x), false, false, false),
            c.func(Func::Exp, &[w])?,
        ]);
        let last = c.mul_(vec![
            c.div_(&c.neg_(&factor), &c.int(2)),
            n,
            c.func(Func::Exp, &[c.expand(&peak)?])?,
            c.func(primitive, &[moved])?,
        ]);
        let first = c.mul_(vec![
            c.factor_terms(&polynomial(c, &r, x), false, false, false),
            c.func(Func::Exp, &[exponent])?,
            c.func(self.function, &[u])?,
        ]);
        Ok(c.add_(vec![first, gaussian, last]))
    }

    /// The antiderivative for `s = 0`.
    fn constant(&self, c: &Context, x: &Expr, flat: bool) -> Result<Expr> {
        let r = outer(c, &self.p, (!flat).then_some(&self.a))?;
        let exponent = if flat {
            self.b.clone()
        } else {
            c.add_(vec![
                c.mul_(vec![self.a.clone(), x.clone()]),
                self.b.clone(),
            ])
        };
        Ok(c.mul_(vec![
            c.factor_terms(&polynomial(c, &r, x), false, false, false),
            c.func(Func::Exp, &[exponent])?,
            c.func(self.function, std::slice::from_ref(&self.d))?,
        ]))
    }

    /// The antiderivative, with the cases where `a` or `s` may be 0.
    fn antiderivative(&self, c: &Context, x: &Expr) -> Result<Expr> {
        let differs = |e: &Expr| c.relational(Compound::Unequality, e, &c.zero());
        let (a, s) = (facts(&self.a).zero(), facts(&self.s).zero());
        let mut cases = vec![];
        for (constant, known) in [(false, s), (true, s.map(|zero| !zero))] {
            if known == Some(true) {
                continue;
            }
            for (flat, known) in [(false, a), (true, a.map(|zero| !zero))] {
                if known == Some(true) {
                    continue;
                }
                let value = if constant {
                    self.constant(c, x, flat)?
                } else {
                    self.by_parts(c, x, flat)?
                };
                let mut conditions = vec![];
                if !constant && s.is_none() {
                    conditions.push(differs(&self.s)?);
                }
                if !flat && a.is_none() {
                    conditions.push(differs(&self.a)?);
                }
                cases.push((value, c.and_or(true, conditions)?));
            }
        }
        Ok(c.piecewise(cases, true))
    }
}

/// The antiderivative of such a product `f`.
pub(crate) fn integrate(c: &Context, f: &Expr, x: &Expr) -> Result<Option<Expr>> {
    if !has_node(f, is_error_function) || !crate::assume::commutes(f) {
        return Ok(None);
    }
    let found = crate::rule_based::within(WORK, || {
        let Some(product) = product(c, f, x)? else {
            return Ok(None);
        };
        let answer = product.antiderivative(c, x)?;
        let right = crate::rule_based::verify::antiderivative(c, f, x, &answer);
        Ok::<_, Error>(right.then_some(answer))
    });
    match found {
        Some(Ok(answer)) => Ok(answer),
        Some(Err(e @ Error::Foreign(_))) => Err(e),
        Some(Err(e)) if crate::recursion::is_recursion_error(&e) => Err(e),
        _ => {
            let _ = crate::build::take_pending_error();
            Ok(None)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(f: &str) -> Option<String> {
        crate::test_support::install_subsystems();
        let c = Context::new();
        let f = bela_parsing::sympy::parse_expr(&c, f).unwrap();
        let answer = integrate(&c, &f, &c.symbol("x")).unwrap();
        answer.map(|e| e.to_string())
    }

    #[test]
    fn exponentials_and_polynomials_go_by_parts() {
        for (f, answer) in [
            ("exp(x)*erf(x)", "exp(x)*erf(x) - exp(1/4)*erf(x - 1/2)"),
            ("exp(x)*erfc(x)", "exp(x)*erfc(x) + exp(1/4)*erf(x - 1/2)"),
            ("exp(x)*erfi(x)", "exp(x)*erfi(x) - exp(-1/4)*erfi(x + 1/2)"),
        ] {
            assert_eq!(found(f).as_deref(), Some(answer), "{f}");
        }
        // Each of these has passed the check of its derivative.
        for f in [
            "x**3*exp(2 - 3*x)*erfc(2*x + 1)",
            "(x**2 + b)*exp(x/2)*erfi(1 - x)",
            "x*exp(a*x + b)*erf(c*x + d)",
            "exp(a*x + b)*erfi(c*x + d)",
            "exp(I*x)*erf(x)",
        ] {
            assert!(found(f).is_some(), "{f}");
        }
    }

    #[test]
    fn a_parameter_that_can_be_zero_has_its_case() {
        let count = |f: &str| found(f).unwrap().matches("erf(d)").count();
        assert_eq!(count("exp(a*x)*erf(c*x + d)"), 2);
        assert_eq!(count("exp(x)*erf(c*x + d)"), 1);
        assert!(!found("exp(x)*erf(x + d)").unwrap().contains("Piecewise"));
    }

    #[test]
    fn other_products_are_not_taken() {
        for f in [
            "exp(x)*erf(x)**2",
            "exp(x)*erf(x)/x",
            "exp(x**2)*erf(x)",
            "exp(x)*erf(x**2)",
            "exp(x)*erf(x)*erfi(x)",
            "x*erf(x)",
        ] {
            assert_eq!(found(f), None, "{f}");
        }
    }
}
