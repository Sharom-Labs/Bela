//! Exact remainder shortcuts before expensive coefficient-domain inference.
use crate::{
    Fail,
    eval::{coefficient, poly_degree},
};
use bela_core::{Context, Expr, Node};

/// Over the coefficient field, rem(p, a+b*x) = p(-a/b). This avoids
/// constructing a multivariate rational-function field just to divide by a
/// linear polynomial. No heuristic budget or input/candidate filtering.
pub(crate) fn simple_remainder(
    c: &Context,
    p: &Expr,
    divisor: &Expr,
    x: &Expr,
) -> Result<Option<Expr>, Fail> {
    if !matches!(x.node(), Node::Symbol(_))
        || [p, divisor, x]
            .iter()
            .any(|e| !bela_core::assume::commutes(e))
    {
        return Ok(None);
    }
    let (Some(m), Some(n)) = (poly_degree(p, x), poly_degree(divisor, x)) else {
        return Ok(None);
    };
    if divisor.is_zero() || n == 0 || (m >= n && n != 1) {
        return Ok(None);
    }
    // Structural degree can overestimate a polynomial when a coefficient
    // is a nontrivial rational identity. Prove the leading coefficient is
    // generically nonzero before using that degree or dividing by it.
    let leading = coefficient(c, divisor, x, n)?;
    if !crate::identity::rational_counterexample(&leading) {
        return Ok(None);
    }
    if m < n {
        return Ok(Some(p.clone()));
    }
    if n != 1 {
        return Ok(None);
    }
    let a = coefficient(c, divisor, x, 0)?;
    let b = coefficient(c, divisor, x, 1)?;
    if b.is_zero() {
        return Ok(None);
    }
    let root = c
        .div(&c.neg(&a).map_err(Fail::Engine)?, &b)
        .map_err(Fail::Engine)?;
    Ok(Some(c.subs(p, x, &root).map_err(Fail::Engine)?))
}

/// A linear polynomial cannot share an x-dependent factor with p when
/// p evaluated at its root has an exact nonzero rational specialization.
/// Coefficient-only content is ignored by Rubi's PolyGCD contract.
pub(crate) fn coprime_linear(c: &Context, p: &Expr, q: &Expr, x: &Expr) -> Result<bool, Fail> {
    let (p, linear) = if poly_degree(q, x) == Some(1) {
        (p, q)
    } else if poly_degree(p, x) == Some(1) {
        (q, p)
    } else {
        return Ok(false);
    };
    Ok(simple_remainder(c, p, linear, x)?
        .is_some_and(|r| crate::identity::rational_counterexample(&r)))
}

/// A bounded polynomial fragment of Rubi's DerivativeDivides. Only rational
/// coefficients are admitted, so the constant quotient cannot introduce a
/// parameter pole. Arbitrary differentiable or symbolic inputs are declined.
pub(crate) fn derivative_divides(
    y: &Expr,
    u: &Expr,
    x: &Expr,
) -> Option<num_rational::BigRational> {
    use crate::eval::{int_of, rat_of};
    use num_rational::BigRational;
    use num_traits::{One, ToPrimitive, Zero};

    const MAX_DEGREE: usize = 8;
    fn coefficients(p: &Expr, x: &Expr) -> Option<[BigRational; MAX_DEGREE + 1]> {
        let terms = match p.node() {
            Node::Add(terms) => terms.as_ref(),
            _ => std::slice::from_ref(p),
        };
        if terms.len() > MAX_DEGREE + 1 {
            return None;
        }
        let mut cs = std::array::from_fn(|_| BigRational::zero());
        for term in terms {
            let factors = match term.node() {
                Node::Mul(factors) => factors.as_ref(),
                _ => std::slice::from_ref(term),
            };
            let mut coefficient = BigRational::one();
            let mut power = 0usize;
            if factors.len() > 2 {
                return None;
            }
            for factor in factors {
                if factor == x {
                    power += 1;
                } else if let Node::Pow([base, exponent]) = factor.node()
                    && base == x
                {
                    let degree = int_of(exponent)?.to_usize()?;
                    if !(1..=MAX_DEGREE).contains(&degree) {
                        return None;
                    }
                    power += degree;
                } else {
                    let r = rat_of(factor)?;
                    if r.numer().bits() > 256 || r.denom().bits() > 256 {
                        return None;
                    }
                    coefficient *= r;
                }
            }
            *cs.get_mut(power)? += coefficient;
        }
        Some(cs)
    }

    if !matches!(x.node(), Node::Symbol(_)) {
        return None;
    }
    let y = coefficients(y, x)?;
    let u = coefficients(u, x)?;
    let n = y.iter().rposition(|a| !a.is_zero())?;
    // Rubi excludes a*x, even when the quotient would be constant.
    if n == 0 || (n == 1 && y[0].is_zero()) || u.iter().rposition(|a| !a.is_zero())? + 1 != n {
        return None;
    }
    let derivative_coeff = |k: usize| &y[k] * BigRational::from_integer(k.into());
    let q = &u[n - 1] / derivative_coeff(n);
    (0..n)
        .all(|k| u[k] == &q * derivative_coeff(k + 1))
        .then_some(q)
}

#[cfg(test)]
mod tests {
    use super::*;
    use bela_parsing::sympy::parse_expr;

    #[test]
    fn exact_linear_remainders_do_not_infer_coefficient_fields() {
        bela_engine::install_all();
        let c = Context::new();
        let x = c.symbol("x");
        for (p, divisor, expected) in [
            ("(a+b*x)**2", "c+d*x", "(a-b*c/d)**2"),
            ("x**3+2*x+1", "x-2", "13"),
            ("a*x**2+b*x+c", "3*x+2", "4*a/9-2*b/3+c"),
            ("A/(a+b)**4+B*x", "x**2+1", "A/(a+b)**4+B*x"),
        ] {
            let parse = |s| parse_expr(&c, s).unwrap();
            let actual = simple_remainder(&c, &parse(p), &parse(divisor), &x)
                .unwrap()
                .unwrap();
            assert_eq!(actual, parse(expected), "{p} mod {divisor}");
        }
    }

    #[test]
    fn noncommutative_inputs_keep_the_existing_validation_path() {
        bela_engine::install_all();
        let c = Context::new();
        let x = c.symbol("x");
        let nc = c
            .symbol_with("A", &[(bela_core::assume::Fact::Commutative, false)])
            .unwrap();
        assert!(simple_remainder(&c, &nc, &x, &x).unwrap().is_none());
        assert!(simple_remainder(&c, &x, &nc, &nc).unwrap().is_none());
    }

    #[test]
    fn a_vanishing_leading_coefficient_cannot_justify_a_degree_shortcut() {
        bela_engine::install_all();
        let c = Context::new();
        let x = c.symbol("x");
        let divisor = parse_expr(&c, "((a**2-b**2)/(a-b)-a-b)*x**2+x").unwrap();
        let result = simple_remainder(&c, &x, &divisor, &x).unwrap();
        assert!(result.is_none_or(|r| r.is_zero()));
    }

    #[test]
    fn linear_coprimality_requires_an_exact_counterexample() {
        bela_engine::install_all();
        let c = Context::new();
        let x = c.symbol("x");
        for (p, q, expected) in [
            ("(a+b*x)**2", "c+d*x", true),
            ("c+d*x", "(a+b*x)**2", true),
            ("(a+b*x)**2", "a+b*x", false),
            ("0", "a+b*x", false),
            ("sin(x)", "a+b*x", false),
        ] {
            assert_eq!(
                coprime_linear(
                    &c,
                    &parse_expr(&c, p).unwrap(),
                    &parse_expr(&c, q).unwrap(),
                    &x
                )
                .unwrap(),
                expected
            );
        }
    }

    #[test]
    fn nonpolynomials_and_nonlinear_division_keep_the_existing_path() {
        bela_engine::install_all();
        let c = Context::new();
        let x = c.symbol("x");
        for (p, divisor) in [
            ("exp(x)", "x+1"),
            ("1/x", "x+1"),
            ("x**3", "x**2+1"),
            ("x", "0"),
        ] {
            assert!(
                simple_remainder(
                    &c,
                    &parse_expr(&c, p).unwrap(),
                    &parse_expr(&c, divisor).unwrap(),
                    &x
                )
                .unwrap()
                .is_none()
            );
        }
    }
}
