//! Symbolic equations reduced to compiled first-order systems.
use bela_core::function::FunctionHead;
use bela_core::{Context, Expr};
use bela_ode_numeric::{Condition, Options, reduce, solve};

struct Setup {
    c: Context,
    t: Expr,
}

impl Setup {
    fn new() -> Self {
        // Expression construction uses the simplification kernel hooks.
        bela_simplify::install();
        let c = Context::new();
        let t = c.symbol("t");
        Self { c, t }
    }
    fn head(&self, name: &str) -> FunctionHead {
        FunctionHead::undefined(name, &[]).unwrap()
    }
    fn apply(&self, f: &FunctionHead) -> Expr {
        self.c.apply(f, std::slice::from_ref(&self.t)).unwrap()
    }
    fn d(&self, e: &Expr, n: i64) -> Expr {
        self.c
            .derivative(e, &[(self.t.clone(), self.c.integer(n))], true)
            .unwrap()
    }
}

#[test]
fn second_order_equation_becomes_two_states() {
    let s = Setup::new();
    let f = s.head("f");
    let ft = s.apply(&f);
    // f'' + 4 f = 0, f(0) = 0, f'(0) = 2: f = sin(2t).
    let four_f = s.c.mul([s.c.integer(4), ft.clone()]).unwrap();
    let eq = s.c.add([s.d(&ft, 2), four_f]).unwrap();
    let reduced = reduce(&[eq], std::slice::from_ref(&f)).unwrap();
    assert_eq!(reduced.orders, vec![2]);
    assert_eq!(reduced.variable, s.t);
    let sol = solve(&reduced.rhs(), 0.0, 3.0, &[0.0, 2.0], Options::default()).unwrap();
    for i in 0..=30 {
        let t = 0.1 * f64::from(i);
        let y = sol.evaluate(t).unwrap();
        assert!((y[0] - (2.0 * t).sin()).abs() <= sol.error_estimate[0]);
        assert!((y[1] - 2.0 * (2.0 * t).cos()).abs() <= sol.error_estimate[1]);
    }
    let highest = reduced.highest(1.0, &sol.evaluate(1.0).unwrap()).unwrap();
    assert!((highest[0] + 4.0 * 2f64.sin()).abs() < 1e-6);
}

#[test]
fn condition_keys_name_an_unknown_and_order() {
    let s = Setup::new();
    let f = s.head("f");
    let ft = s.apply(&f);
    let zero = s.c.integer(0);
    let value = s.c.apply(&f, std::slice::from_ref(&zero)).unwrap();
    let c = Condition::parse(&value, std::slice::from_ref(&f)).unwrap();
    assert_eq!((c.unknown, c.order), (0, 0));
    assert!(Condition::parse(&ft, &[s.head("g")]).is_err());
}

#[test]
fn equations_not_linear_in_the_highest_derivative_are_rejected() {
    let s = Setup::new();
    let f = s.head("f");
    let ft = s.apply(&f);
    let square = s.c.mul([s.d(&ft, 1), s.d(&ft, 1)]).unwrap();
    let eq = s.c.sub(&square, &ft).unwrap();
    let message = reduce(&[eq], &[f]).err().unwrap().to_string();
    assert!(
        message.contains("linear in the highest derivatives"),
        "{message}"
    );
}

/// A right-hand side with a narrow peak at t = 1/2 that the steps the flat
/// stretches allow jump over, in each form the reduction compiles.
#[test]
fn narrow_peaks_are_not_stepped_over() {
    let s = Setup::new();
    let c = &s.c;
    let (f, g) = (s.head("f"), s.head("g"));
    let (ft, gt) = (s.apply(&f), s.apply(&g));
    // (1 - (2 t - 1)²)^N: a polynomial, with the integral
    // √(π/N)/2 (1 - 3/(8N) + O(1/N²)) over [0, 1].
    let n = 1e6;
    let twice = c.mul([c.integer(2), s.t.clone()]).unwrap();
    let square = c.pow(&c.sub(&twice, &c.one()).unwrap(), &c.integer(2));
    let hump = c.sub(&c.one(), &square.unwrap()).unwrap();
    let peak = c.pow(&hump, &c.integer(1_000_000)).unwrap();
    let total = 0.5 * (std::f64::consts::PI / n).sqrt() * (1.0 - 0.375 / n);
    let end = |equations: &[Expr], unknowns: &[FunctionHead], start: &[f64]| {
        let reduced = reduce(equations, unknowns).unwrap();
        let s = solve(&reduced.rhs(), 0.0, 1.0, start, Options::default()).unwrap();
        (s.evaluate(1.0).unwrap(), s.error_estimate)
    };
    let close = |(value, estimate): (f64, f64), exact: f64| {
        let error = (value - exact).abs();
        assert!(error <= estimate && estimate < 1e-6, "{error} {estimate}");
    };
    // f' = peak
    let equation = c.sub(&s.d(&ft, 1), &peak).unwrap();
    let (y, e) = end(&[equation], std::slice::from_ref(&f), &[0.0]);
    close((y[0], e[0]), total);
    // f'' = peak: by symmetry f(1) is half of f'(1).
    let equation = c.sub(&s.d(&ft, 2), &peak).unwrap();
    let (y, e) = end(&[equation], std::slice::from_ref(&f), &[0.0, 0.0]);
    close((y[0], e[0]), 0.5 * total);
    close((y[1], e[1]), total);
    // f' + g' = peak, f' - g' = 1
    let (df, dg) = (s.d(&ft, 1), s.d(&gt, 1));
    let sum = c.add([df.clone(), dg.clone(), c.neg(&peak).unwrap()]);
    let difference = c.add([df, c.neg(&dg).unwrap(), c.integer(-1)]);
    let equations = [sum.unwrap(), difference.unwrap()];
    let (y, e) = end(&equations, &[f, g], &[0.0, 0.0]);
    close((y[0], e[0]), 0.5 * (total + 1.0));
    close((y[1], e[1]), 0.5 * (total - 1.0));
}
