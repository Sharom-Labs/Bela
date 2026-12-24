//! Which systems the modular check calls inconsistent.

use super::*;
use crate::Context;

/// The verdict on `text` in the variables `x, y` and the unknowns `A, B`.
fn verdict_of(build: impl Fn(&Context, &[Expr]) -> Expr) -> Verdict {
    let c = Context::new();
    crate::test_support::install_subsystems();
    let s: Vec<Expr> = ["x", "y", "A", "B", "a", "b"].map(|s| c.symbol(s)).to_vec();
    verdict(&build(&c, &s), &s[..2], &s[2..4])
}

#[test]
fn a_system_with_a_solution_is_never_called_inconsistent() {
    // (A*a - 1)*x + (B*(a + b) - a*A)*y
    let v = verdict_of(|c, s| {
        let first = c.sub_(&c.mul_(vec![s[2].clone(), s[4].clone()]), &c.one());
        let sum = c.add_(vec![s[4].clone(), s[5].clone()]);
        let second = c.sub_(
            &c.mul_(vec![s[3].clone(), sum]),
            &c.mul_(vec![s[4].clone(), s[2].clone()]),
        );
        c.add_(vec![
            c.mul_(vec![first, s[0].clone()]),
            c.mul_(vec![second, s[1].clone()]),
        ])
    });
    assert_eq!(v, Verdict::Unknown);
}

#[test]
fn contradicting_equations_are_found() {
    // (A - a)*x + (A - b)*y
    let v = verdict_of(|c, s| {
        c.add_(vec![
            c.mul_(vec![c.sub_(&s[2], &s[4]), s[0].clone()]),
            c.mul_(vec![c.sub_(&s[2], &s[5]), s[1].clone()]),
        ])
    });
    assert_eq!(v, Verdict::Inconsistent);
}

/// `(A - u)*x + (A - v)*y` has a solution if and only if `u = v`.
fn equal(build: impl Fn(&Context, &[Expr]) -> (Expr, Expr)) -> bool {
    verdict_of(|c, s| {
        let (u, v) = build(c, s);
        c.add_(vec![
            c.mul_(vec![c.sub_(&s[2], &u), s[0].clone()]),
            c.mul_(vec![c.sub_(&s[2], &v), s[1].clone()]),
        ])
    }) == Verdict::Unknown
}

#[test]
fn roots_keep_their_relations() {
    // Products of roots inside sums, so that nothing evaluates early.
    assert!(equal(|c, _| {
        let (two, three, six) = (c.int(2).sqrt(), c.int(3).sqrt(), c.int(6).sqrt());
        let square = c.pow_(&c.add_(vec![two, three]), &c.int(2));
        (square, c.add_(vec![c.int(5), c.mul_(vec![c.int(2), six])]))
    }));
    assert!(equal(|c, s| {
        let root = c.add_(vec![s[4].clone(), s[5].clone()]).sqrt();
        let square = c.pow_(&c.add_(vec![root.clone(), c.one()]), &c.int(2));
        let expanded = c.add_(vec![
            s[4].clone(),
            s[5].clone(),
            c.mul_(vec![c.int(2), root]),
            c.one(),
        ]);
        (square, expanded)
    }));
    assert!(equal(|c, s| {
        let i = c.special(Special::ImaginaryUnit);
        let square = c.pow_(&c.add_(vec![i.clone(), s[4].clone()]), &c.int(2));
        let expanded = c.add_(vec![
            c.int(-1),
            c.mul_(vec![c.int(2), i, s[4].clone()]),
            c.pow_(&s[4], &c.int(2)),
        ]);
        (square, expanded)
    }));
    assert!(!equal(|c, _| (c.int(2).sqrt(), c.int(3).sqrt())));
    assert!(!equal(|_, s| (s[4].sqrt(), s[5].sqrt())));
}

#[test]
fn powers_with_symbolic_exponents_keep_their_relations() {
    let two = |c: &Context| c.int(2);
    // 6**(b + 1) and 6*2**b*3**b, inside sums so that nothing evaluates.
    assert!(equal(|c, s| {
        let shifted = c.pow_(&c.int(6), &c.add_(vec![s[5].clone(), c.one()]));
        let split = c.mul_(vec![
            c.int(6),
            c.pow_(&two(c), &s[5]),
            c.pow_(&c.int(3), &s[5]),
        ]);
        (shifted, split)
    }));
    // a**(2*b) and (a**b)**2, exp(2*a) and exp(a)**2.
    assert!(equal(|c, s| {
        let power = c.add_(vec![c.pow_(&s[4], &s[5]), c.one()]);
        let double = c.pow_(&s[4], &c.mul_(vec![two(c), s[5].clone()]));
        let expanded = c.add_(vec![
            double,
            c.mul_(vec![two(c), c.pow_(&s[4], &s[5])]),
            c.one(),
        ]);
        (c.pow_(&power, &two(c)), expanded)
    }));
    assert!(equal(|c, s| {
        let power = c.add_(vec![c.mf(Func::Exp, &s[4]), c.one()]);
        let double = c.mf(Func::Exp, &c.mul_(vec![two(c), s[4].clone()]));
        let expanded = c.add_(vec![
            double,
            c.mul_(vec![two(c), c.mf(Func::Exp, &s[4])]),
            c.one(),
        ]);
        (c.pow_(&power, &two(c)), expanded)
    }));
    assert!(!equal(|c, s| (c.pow_(&s[4], &s[5]), c.pow_(&s[5], &s[4]))));
    assert!(!equal(|c, s| (c.mf(Func::Exp, &s[4]), c.one())));
}

#[test]
fn roots_of_negative_products_exist() {
    // sqrt(-a*b)**2 = -a*b, and sqrt(-a*b) is not sqrt(a*b).
    let product = |c: &Context, s: &[Expr], k| c.mul_(vec![c.int(k), s[4].clone(), s[5].clone()]);
    assert!(equal(|c, s| {
        let root = c.add_(vec![product(c, s, -1).sqrt(), c.one()]);
        let expanded = c.add_(vec![
            product(c, s, -1),
            c.mul_(vec![c.int(2), product(c, s, -1).sqrt()]),
            c.one(),
        ]);
        (c.pow_(&root, &c.int(2)), expanded)
    }));
    assert!(!equal(|c, s| (
        product(c, s, -1).sqrt(),
        product(c, s, 1).sqrt()
    )));
}

#[test]
fn values_found_one_after_the_other_count() {
    // (A - 1)*x + (A + B - 3)*y + (B - k)*x*y
    let v = |k| {
        verdict_of(|c, s| {
            let (a, b) = (s[2].clone(), s[3].clone());
            c.add_(vec![
                c.mul_(vec![c.sub_(&a, &c.one()), s[0].clone()]),
                c.mul_(vec![c.add_(vec![a, b.clone(), c.int(-3)]), s[1].clone()]),
                c.mul_(vec![c.sub_(&b, &c.int(k)), s[0].clone(), s[1].clone()]),
            ])
        })
    };
    assert_eq!(v(2), Verdict::Unknown);
    assert_eq!(v(3), Verdict::Inconsistent);
}

#[test]
fn a_repeated_unknown_is_one_unknown() {
    let c = Context::new();
    crate::test_support::install_subsystems();
    let s: Vec<Expr> = ["x", "A", "a"].map(|s| c.symbol(s)).to_vec();
    let numer = c.mul_(vec![c.sub_(&s[1], &s[2]), s[0].clone()]);
    let twice = [s[1].clone(), s[1].clone()];
    assert_eq!(verdict(&numer, &s[..1], &twice), Verdict::Unknown);
    let numer = c.add_(vec![
        numer,
        c.mul_(vec![s[1].clone(), c.pow_(&s[0], &c.int(2))]),
    ]);
    assert_eq!(verdict(&numer, &s[..1], &twice), Verdict::Inconsistent);
}

#[test]
fn other_forms_are_left_to_the_exact_solver() {
    // A float, and a power of a variable.
    assert!(equal(|c, _| (c.float(1.5), c.one())));
    assert!(equal(|c, s| (c.pow_(&s[4], &s[0]), c.one())));
}

#[test]
fn a_contradiction_of_any_degree_is_found() {
    // The unknowns A0 to A59 are 1, by equations of degree 0 to 59; the last
    // equation, of degree 60, agrees with them or not.
    let c = Context::new();
    crate::test_support::install_subsystems();
    let x = c.symbol("x");
    let unknowns: Vec<Expr> = (0..60).map(|k| c.symbol(&format!("A{k}"))).collect();
    let v = |last: i64| {
        let mut terms: Vec<Expr> = unknowns
            .iter()
            .enumerate()
            .map(|(k, a)| c.mul_(vec![c.sub_(a, &c.one()), c.pow_(&x, &c.int(k as i64))]))
            .collect();
        let sum = c.sub_(
            &c.add_(vec![unknowns[0].clone(), unknowns[59].clone()]),
            &c.int(last),
        );
        terms.push(c.mul_(vec![sum, c.pow_(&x, &c.int(60))]));
        verdict(&c.add_(terms), std::slice::from_ref(&x), &unknowns)
    };
    assert_eq!(v(2), Verdict::Unknown);
    assert_eq!(v(3), Verdict::Inconsistent);
}
