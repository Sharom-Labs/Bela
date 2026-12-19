use proptest::prelude::*;
use bela_ball::{Ball, Dyadic};
use bela_ball_eval::evaluate_at_point;

use super::*;

fn positive(c: &Context, name: &str) -> Expr {
    c.symbol_with(name, &[(Fact::Positive, true)]).unwrap()
}

/// Whether `answer' - f` is certified to vanish (within 2**-80) at the
/// point, all symbols bound to the given values.
fn derivative_agrees(
    c: &Context,
    x: &Expr,
    f: &Expr,
    answer: &Expr,
    at: &[(Expr, Dyadic)],
) -> bool {
    let residual = c.sub_(&c.diff1(answer, x).unwrap(), f);
    let Ok(error) = evaluate_at_point(&residual, at, 192) else {
        return false;
    };
    let eps = Ball::new(
        Dyadic::integer(0).unwrap(),
        Dyadic::new(1_i64.into(), -80).unwrap(),
    )
    .unwrap();
    eps.contains(&error).unwrap()
}

/// A product of powers of `symbols` with the given exponents.
fn monomial(c: &Context, symbols: &[Expr], exponents: &[i64]) -> Expr {
    c.mul_(
        symbols
            .iter()
            .zip(exponents)
            .map(|(s, k)| c.pow_(s, &c.int(*k)))
            .collect(),
    )
}

/// An integrand with ten constant symbols in four blocks:
/// `3*k**2*E/(pi*w**3)*(h*z/(k*c) + T)**(m*p)*(u + g*(rho*w/(2*k))**p*z)`.
fn many_constants(c: &Context) -> (Expr, Expr, Vec<Expr>) {
    let s: Vec<Expr> = ["k", "E", "w", "u", "g", "rho", "p", "h", "c", "T"]
        .iter()
        .map(|n| positive(c, n))
        .collect();
    let [k, e, w, u, g, rho, p, h, cc, t] = s.clone().try_into().unwrap();
    let m = c.symbol_with("m", &[(Fact::Real, true)]).unwrap();
    let z = c.symbol("z");
    let scale = c.mul_(vec![
        c.int(3),
        c.pow_(&k, &c.int(2)),
        e,
        c.pow_(&c.pi(), &c.int(-1)),
        c.pow_(&w, &c.int(-3)),
    ]);
    let ratio = c.mul_(vec![
        rho,
        w,
        c.pow_(&c.mul_(vec![c.int(2), k.clone()]), &c.int(-1)),
    ]);
    let inner = c.add_(vec![
        c.mul_(vec![h, z.clone(), c.pow_(&c.mul_(vec![k, cc]), &c.int(-1))]),
        t,
    ]);
    let f = c.mul_(vec![
        scale,
        c.pow_(&inner, &c.mul_(vec![m.clone(), p.clone()])),
        c.add_(vec![u, c.mul_(vec![g, c.pow_(&ratio, &p), z.clone()])]),
    ]);
    let mut all = s;
    all.push(m);
    (f, z, all)
}

fn point(symbols: &[Expr], x: &Expr, at: i64) -> Vec<(Expr, Dyadic)> {
    let mut p: Vec<(Expr, Dyadic)> = symbols
        .iter()
        .enumerate()
        .map(|(k, s)| {
            (
                s.clone(),
                Dyadic::new((2 * k as i64 + 9).into(), -3).unwrap(),
            )
        })
        .collect();
    p.push((x.clone(), Dyadic::new(at.into(), -2).unwrap()));
    p
}

#[test]
fn many_constants_collapse() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let (f, z, symbols) = many_constants(&c);
    let collapsed = collapse(&c, &f, &z, &[]).unwrap().expect("collapses");
    // At least three of the eleven constants go (u and T stay as they are).
    let constants = |e: &Expr| c.free_symbols(e).len() - 1;
    assert!(constants(&collapsed.integrand) + 3 <= constants(&f));
    assert!(
        c.free_symbols(&collapsed.integrand)
            .contains(&positive(&c, "u"))
    );
    assert_eq!(c.xreplace_one(&collapsed.integrand, &collapsed.back), f);
    let answer = crate::integrate(&c, &f, std::slice::from_ref(&z)).unwrap();
    assert!(!crate::has_integral(&answer), "{answer}");
    for at in [3, 7] {
        assert!(
            derivative_agrees(&c, &z, &f, &answer, &point(&symbols, &z, at)),
            "{answer}"
        );
    }
}

#[test]
fn definite_integral_is_the_antiderivative_difference() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let (f, z, mut symbols) = many_constants(&c);
    let l = positive(&c, "L");
    let limit = c.tuple_(vec![z.clone(), c.int(0), l.clone()]);
    let value = crate::integrate(&c, &f, &[limit]).unwrap();
    assert!(!crate::has_integral(&value), "{value}");
    // d/dL of the value is the integrand at L.
    let at_l = c.xreplace1(&f, &z, &l);
    symbols.push(z.clone());
    assert!(derivative_agrees(
        &c,
        &l,
        &at_l,
        &value,
        &point(&symbols, &l, 5)
    ));
    // At L = 0 the value vanishes.
    let at_zero = c.xreplace1(&value, &l, &c.int(0));
    assert!(derivative_agrees(
        &c,
        &z,
        &c.zero(),
        &at_zero,
        &point(&symbols, &z, 1)
    ));
}

// Every symbol of each block also occurs in the other block: no private
// symbol, so no collapse.
#[test]
fn dependent_or_secretly_constant_blocks_are_not_collapsed() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let [a, b, d, e, g] = ["a", "b", "d", "e", "g"].map(|n| c.symbol(n));
    let x = c.symbol("x");
    // (a + b)**2*d*e*g and -(a**2 + 2*a*b + b**2)*d*e*g: one is minus the
    // other, and neither has a symbol of its own.
    let sum = c.add_(vec![a.clone(), b.clone()]);
    let square = c.pow_(&sum, &c.int(2));
    let expanded = c.expand(&square).unwrap();
    let rest = [d.clone(), e.clone(), g.clone()];
    let first = c.mul_([vec![square], rest.to_vec()].concat());
    let second = c.mul_([vec![c.int(-1), expanded], rest.to_vec()].concat());
    let f = c.add_(vec![
        c.func_(Func::Exp, vec![c.mul_(vec![first, x.clone()])]),
        c.func_(Func::Exp, vec![c.mul_(vec![second, x.clone()])]),
    ]);
    assert!(collapse(&c, &f, &x, &[]).unwrap().is_none());
    // A block that is the constant 4 written as a sum of
    // (s + 1)**2 - s**2 - 2*s for four symbols s.
    let four = c.add_(
        [a, b, d, e]
            .iter()
            .flat_map(|s| {
                [
                    c.pow_(&c.add_(vec![s.clone(), c.one()]), &c.int(2)),
                    c.mul_(vec![c.int(-1), c.pow_(s, &c.int(2))]),
                    c.mul_(vec![c.int(-2), s.clone()]),
                ]
            })
            .collect(),
    );
    let power = c.pow_(&x, &four);
    assert!(collapse(&c, &power, &x, &[]).unwrap().is_none());
}

#[test]
fn a_block_that_shares_a_symbol_with_a_limit_is_not_collapsed() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let [a, b, d, e] = ["a", "b", "d", "e"].map(|n| positive(&c, n));
    let x = c.symbol("x");
    // 1/(x - a*b*d*e), integrated up to a*b*d*e: no private symbol.
    let pole = c.mul_(vec![a.clone(), b.clone(), d.clone(), e.clone()]);
    let f = c.pow_(&c.sub_(&x, &pole), &c.int(-1));
    assert!(
        collapse(&c, &f, &x, &[c.zero(), pole.clone()])
            .unwrap()
            .is_none()
    );
    // Up to another end the block is a constant of its own.
    assert!(
        collapse(&c, &f, &x, &[c.zero(), c.one()])
            .unwrap()
            .is_some()
    );
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 12,
        rng_seed: proptest::test_runner::RngSeed::Fixed(0x737),
        ..ProptestConfig::default()
    })]

    // Generated integrands with many positive constants: whenever the
    // collapse applies, the result differentiates back to the integrand.
    #[test]
    fn collapsed_antiderivatives_differentiate_to_the_integrand(
        ka in prop::collection::vec(-2_i64..3, 3),
        kb in prop::collection::vec(-2_i64..3, 3),
        kc in prop::collection::vec(-2_i64..3, 2),
        power in 0_u8..4,
        shape in 0_u8..4,
    ) {
        crate::test_support::install_subsystems();
        let c = Context::new();
        let s: Vec<Expr> = ["a", "b", "d", "e", "g", "h", "k", "m"]
            .iter()
            .map(|n| positive(&c, n))
            .collect();
        let x = c.symbol("x");
        let a_ = c.mul_(vec![s[0].clone(), monomial(&c, &s[1..3], &ka[1..])]);
        let b_ = c.mul_(vec![s[3].clone(), monomial(&c, &s[4..6], &kb[1..])]);
        let k_ = c.mul_(vec![s[6].clone(), monomial(&c, &[s[1].clone()], &kc[1..])]);
        let linear = c.add_(vec![c.mul_(vec![a_.clone(), x.clone()]), s[7].clone()]);
        let exponent = match power {
            0 => c.int(2),
            1 => c.int(-1),
            2 => c.int(-2),
            _ => c.rational(1, 2).unwrap(),
        };
        let f = match shape {
            0 => c.mul_(vec![k_.clone(), c.pow_(&linear, &exponent)]),
            1 => c.mul_(vec![k_.clone(), c.func_(Func::Exp, vec![c.mul_(vec![b_.clone(), x.clone()])])]),
            2 => c.mul_(vec![k_.clone(), x.clone(), c.func_(Func::Sin, vec![c.mul_(vec![a_.clone(), x.clone()])])]),
            _ => c.mul_(vec![k_.clone(), c.pow_(&linear, &exponent), c.add_(vec![b_.clone(), x.clone()])]),
        };
        if collapse(&c, &f, &x, &[]).unwrap().is_some() {
            let answer = crate::integrate(&c, &f, std::slice::from_ref(&x)).unwrap();
            prop_assert!(!crate::has_integral(&answer), "{} -> {}", f, answer);
            for at in [3, 9] {
                prop_assert!(
                    derivative_agrees(&c, &x, &f, &answer, &point(&s, &x, at)),
                    "{} -> {}", f, answer
                );
            }
        }
    }
}

/// Whether `e` has a Dummy symbol anywhere (conditions and held integrals
/// included).
fn has_dummy(e: &Expr) -> bool {
    crate::traverse::post_order(std::slice::from_ref(e))
        .iter()
        .any(|n| matches!(n.node(), Node::Symbol(s) if s.dummy_index().is_some()))
}

#[test]
fn no_fresh_constant_reaches_the_answer() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let (f, z, _) = many_constants(&c);
    let l = positive(&c, "L");
    let definite = c.tuple_(vec![z.clone(), c.int(0), l]);
    for limit in [z.clone(), definite] {
        let answer = crate::integrate(&c, &f, &[limit]).unwrap();
        assert!(!has_dummy(&answer), "{answer}");
    }
    // A collapsed integral that stays unevaluated falls back to the
    // ordinary path, whose held integral has the original constants.
    let s: Vec<Expr> = ["a", "b", "d", "e", "g", "h"]
        .iter()
        .map(|n| positive(&c, n))
        .collect();
    let x = c.symbol("x");
    let k = c.mul_(s[..3].to_vec());
    let rate = c.mul_(s[3..].to_vec());
    let held = c.mul_(vec![k, c.pow_(&x, &c.mul_(vec![rate, x.clone()]))]);
    assert!(collapse(&c, &held, &x, &[]).unwrap().is_some());
    let answer = crate::integrate(&c, &held, std::slice::from_ref(&x)).unwrap();
    assert!(crate::has_integral(&answer), "{answer}");
    assert!(!has_dummy(&answer), "{answer}");
}

/// Exact positive rational bindings of `symbols`.
fn exact_point(c: &Context, symbols: &[Expr], seed: &[i64]) -> ExprMap<Expr> {
    symbols
        .iter()
        .zip(seed.iter().cycle())
        .map(|(s, k)| (s.clone(), c.rational(*k, 4).unwrap()))
        .collect()
}

/// `F(x1/4) - F(x0/4)` with the parameters bound exactly (so Piecewise
/// conditions are decided on the exact values), as a certified ball.
fn increment(
    c: &Context,
    f: &Expr,
    x: &Expr,
    at: &ExprMap<Expr>,
    x0: i64,
    x1: i64,
) -> Option<Ball> {
    let bound = c.xreplace_one(f, at);
    let value = c.sub_(
        &c.xreplace1(&bound, x, &c.rational(x1, 4).unwrap()),
        &c.xreplace1(&bound, x, &c.rational(x0, 4).unwrap()),
    );
    evaluate_at_point(&value, &[], 192).ok()
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 10,
        rng_seed: proptest::test_runner::RngSeed::Fixed(0x7370),
        ..ProptestConfig::default()
    })]

    // Integrands made as derivatives of known antiderivatives in many
    // positive constants: the collapsed and the ordinary answers have the
    // same increments at exact parameter points, where their Piecewise
    // conditions are decided.
    #[test]
    fn collapsed_and_ordinary_answers_agree(
        ka in prop::collection::vec(-2_i64..3, 2),
        kk in prop::collection::vec(-2_i64..3, 2),
        shape in 0_u8..5,
        seed in prop::collection::vec(1_i64..13, 7),
    ) {
        crate::test_support::install_subsystems();
        let c = Context::new();
        let s: Vec<Expr> = ["a", "b", "d", "e", "g", "h", "m"]
            .iter()
            .map(|n| positive(&c, n))
            .collect();
        let x = c.symbol("x");
        let a_ = c.mul_(vec![s[0].clone(), monomial(&c, &s[1..3], &ka)]);
        let k_ = c.mul_(vec![s[3].clone(), monomial(&c, &s[4..6], &kk)]);
        let linear = c.add_(vec![c.mul_(vec![a_.clone(), x.clone()]), s[6].clone()]);
        let n = c.mul_(vec![s[4].clone(), s[5].clone()]);
        let antiderivative = match shape {
            0 => c.mul_(vec![k_.clone(), c.pow_(&linear, &c.int(3))]),
            1 => c.mul_(vec![k_.clone(), c.func_(Func::Log, vec![linear.clone()])]),
            2 => c.mul_(vec![k_.clone(), c.func_(Func::Exp, vec![c.mul_(vec![a_.clone(), x.clone()])])]),
            3 => c.mul_(vec![k_.clone(), c.func_(Func::Atan, vec![c.mul_(vec![a_.clone(), x.clone()])])]),
            _ => c.mul_(vec![s[3].clone(), c.pow_(&linear, &c.add_(vec![n, c.one()]))]),
        };
        let f = c.diff1(&antiderivative, &x).unwrap();
        prop_assume!(collapse(&c, &f, &x, &[]).unwrap().is_some());
        let collapsed = crate::integrate(&c, &f, std::slice::from_ref(&x)).unwrap();
        let ordinary = ordinary_only(|| crate::integrate(&c, &f, std::slice::from_ref(&x))).unwrap();
        prop_assert!(!has_dummy(&collapsed), "{}", collapsed);
        prop_assume!(!crate::has_integral(&ordinary));
        prop_assert!(!crate::has_integral(&collapsed), "{} -> {}", f, collapsed);
        let at = exact_point(&c, &s, &seed);
        for (x0, x1) in [(1, 3), (2, 9)] {
            let p = increment(&c, &collapsed, &x, &at, x0, x1);
            let q = increment(&c, &ordinary, &x, &at, x0, x1);
            prop_assert!(p.is_some() && q.is_some(), "{} / {}", collapsed, ordinary);
            let (p, q) = (p.unwrap(), q.unwrap());
            prop_assert!(p.overlaps(&q).unwrap(), "{} vs {}", collapsed, ordinary);
        }
    }
}
