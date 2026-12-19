use num_rational::BigRational as Q;
use proptest::prelude::*;
use bela_ball_eval::{
    Ball, Decimal, Dyadic, Failure, Int, Options, Sign, ball_sign, certified_sign, certify,
    evaluate_at,
};
use bela_core::{Context, Expr, Func, Node, Number, Special};
fn unary(c: &Context, f: Func, x: Expr) -> Expr {
    c.intern(Node::Func(f, vec![x].into_boxed_slice()))
}
fn add(c: &Context, a: Expr, b: Expr) -> Expr {
    c.intern(Node::Add(vec![a, b].into_boxed_slice()))
}
fn mul(c: &Context, a: Expr, b: Expr) -> Expr {
    c.intern(Node::Mul(vec![a, b].into_boxed_slice()))
}
fn power(c: &Context, a: Expr, b: Expr) -> Expr {
    c.intern(Node::Pow([a, b]))
}
fn half(c: &Context) -> Expr {
    c.intern(Node::Number(Number::rational(1.into(), 2.into()).unwrap()))
}
fn value(x: &Dyadic) -> Q {
    if x.exponent() >= 0 {
        Q::from_integer(x.coefficient() << x.exponent() as usize)
    } else {
        Q::new(
            x.coefficient().clone(),
            Int::from(1) << (-x.exponent()) as usize,
        )
    }
}
fn decimal(x: &Decimal) -> Q {
    let ten = Int::from(10).pow(x.exponent.unsigned_abs() as u32);
    if x.exponent >= 0 {
        Q::from_integer(&x.significand * ten)
    } else {
        Q::new(x.significand.clone(), ten)
    }
}
#[test]
fn rational_decimal_ties_and_exact_float_input() {
    let c = Context::new();
    for (n, d, digits, wanted) in [
        (1, 3, 10, "3333333333"),
        (-1, 3, 10, "-3333333333"),
        (125, 1, 2, "12"),
        (135, 1, 2, "14"),
        (995, 1, 2, "10"),
    ] {
        let e = c.intern(Node::Number(Number::rational(n.into(), d.into()).unwrap()));
        let result = certify(
            &e,
            Options {
                digits,
                max_bits: 512,
            },
        )
        .unwrap();
        assert!(result.certified());
        assert_eq!(result.decimal.unwrap().significand.to_string(), wanted);
    }
    let e = c.intern(Node::Number(Number::Float(
        bela_core::number::Float::new(0.125).unwrap(),
    )));
    let result = certify(
        &e,
        Options {
            digits: 3,
            max_bits: 128,
        },
    )
    .unwrap();
    assert_eq!(result.decimal.unwrap().significand, Int::from(125));
}
#[test]
fn every_supported_head_and_power_domains() {
    let c = Context::new();
    let pi = c.special(Special::Pi);
    let e = c.special(Special::E);
    let sqrt = power(&c, c.integer(2), half(&c));
    let general = power(&c, c.integer(2), c.special(Special::Pi));
    let inverse = power(&c, c.integer(-3), c.integer(-5));
    for expr in [
        pi,
        e,
        sqrt,
        general,
        inverse,
        unary(&c, Func::Exp, c.integer(1)),
        unary(&c, Func::Log, c.integer(2)),
        unary(&c, Func::Sin, c.integer(1)),
        unary(&c, Func::Cos, c.integer(1)),
        unary(&c, Func::Atan, c.integer(1)),
    ] {
        let result = certify(
            &expr,
            Options {
                digits: 20,
                max_bits: 512,
            },
        )
        .unwrap();
        assert!(result.certified(), "{:?}", result.failure);
        assert!(
            result
                .ball
                .unwrap()
                .overlaps(&evaluate_at(&expr, 600).unwrap())
                .unwrap()
        );
    }
    let bad = unary(&c, Func::Log, c.integer(-1));
    let result = certify(
        &bad,
        Options {
            digits: 15,
            max_bits: 128,
        },
    )
    .unwrap();
    assert!(!result.certified());
    assert!(matches!(result.failure, Some(Failure::Ball(_))));
}
#[test]
fn near_cancellation_restarts_from_original_dag() {
    let c = Context::new();
    let root = power(&c, c.integer(163), half(&c));
    let huge = unary(&c, Func::Exp, mul(&c, c.special(Special::Pi), root));
    let nearest = "262537412640768744".parse::<Int>().unwrap();
    let expression = add(
        &c,
        huge,
        c.intern(Node::Number(Number::Integer(
            bela_core::Integer::from_big(-nearest),
        ))),
    );
    let limited = certify(
        &expression,
        Options {
            digits: 15,
            max_bits: 64,
        },
    )
    .unwrap();
    assert!(!limited.certified());
    assert_eq!(limited.sign, Sign::Unknown);
    let result = certify(
        &expression,
        Options {
            digits: 15,
            max_bits: 512,
        },
    )
    .unwrap();
    assert!(result.certified(), "{:?}", result.failure);
    assert!(result.attempts >= 2);
    assert_eq!(result.sign, Sign::Negative);
    let (lo, hi) = result.ball.unwrap().bounds().unwrap();
    assert!(value(&hi) < Q::from_integer(Int::from(0)));
    assert!(value(&lo) > Q::new(Int::from(-1), Int::from(1_000_000_000_000i64)));
}
#[test]
fn zero_and_rounding_boundary_do_not_claim_digits() {
    let c = Context::new();
    for e in [
        c.integer(0),
        unary(&c, Func::Sin, c.special(Special::Pi)),
        add(
            &c,
            unary(&c, Func::Exp, c.integer(1)),
            mul(&c, c.integer(-1), c.special(Special::E)),
        ),
    ] {
        let result = certify(
            &e,
            Options {
                digits: 15,
                max_bits: 128,
            },
        )
        .unwrap();
        assert!(!result.certified());
        assert_eq!(result.sign, Sign::Unknown);
        assert_eq!(result.failure, Some(Failure::ZeroNotExcluded));
    }
    // An unevaluated transcendental identity equals exactly 5/4, a decimal
    // rounding discontinuity at two significant digits. Never guess its side.
    let zero = unary(&c, Func::Sin, c.special(Special::Pi));
    let tie = c.intern(Node::Number(Number::rational(5.into(), 4.into()).unwrap()));
    let result = certify(
        &add(&c, tie, zero),
        Options {
            digits: 2,
            max_bits: 128,
        },
    )
    .unwrap();
    assert!(!result.certified());
    assert_eq!(result.failure, Some(Failure::RoundingDisagreement));
}
#[test]
fn sign_proofs_and_budget_errors_are_explicit() {
    let c = Context::new();
    let result = certified_sign(&c.integer(-7), 128).unwrap();
    assert!(result.certified());
    assert!(result.decimal.is_none());
    assert_eq!(result.sign, Sign::Negative);
    assert_eq!(result.sign.without_orientation(), Sign::ZeroExcluded);
    assert_eq!(
        ball_sign(&Ball::new(Dyadic::integer(0).unwrap(), Dyadic::integer(1).unwrap()).unwrap())
            .unwrap(),
        Sign::Unknown
    );
    let unknown = c.intern(Node::Func(
        Func::LambertW,
        vec![c.integer(2)].into_boxed_slice(),
    ));
    assert!(matches!(
        certify(&unknown, Options::default()).unwrap().failure,
        Some(Failure::Unsupported(_))
    ));
    assert_eq!(
        certify(
            &c.integer(1),
            Options {
                digits: 0,
                max_bits: 128
            }
        )
        .unwrap_err(),
        Failure::InvalidOptions
    );
    assert_eq!(
        certified_sign(&c.integer(1), 0).unwrap_err(),
        Failure::InvalidOptions
    );
}
#[test]
fn polylog_certifies_tiny_arguments_within_a_small_precision_cap() {
    // Li_s(z) = z + z**2/2**s + ..., so a tiny z rounds to z itself at 15
    // digits. The series must stop relative to |z|: an absolute 2**-p
    // cutoff left a 0 +- |z| enclosure until p reached log2(1/|z|).
    let c = Context::new();
    let ten = Int::from(10);
    for k in [20u32, 300] {
        for sign in [1, -1] {
            let z = Q::new(Int::from(sign), ten.pow(k));
            let arg = c.intern(Node::Number(
                Number::rational(z.numer().clone().into(), z.denom().clone().into()).unwrap(),
            ));
            for s in [1, 2, -1] {
                let e = c.intern(Node::Func(
                    Func::Polylog,
                    vec![c.integer(s), arg.clone()].into_boxed_slice(),
                ));
                let result = certify(
                    &e,
                    Options {
                        digits: 15,
                        max_bits: 256,
                    },
                )
                .unwrap();
                assert!(
                    result.certified(),
                    "polylog({s}, {z}): {:?}",
                    result.failure
                );
                assert_eq!(decimal(result.decimal.as_ref().unwrap()), z);
            }
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]
    #[test]
    fn exact_rational_tree_enclosures_and_decimal_rounding(a in -100i64..100,b in 1i64..50,k in -5i64..5,digits in 1u32..15) {
        let c=Context::new();
        let fraction=power(&c,c.integer(b),c.integer(-1));
        let expr=add(&c,mul(&c,c.integer(a),fraction),c.integer(k));
        let exact=Q::new(Int::from(a),Int::from(b))+Q::from_integer(Int::from(k));
        let result=certify(&expr,Options {digits,max_bits:512}).unwrap();
        if exact==Q::from_integer(Int::from(0)) {
            prop_assert!(!result.certified());
        } else if result.certified() {
            let (lo,hi)=result.ball.unwrap().bounds().unwrap();
            prop_assert!(value(&lo)<=exact && exact<=value(&hi));
            let rounded=decimal(&result.decimal.clone().unwrap());
            let unit=Q::new(Int::from(1),Int::from(2))*decimal(&Decimal {significand:Int::from(1),exponent:result.decimal.unwrap().exponent,digits:1});
            let error=if rounded>exact {rounded-exact} else {exact-rounded};
            prop_assert!(error<=unit);
        } else { prop_assert!(matches!(result.failure,Some(Failure::RoundingDisagreement))); }
    }
    #[test]
    fn composed_elementary_tree_consistency(a in 1i64..12,b in 1i64..8) {
        let c=Context::new();
        let small=mul(&c,c.integer(a),power(&c,c.integer(b+10),c.integer(-1)));
        let sin=unary(&c,Func::Sin,small.clone());
        let cos=unary(&c,Func::Cos,small.clone());
        let circle=add(&c,power(&c,sin,c.integer(2)),power(&c,cos,c.integer(2)));
        let image=evaluate_at(&circle,96).unwrap();
        prop_assert!(image.contains(&Ball::integer(1).unwrap()).unwrap());
        let inverse=unary(&c,Func::Log,unary(&c,Func::Exp,small.clone()));
        prop_assert!(evaluate_at(&inverse,128).unwrap().overlaps(&evaluate_at(&small,192).unwrap()).unwrap());
        let result=certify(&small,Options {digits:10,max_bits:512}).unwrap();
        prop_assert!(result.certified());
    }
}

#[test]
fn traversal_storage_and_precision_caps_are_hard_limits() {
    let c = Context::new();
    let too_wide = c.intern(Node::Add(vec![c.integer(1); 40_001].into_boxed_slice()));
    let result = certify(&too_wide, Options::default()).unwrap();
    assert_eq!(result.failure, Some(Failure::NodeBudget));
    let third = c.intern(Node::Number(Number::rational(1.into(), 3.into()).unwrap()));
    let result = certify(
        &third,
        Options {
            digits: 100,
            max_bits: 16,
        },
    )
    .unwrap();
    assert!(!result.certified());
    assert_eq!(result.working_bits, 16);
    assert_eq!(result.attempts, 1);
    let symbol = c.symbol("x");
    assert!(matches!(
        certify(&symbol, Options::default()).unwrap().failure,
        Some(Failure::Unsupported(_))
    ));
}

#[test]
fn tangent_and_hyperbolic_enclosures_respect_poles_and_values() {
    let c = Context::new();
    let zero = c.zero();
    for (f, expected) in [
        (Func::Tan, 0),
        (Func::Sinh, 0),
        (Func::Cosh, 1),
        (Func::Tanh, 0),
    ] {
        let ball = evaluate_at(&unary(&c, f, zero.clone()), 80).unwrap();
        assert!(ball.contains(&Ball::integer(expected).unwrap()).unwrap());
    }
    let pole = mul(&c, c.special(Special::Pi), half(&c));
    assert!(matches!(
        evaluate_at(&unary(&c, Func::Tan, pole), 80),
        Err(Failure::Ball(bela_ball::Error::DivisionByZero))
    ));
}

#[test]
fn reciprocal_functions_and_absolute_value_check_real_branches() {
    let c = Context::new();
    for f in [Func::Cot, Func::Csc, Func::Coth, Func::Csch] {
        assert_eq!(
            evaluate_at(&unary(&c, f, c.zero()), 80).unwrap_err(),
            Failure::Ball(bela_ball::Error::DivisionByZero)
        );
    }
    let pole = mul(&c, c.special(Special::Pi), half(&c));
    assert_eq!(
        evaluate_at(&unary(&c, Func::Sec, pole), 80).unwrap_err(),
        Failure::Ball(bela_ball::Error::DivisionByZero)
    );
    for (f, arg, value) in [(Func::Sec, 0, 1), (Func::Sech, 0, 1), (Func::Abs, -2, 2)] {
        assert!(
            evaluate_at(&unary(&c, f, c.integer(arg)), 80)
                .unwrap()
                .contains(&Ball::integer(value).unwrap())
                .unwrap()
        );
    }
    let cusp = unary(&c, Func::Abs, c.zero());
    assert!(evaluate_at(&cusp, 80).unwrap().midpoint().is_zero());
    assert_eq!(
        bela_ball_eval::evaluate_at_point(&cusp, &[], 80).unwrap_err(),
        Failure::Ball(bela_ball::Error::OutsideRealBranch)
    );
}

#[test]
fn piecewise_uses_only_the_decided_branch_and_rejects_boundaries() {
    use bela_core::Compound;
    let c = Context::new();
    let x = c.symbol("x");
    let lt = c.intern(Node::Compound(
        Compound::StrictLessThan,
        vec![x.clone(), c.zero()].into_boxed_slice(),
    ));
    let pair = |a, b| {
        c.intern(Node::Compound(
            Compound::ExprCondPair,
            vec![a, b].into_boxed_slice(),
        ))
    };
    let invalid = unary(&c, Func::Log, c.integer(-1));
    let pw = c.intern(Node::Func(
        Func::Piecewise,
        vec![pair(invalid, lt), pair(c.one(), c.special(Special::True))].into_boxed_slice(),
    ));
    let one = Dyadic::integer(1).unwrap();
    let zero = Dyadic::integer(0).unwrap();
    assert_eq!(
        bela_ball_eval::evaluate_at_point(&pw, &[(x.clone(), one.clone())], 80)
            .unwrap()
            .midpoint(),
        &one
    );
    assert!(matches!(
        bela_ball_eval::evaluate_at_point(&pw, &[(x, zero)], 80),
        Err(Failure::Ball(bela_ball::Error::OutsideRealBranch))
    ));
}

#[test]
fn certified_complex_tree_and_cut_rejection() {
    let c = Context::new();
    let x = c.symbol("x");
    let log = unary(&c, Func::Log, x.clone());
    let i = bela_ball_eval::ComplexBall::i().unwrap();
    let logged = bela_ball_eval::evaluate_complex_at(&log, &[(x.clone(), i)], 80).unwrap();
    assert!(logged.re.midpoint().is_zero());
    assert!(
        logged
            .im
            .midpoint()
            .compare(&Dyadic::integer(1).unwrap())
            .unwrap()
            .is_gt()
    );
    let minus_one = bela_ball_eval::ComplexBall::integer(-1).unwrap();
    assert!(matches!(
        bela_ball_eval::evaluate_complex_at(&log, &[(x, minus_one)], 80),
        Err(Failure::Ball(bela_ball::Error::OutsideRealBranch))
    ));
}

#[test]
fn interval_binding_and_open_point_binding_keep_distinct_domain_contracts() {
    use std::collections::HashMap;
    use bela_ball_eval::{evaluate_at_point, evaluate_bound_at};

    let c = Context::new();
    let x = c.symbol("x");
    let exponent = half(&c);
    let root = power(&c, x.clone(), exponent);
    let exact = |n| Dyadic::integer(n).unwrap();
    let interval = Ball::new(exact(5), exact(4)).unwrap();
    let bounds = evaluate_bound_at(&root, &HashMap::from([(x.clone(), interval)]), 80).unwrap();
    assert!(bounds.contains(&Ball::integer(1).unwrap()).unwrap());
    assert!(bounds.contains(&Ball::integer(3).unwrap()).unwrap());
    assert!(
        evaluate_bound_at(
            &root,
            &HashMap::from([(x.clone(), Ball::integer(0).unwrap())]),
            80
        )
        .unwrap()
        .midpoint()
        .is_zero()
    );
    assert!(matches!(
        evaluate_at_point(&root, &[(x, exact(0))], 80),
        Err(Failure::Ball(bela_ball::Error::NonPositiveLogarithm))
    ));
}
