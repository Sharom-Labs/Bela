use super::{within_a_turn, without_polar_arguments};
use crate::expr::{Context, Expr, Func, Special};

fn turn(c: &Context, half_turns: i64) -> Expr {
    let angle = c.mul_(vec![
        c.int(half_turns),
        c.pi(),
        c.special(Special::ImaginaryUnit),
    ]);
    c.func_(Func::ExpPolar, vec![angle])
}

#[test]
fn half_a_turn_is_a_sign() {
    crate::install();
    let c = Context::new();
    crate::test_support::install_subsystems();
    let half = turn(&c, 1);
    assert_eq!(within_a_turn(&c, &half).unwrap(), Some(c.int(-1)));
    let z = c.mul_(vec![c.int(4), c.sqrt1(&c.int(3)), half]);
    let plain = c.mul_(vec![c.int(-4), c.sqrt1(&c.int(3))]);
    assert_eq!(within_a_turn(&c, &z).unwrap(), Some(plain.clone()));
    let polylog = |z: &Expr| c.func_(Func::Polylog, vec![c.int(2), z.clone()]);
    let value = without_polar_arguments(&c, &polylog(&z)).unwrap();
    assert_eq!(value, polylog(&plain));
}

#[test]
fn three_quarters_of_a_turn_are_minus_the_imaginary_unit() {
    crate::install();
    let c = Context::new();
    crate::test_support::install_subsystems();
    let i = c.special(Special::ImaginaryUnit);
    let angle = c.mul_(vec![c.rat(3.into(), 2.into()), c.pi(), i.clone()]);
    let z = c.mul_(vec![c.int(3), c.func_(Func::ExpPolar, vec![angle])]);
    let plain = c.mul_(vec![c.int(-3), i]);
    assert_eq!(within_a_turn(&c, &z).unwrap(), Some(plain));
}

#[test]
fn other_polar_numbers_stay() {
    crate::install();
    let c = Context::new();
    crate::test_support::install_subsystems();
    let half = turn(&c, 1);
    let four = c.int(4);
    for z in [
        c.pow_(&half, &c.int(2)),
        c.mul_(vec![four.clone(), c.pow_(&half, &c.int(2))]),
        turn(&c, 2),
        turn(&c, 3),
        turn(&c, -1),
        c.mul_(vec![
            half.clone(),
            c.func_(Func::PolarLift, vec![c.symbol("x")]),
        ]),
        c.add_(vec![c.int(2), half.clone()]),
        c.mul_(vec![four.clone(), c.add_(vec![c.int(2), half.clone()])]),
        c.mul_(vec![half.clone(), c.add_(vec![c.int(2), half.clone()])]),
        c.mul_(vec![half.clone(), c.symbol("x")]),
        c.mul_(vec![half, c.int(-4)]),
    ] {
        // Its construction leaves something to decide.
        let polar = |f| bela_solvers::ode_helpers::has_func(&z, f);
        assert!(polar(Func::ExpPolar) || polar(Func::PolarLift), "{z}");
        assert_eq!(within_a_turn(&c, &z).unwrap(), None, "{z}");
        let e = c.func_(Func::Polylog, vec![c.int(2), z.clone()]);
        assert_eq!(without_polar_arguments(&c, &e).unwrap(), e, "{z}");
    }
}
