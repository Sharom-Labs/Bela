//! Integrals with undefined functions of `x` and their derivatives, by the
//! substitution of a product of powers of them: with `u = f(x)*g(x)`,
//! `(f(x)*g'(x) + g(x)*f'(x))/(a + b*f(x)**2*g(x)**2)` is `u'/(a + b*u**2)`.
//!
//! Every function and every derivative is a variable, whose derivative is the
//! next one. `u' = u*(e_1*y_1'/y_1 + e_2*y_2'/y_2 + ...)` for the product `u` of
//! the `y_i**e_i`, so a sum in the integrand with the terms `e_i*m*y_i'/y_i`, for
//! one monomial `m`, tells the exponents.
use crate::assume::Fact;
use crate::error::Result;
use crate::expr::{Compound, Context, Expr, Node};
use crate::hash::ExprMap;
#[allow(unused_imports)]
use crate::prelude::*;
use crate::rule_based::verify::same_value;

/// No more functions and derivatives than this, and no larger exponents.
const VARIABLES: usize = 8;
const LARGEST: i64 = 60;

/// `y`, a function or a derivative of it, `order` times differentiated; `x`
/// itself has no function.
struct Variable {
    function: Option<Expr>,
    order: Expr,
    symbol: Expr,
    value: Expr,
}

fn reciprocal(c: &Context, e: &Expr) -> Expr {
    c.pow_(e, &c.int(-1))
}

/// The derivative of an undefined function, or the function: with its order.
fn as_derivative(c: &Context, e: &Expr, x: &Expr) -> Option<(Expr, Expr)> {
    let of_x = |f: &Expr| matches!(f.node(), Node::Apply(_, a) if a.len() == 1 && a[0] == *x);
    match e.node() {
        Node::Apply(..) if of_x(e) => Some((e.clone(), c.zero())),
        Node::Compound(Compound::Derivative, args) if args.len() == 2 && of_x(&args[0]) => {
            let [variable, order] = args[1].args() else {
                return None;
            };
            (variable == x).then(|| (args[0].clone(), order.clone()))
        }
        _ => None,
    }
}

/// The functions and derivatives in `e`, and `x`; `None` if there are none, or
/// other ones that depend on `x`.
fn variables(c: &Context, e: &Expr, x: &Expr) -> Option<Vec<Variable>> {
    let mut found: Vec<Variable> = vec![];
    let mut open = vec![e.clone()];
    while let Some(e) = open.pop() {
        if e == *x || !crate::has(&e, x) {
            continue;
        }
        let Some((function, order)) = as_derivative(c, &e, x) else {
            if matches!(e.node(), Node::Apply(..) | Node::Compound(..)) {
                return None;
            }
            open.extend(e.args().iter().cloned());
            continue;
        };
        if found.iter().any(|v| v.value == e) {
            continue;
        }
        if found.len() == VARIABLES {
            return None;
        }
        found.push(Variable {
            function: Some(function),
            order,
            symbol: c.dummy(None, &[], None).ok()?,
            value: e,
        });
    }
    if found.is_empty() {
        return None;
    }
    // In an order that doesn't depend on the numbers of the symbols.
    found.sort_by_cached_key(|v| crate::order::sort_key(&v.value));
    found.push(Variable {
        function: None,
        order: c.zero(),
        symbol: x.clone(),
        value: x.clone(),
    });
    Some(found)
}

/// The derivative of each variable, `None` where the integrand hasn't it.
fn derivatives(c: &Context, variables: &[Variable]) -> Vec<Option<Expr>> {
    let one = c.one();
    let next = |v: &Variable| {
        if v.function.is_none() {
            return Some(one.clone());
        }
        let higher = |w: &&Variable| {
            w.function == v.function && c.expand(&c.sub_(&w.order, &v.order)) == Ok(one.clone())
        };
        variables.iter().find(higher).map(|w| w.symbol.clone())
    };
    variables.iter().map(next).collect()
}

/// `u` as exponents of the variables, and `m*s` where `sum` is `m*s*u'/u`.
fn substitution(
    c: &Context,
    sum: &Expr,
    variables: &[Variable],
    next: &[Option<Expr>],
) -> Option<(Vec<i64>, Expr)> {
    let symbols: Vec<Expr> = variables.iter().map(|v| v.symbol.clone()).collect();
    // `term*y/y'` for each variable, as a constant and a monomial.
    let ways = |term: &Expr| -> Vec<(usize, Expr, Expr)> {
        let quotients = next.iter().enumerate().filter_map(|(i, d)| {
            let d = d.as_ref()?;
            if !d.is_one() && !crate::has(term, d) {
                return None;
            }
            let quotient = c.mul_(vec![term.clone(), symbols[i].clone(), reciprocal(c, d)]);
            let (constant, monomial) = c.as_independent_syms(&quotient, &symbols);
            Some((i, constant, monomial))
        });
        quotients.collect()
    };
    let terms = match sum.node() {
        Node::Add(terms) => terms.to_vec(),
        _ => vec![sum.clone()],
    };
    let (first, rest) = terms.split_first()?;
    ways(first).into_iter().find_map(|(i, constant, monomial)| {
        let mut exponents: Vec<Option<Expr>> = vec![None; variables.len()];
        exponents[i] = Some(c.one());
        for term in rest {
            let (j, other, _) = ways(term)
                .into_iter()
                .find(|(j, _, m)| exponents[*j].is_none() && *m == monomial)?;
            exponents[j] = Some(c.div_(&other, &constant));
        }
        // The smallest integers with these ratios.
        let mut ratios = vec![];
        for e in &exponents {
            let ratio = match e {
                Some(e) => e.as_number().filter(|n| n.is_exact())?.to_big_rational()?,
                None => num_rational::BigRational::from_integer(0.into()),
            };
            let small =
                |n: &num_bigint::BigInt| i64::try_from(n).ok().filter(|n| n.abs() <= LARGEST);
            ratios.push((small(ratio.numer())?, small(ratio.denom())?));
        }
        let common = ratios.iter().try_fold(1_i64, |l, (_, d)| {
            let l = num_integer::lcm(l, *d);
            (l <= LARGEST).then_some(l)
        })?;
        let scaled: Vec<i64> = ratios.iter().map(|(n, d)| n * (common / d)).collect();
        // `x` alone is no substitution.
        let functions = &scaled[..scaled.len() - 1];
        if functions.iter().all(|e| *e == 0) {
            return None;
        }
        let factor = c.mul_(vec![constant, monomial, reciprocal(c, &c.int(common))]);
        Some((scaled, factor))
    })
}

/// The integral of `f` by such a substitution, `None` where there is none or
/// `integral(g, u)`, that of the function of `u`, stays open.
pub(crate) fn integrate(
    c: &Context,
    f: &Expr,
    x: &Expr,
    integral: impl Fn(&Expr, &Expr) -> Result<Expr>,
) -> Option<Expr> {
    if !crate::has_node(f, |n| matches!(n.node(), Node::Apply(..))) {
        return None;
    }
    let variables = variables(c, f, x)?;
    let next = derivatives(c, &variables);
    let to_symbols: ExprMap<Expr> = variables
        .iter()
        .map(|v| (v.value.clone(), v.symbol.clone()))
        .collect();
    let integrand = c.xreplace_one(f, &to_symbols);
    let factors = match integrand.node() {
        Node::Mul(factors) => factors.to_vec(),
        _ => vec![integrand.clone()],
    };
    for sum in &factors {
        let linear = matches!(sum.node(), Node::Add(_)) || next.iter().flatten().any(|d| d == sum);
        if !linear {
            continue;
        }
        let Some((exponents, factor)) = substitution(c, sum, &variables, &next) else {
            continue;
        };
        let powers = variables.iter().zip(&exponents);
        let u = c.mul_(powers.map(|(v, e)| c.pow_(&v.symbol, &c.int(*e))).collect());
        // `f` is `outer*u'`.
        let others = factors.iter().filter(|g| *g != sum).cloned();
        let outer = c.mul_(others.chain([factor, reciprocal(c, &u)]).collect());
        // The function of `u`, from the values where all other variables are 1.
        let (kept, power) = exponents
            .iter()
            .enumerate()
            .filter(|(_, e)| **e != 0)
            .min_by_key(|(_, e)| e.abs())?;
        let positive = c.dummy(Some("u"), &[(Fact::Positive, true)], None).ok()?;
        let root = c.pow_(&positive, &reciprocal(c, &c.int(*power)));
        let at: ExprMap<Expr> = variables
            .iter()
            .enumerate()
            .map(|(i, v)| {
                let value = if i == kept { root.clone() } else { c.one() };
                (v.symbol.clone(), value)
            })
            .collect();
        let of_u = c.powsimp_e(&c.xreplace_one(&outer, &at));
        let variable = c.dummy(Some("u"), &[], None).ok()?;
        let of_u = c.xreplace1(&of_u, &positive, &variable);
        if crate::build::take_pending_error().is_some()
            || !same_value(c, &outer, &c.xreplace1(&of_u, &variable, &u))
        {
            continue;
        }
        let Ok(found) = integral(&of_u, &variable) else {
            let _ = crate::build::take_pending_error();
            continue;
        };
        if crate::has_integral(&found) {
            continue;
        }
        let back: ExprMap<Expr> = variables
            .iter()
            .map(|v| (v.symbol.clone(), v.value.clone()))
            .collect();
        let answer = c.xreplace1(&found, &variable, &c.xreplace_one(&u, &back));
        if crate::build::take_pending_error().is_none() {
            return Some(answer);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(f: &str) -> Option<String> {
        let c = Context::new();
        crate::test_support::install_subsystems();
        let x = c.symbol("x");
        let f = bela_parsing::sympy::parse_expr(&c, f).unwrap();
        integrate(&c, &f, &x, |g, u| crate::integrate(&c, g, &[u.clone()])).map(|e| e.to_string())
    }

    /// The first two are from the tests of integration by Nasser M. Abbasi,
    /// 12000.org, with other functions of `u`.
    #[test]
    fn a_product_of_functions_and_derivatives_is_the_variable() {
        let (f1, g1) = ("Derivative(f(x), x)", "Derivative(g(x), x)");
        for (f, answer) in [
            (
                format!("(g(x)*{f1} + f(x)*{g1})*f(x)**2*g(x)**2"),
                "f(x)**3*g(x)**3/3",
            ),
            (
                format!("g(x)**2*{f1}*(3*{g1}*{f1} + 2*g(x)*Derivative(f(x), x, x))"),
                "g(x)**3*Derivative(f(x), x)**2",
            ),
            (format!("(f(x) + x*{f1})*x*f(x)"), "x**2*f(x)**2/2"),
            (format!("{f1}*f(x)**2"), "f(x)**3/3"),
            (format!("(g(x)*{f1} - f(x)*{g1})/g(x)**2"), "f(x)/g(x)"),
        ] {
            assert_eq!(found(&f).as_deref(), Some(answer), "{f}");
        }
    }

    #[test]
    fn integrate_tries_it() {
        let c = Context::new();
        crate::test_support::install_subsystems();
        let parse = |s: &str| bela_parsing::sympy::parse_expr(&c, s).unwrap();
        let x = c.symbol("x");
        let f =
            parse("(g(x)*Derivative(f(x), x) + f(x)*Derivative(g(x), x))/(4 + f(x)**2*g(x)**2)");
        let answer = crate::integrate(&c, &f, std::slice::from_ref(&x)).unwrap();
        assert_eq!(answer, parse("atan(f(x)*g(x)/2)/2"));
        // No derivative of the product: the integral stays.
        let f = parse("(g(x)*Derivative(f(x), x) - f(x)*Derivative(g(x), x))/(4 + f(x)**2)");
        let answer = crate::integrate(&c, &f, &[x]).unwrap();
        assert!(crate::has_integral(&answer), "{answer}");
    }

    /// From the same tests, with the derivatives of order `m` and `m + 1`.
    #[test]
    fn a_derivative_of_symbolic_order_is_a_factor() {
        let c = Context::new();
        crate::test_support::install_subsystems();
        let parse = |s: &str| bela_parsing::sympy::parse_expr(&c, s).unwrap();
        let x = c.symbol("x");
        let mut orders: ExprMap<Expr> = ExprMap::default();
        for (name, order) in [("p(x)", "m"), ("q(x)", "m + 1")] {
            let order = (x.clone(), parse(order));
            let derivative = c.derivative(&parse("f(x)"), &[order], false).unwrap();
            orders.insert(parse(name), derivative);
        }
        let f = "g(x)**2*p(x)*(3*Derivative(g(x), x)*p(x) + 2*g(x)*q(x))/(4 + g(x)**6*p(x)**4)";
        let [f, answer] =
            [f, "atan(g(x)**3*p(x)**2/2)/2"].map(|e| c.xreplace_one(&parse(e), &orders));
        assert_eq!(crate::integrate(&c, &f, &[x]).unwrap(), answer);
    }

    #[test]
    fn no_product_is_the_variable() {
        for f in [
            "f(x)*g(x)",
            "f(x)*Derivative(g(x), x)",
            "f(x)*Derivative(g(x), x) + 2*g(x)*Derivative(f(x), x)",
            "Derivative(f(x), x)*sin(x)*f(x)",
            "f(x**2)*x",
        ] {
            assert_eq!(found(f), None, "{f}");
        }
    }
}
