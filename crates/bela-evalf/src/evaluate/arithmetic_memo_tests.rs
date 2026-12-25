use super::*;

fn algebraic(c: &Context) -> Expr {
    let half = c.rational(1, 2).unwrap();
    c.add_(vec![c.pow_(&c.int(2), &half), c.pow_(&c.int(3), &half)])
}

#[test]
fn eligibility_allows_pure_elementary_dags_but_excludes_symbolic_and_other_functions() {
    let ctx = Context::new();
    super::install();
    let c = Evaluator(&ctx);
    let mut o = Opts::default();
    assert!(o.arithmetic_memoizable(&algebraic(&c)));
    let sine = c.func_(Func::Sin, vec![c.one()]);
    assert!(o.arithmetic_memoizable(&sine));
    assert!(o.arithmetic_memoizable(&c.add_(vec![sine, algebraic(&c)])));
    let x = c.symbol("x");
    assert!(!o.arithmetic_memoizable(&x));
    assert!(!o.arithmetic_memoizable(&c.func_(Func::Sin, vec![x])));
    // Test the raw head's memo classification, not owner evaluation.
    // Gamma's coefficient caches have precision-history semantics.
    let gamma = c.intern(Node::Func(Func::Gamma, vec![algebraic(&c)].into()));
    assert!(!o.arithmetic_memoizable(&gamma));
    assert!(!o.arithmetic_memoizable(&c.raw_add(vec![gamma, c.one()])));
    assert!(kernel::take_pending_error().is_none());
}

#[test]
fn elementary_memo_matches_independent_precisions_and_excludes_impure_arguments() {
    let ctx = Context::new();
    super::install();
    let c = Evaluator(&ctx);
    let points = [
        c.rational(1, 10).unwrap(),
        c.rational(-1, 10).unwrap(),
        c.add_(vec![c.one(), c.imaginary_unit()]),
    ];
    for point in points {
        for function in [Func::Sin, Func::Cos, Func::Exp] {
            let w = c.func_(function, vec![point.clone()]);
            let mut memo = Opts::default();
            assert!(memo.arithmetic_memoizable(&w));
            for prec in [14, 53, 113, 14] {
                // Disable every node's arithmetic memo for the reference.
                let mut independent = Opts::default();
                for node in kernel::traverse::post_order(std::slice::from_ref(&w)) {
                    independent
                        .arithmetic_eligible
                        .insert(node, ArithmeticEligibility::Ineligible);
                }
                let expected = c.evalf_(&w, prec, &mut independent).unwrap();
                let actual = c.evalf_(&w, prec, &mut memo).unwrap();
                match (actual, expected) {
                    (Res::Val(a), Res::Val(b)) => assert_eq!(
                        (a.re, a.im, a.re_acc, a.im_acc),
                        (b.re, b.im, b.re_acc, b.im_acc),
                    ),
                    _ => panic!("finite elementary test returned infinity"),
                }
            }
            assert_eq!(memo.arithmetic[&w].len(), 3);
            let _scope = DirectEvalScope::new();
            for prec in [14, 53, 14] {
                assert_eq!(c.eval_evalf(&w, prec), c.eval_evalf_uncached(&w, prec));
            }
        }
    }
    let gamma = c.intern(Node::Func(Func::Gamma, vec![algebraic(&c)].into()));
    for argument in [gamma, c.symbol("x")] {
        let w = c.intern(Node::Func(Func::LambertW, vec![argument].into()));
        assert!(!Opts::default().arithmetic_memoizable(&w));
    }
    assert!(kernel::take_pending_error().is_none());
}

#[test]
fn precision_turnover_matches_uncached_evaluation_and_stays_bounded() {
    let ctx = Context::new();
    super::install();
    let c = Evaluator(&ctx);
    let root = algebraic(&c);
    let complex = c.add_(vec![root.clone(), c.imaginary_unit()]);
    let cancellation = c.raw_add(vec![root.clone(), c.neg_(&root)]);
    for e in [root, c.func_(Func::Log, vec![complex]), cancellation] {
        let mut memo = Opts::default();
        // More than 16 precision/budget keys, then revisit evicted keys.
        for prec in (15..40).chain((15..40).rev()) {
            let mut independent = Opts {
                maxprec: Some(prec * 3 + 100),
                ..Opts::default()
            };
            for node in kernel::traverse::post_order(std::slice::from_ref(&e)) {
                independent
                    .arithmetic_eligible
                    .insert(node, ArithmeticEligibility::Ineligible);
            }
            memo.maxprec = independent.maxprec;
            let expected = c.evalf_(&e, prec, &mut independent).unwrap();
            let actual = c.evalf_(&e, prec, &mut memo).unwrap();
            match (actual, expected) {
                (Res::Val(a), Res::Val(b)) => assert_eq!(
                    (a.re, a.im, a.re_acc, a.im_acc),
                    (b.re, b.im, b.re_acc, b.im_acc),
                ),
                _ => panic!("finite test returned infinity"),
            }
            assert_eq!(memo.maxprec, independent.maxprec);
            assert!(memo.arithmetic.values().all(|v| v.len() <= 16));
            assert!(memo.arithmetic[&e].iter().any(|v| v.prec == prec));
            assert!(memo.arithmetic.len() <= 4096);
        }
    }
}

#[test]
fn direct_memo_is_dropped_on_unwind() {
    let _ = std::panic::catch_unwind(|| {
        let _scope = DirectEvalScope::new();
        panic!("exercise scope cleanup");
    });
    assert!(DIRECT_EVAL.with_borrow(Option::is_none));
}

#[test]
fn request_memo_of_function_values_matches_fresh_values_at_every_precision() {
    use super::mpmath::{ValuesScope, memo_mpmath_call, mpmath_call};
    let int = |n: i64| mp::from_int(n, 0, RND);
    let real = |n: i64, d: i64| MpNum::R(mp::mpf_div(&int(n), &int(d), 200, RND).unwrap());
    let points = [
        real(5, 1),
        real(-1, 10),
        real(3, 7),
        MpNum::C((int(1), int(-2))),
    ];
    let _scope = ValuesScope::new();
    for point in &points {
        for f in [
            Func::Asin,
            Func::Acos,
            Func::Atan,
            Func::Log,
            Func::Exp,
            Func::Sin,
        ] {
            // The second time at a precision comes from the memo.
            for prec in [14, 53, 113, 53, 14] {
                let fresh = mpmath_call(f, std::slice::from_ref(point), prec);
                let remembered = memo_mpmath_call(f, std::slice::from_ref(point), prec);
                assert_eq!(
                    format!("{remembered:?}"),
                    format!("{fresh:?}"),
                    "{f:?} at {prec}"
                );
            }
        }
    }
    assert!(kernel::take_pending_error().is_none());
}
