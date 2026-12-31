use super::product::Products;
use super::steps::{self, Roots, Step};
use super::*;
use crate::tests::{context, integrated, parse};

/// The value of `e` as a pair, with its symbols replaced in turn.
fn value(c: &Context, e: &Expr, at: &[(Expr, Expr)]) -> Option<(f64, f64)> {
    let e = at.iter().fold(e.clone(), |e, (s, v)| c.xreplace1(&e, s, v));
    let z = bela_core::numeric::complex_value_evalf(c, &e)?;
    z.is_finite().then_some((z.re, z.im))
}

/// Every new variable gives the same integrand, with the factor of its step, to
/// the left of the branch points, to the right, and off the real line; also for
/// negative parameters.
#[test]
fn a_new_variable_is_exact() {
    let c = context();
    let x = c.symbol("x");
    let numbers = |list: &[&str]| list.iter().map(|v| parse(&c, v)).collect::<Vec<_>>();
    let parameters = numbers(&["a", "b", "d", "n"]);
    let choices = [["7/5", "3/4", "5/3", "3/2"], ["-6/5", "4/7", "-3/8", "5/7"]];
    let points = numbers(&[
        "-37/10",
        "-5/12",
        "3/11",
        "29/6",
        "2/3 + 5*I/7",
        "-9/4 - I/3",
    ]);
    for f in [
        "sqrt(x + sqrt(x**2 + 1))/(x + 3)",
        "sqrt(a + sqrt(b*x**2 + a**2))/x**2",
        "x**3*(d + sqrt(x**2 + x*b))**(1/3)",
        "sqrt(x**2 + sqrt(x**4 + 1))/x**5",
        "sqrt(b*x**2 + d*sqrt(a + b**2*x**4/d**2))",
        "(x + (x**2 - 3*x + 2)**(3/2))**(1/4)",
        "sqrt(1 + ((x + a)/(x - b))**(2/3))",
        "x**(2*n - 1)*(d + sqrt(a + b*x**n))**(5/2)",
        "sqrt(b*x**2 - x*sqrt(x**2 - a*x))/x**3",
        "(3*x**2 - 12)**(1/3)/sqrt(2 - sqrt(4 - x**2))",
    ] {
        let products = Products { c: &c, t: &x };
        let start = products.of(&parse(&c, f), false).unwrap();
        let e = products.expression(&start);
        let roots = Roots::of(&e, &x).unwrap();
        assert!(roots.nested, "{f}");
        let steps = steps::steps(&products, &start, Some(&roots));
        assert!(!steps.is_empty(), "{f}");
        let start = Product {
            turns: vec![],
            ..start
        };
        let mut compared = 0;
        for step in steps::steps(&products, &start, Some(&roots)) {
            let Step {
                s,
                integrand,
                back,
                root,
            } = step;
            let turn = products.turns(&integrand);
            let g = products.expression(&integrand);
            let slope = bela_core::diff::diff(&back, &x).unwrap();
            let mut new = c.mul_(vec![turn, c.xreplace1(&g, &s, &back), slope]);
            if let Some((symbol, root)) = root {
                new = c.xreplace1(&new, &symbol, &root);
            }
            for values in choices {
                let values = values.map(|v| parse(&c, v));
                let mut at: Vec<_> = parameters.iter().cloned().zip(values).collect();
                for point in &points {
                    at.push((x.clone(), point.clone()));
                    if let (Some(p), Some(q)) = (value(&c, &e, &at), value(&c, &new, &at)) {
                        let gap = (p.0 - q.0).hypot(p.1 - q.1);
                        assert!(gap <= 1e-9 * p.0.hypot(p.1), "{f} by {back} at {at:?}");
                        compared += 1;
                    }
                    at.pop();
                }
            }
        }
        assert!(compared >= 8, "{f}: {compared}");
    }
}

/// Without any rules: what is left has one root, or none.
#[test]
fn nested_roots_are_integrated() {
    let c = context();
    for f in [
        "sqrt(x + sqrt(x**2 + 1))/x",
        "sqrt(1 + sqrt(x + 1))",
        "sqrt(x**2 + sqrt(x**4 + 1))/x**3",
        "x/(x + sqrt(x + sqrt(x**2 + 1)))",
        "sqrt(1 + sqrt(x + sqrt(x**2 + 1)))/sqrt(x**2 + 1)",
    ] {
        integrated(&c, f);
    }
}

/// The integrand is on a cut for each `x < -1`, where the answer must not be that
/// of the other side.
#[test]
fn an_integrand_on_a_cut() {
    let c = context();
    let x = c.symbol("x");
    let f = parse(&c, "sqrt(x*sqrt(x**2 - 1) - x**2 + 1)");
    let found = super::antiderivative(&c, &f, &x).unwrap().primitive;
    let slope = bela_core::diff::diff(&found, &x).unwrap();
    for point in ["-16/13", "-3", "-11/10", "1/3", "7/3"] {
        let at = [(x.clone(), parse(&c, point))];
        let (p, q) = (value(&c, &f, &at).unwrap(), value(&c, &slope, &at).unwrap());
        assert!((p.0 - q.0).hypot(p.1 - q.1) < 1e-9, "{point}");
    }
}

/// Only the integrand's own roots are in the factor that puts signs right.
#[test]
fn an_even_integrand() {
    let c = context();
    let found = integrated(&c, "sqrt(sqrt(x**2 + 1) + 1)/(x**2*sqrt(x**2 + 1))");
    assert!(found.to_string().len() < 200, "{found}");
}

/// These go on to other methods, and soon.
#[test]
fn other_integrands_are_left_alone() {
    let c = context();
    let x = c.symbol("x");
    for f in [
        "1/(x**4 + x + 1)",
        "sqrt(x**3 + x + sqrt(x**5 + 1))",
        "sqrt(x + sqrt(x**2 + sin(x)))",
        "(x**4 - 1)*sqrt(1 + sqrt(x + 1))/(x**4 + 1)",
    ] {
        assert!(
            super::antiderivative(&c, &parse(&c, f), &x).is_none(),
            "{f}"
        );
    }
}
