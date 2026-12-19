use super::*;
use crate::asymptotic::regime::Family;
use bela_core::Integer;

#[test]
fn exact_rescaling_and_offset_survive_held_spectral_expansion() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let x = c.real_dummy("x");
    let g = c.dummy(Some("g"), &[(Fact::Positive, true)], None).unwrap();
    let u = operand(&c);
    let d2 = c.derivative(&u, &[(x.clone(), c.int_(2))], false).unwrap();
    let potential = c
        .add([
            c.int_(2),
            c.mul([c.int_(3), c.pow(&x, &c.int_(2)).unwrap()]).unwrap(),
            c.mul([c.int_(3), g.clone(), c.pow(&x, &c.int_(4)).unwrap()])
                .unwrap(),
        ])
        .unwrap();
    let body = c
        .sub(
            &c.mul([potential, u.clone()]).unwrap(),
            &c.mul([c.int_(3), d2]).unwrap(),
        )
        .unwrap();
    let h = Formula::new(u, body);
    let e = spectrum::ordered(&c, &h, &x, spectrum::Domain::RealLine, false)
        .unwrap()
        .eigenvalue(&c, 0)
        .unwrap();
    let s = Family::new(&c, &e, &g, &c.one())
        .unwrap()
        .expand(&c, 1)
        .unwrap();
    // E = 2 + 3 E_full(g): the constant and slope both change.
    let slope = c.rational(Integer::from(9), Integer::from(4)).unwrap();
    assert_eq!(
        s.terms,
        c.add([c.int_(5), c.mul([slope, g]).unwrap()]).unwrap()
    );
    assert!(s.big_o.is_some());
}

#[test]
fn quartic_certificate_checks_the_high_coupling_case_and_rescaling() {
    use bela_ball::{Ball, Precision};
    crate::test_support::install_subsystems();
    let c = Context::new();
    let held = |coupling| {
        spectrum::Spectrum::Quartic {
            kinetic: c.int_(3),
            coupling,
            offset: c.int_(-2),
        }
        .eigenvalue(&c, 0)
        .unwrap()
    };
    let exact = spectrum::ground_enclosure(&held(c.zero()), 20).unwrap();
    assert!(exact.is_exact() && exact.contains(&Ball::integer(1).unwrap()).unwrap());

    // Here the unscaled E0 exceeds the unit oscillator's second energy
    // (3), so the improved comparison is needed to apply Temple.
    let en = spectrum::ground_enclosure(&held(c.int_(20)), 20).unwrap();
    let p = Precision::new(160).unwrap();
    let back = en
        .add(&Ball::integer(2).unwrap(), p)
        .unwrap()
        .div(&Ball::integer(3).unwrap(), p)
        .unwrap();
    let (lo, hi) = back.bounds().unwrap();
    let left = Ball::rational(3_009_944_815_557_i64.into(), 10_i64.pow(12).into(), p).unwrap();
    let right = Ball::rational(3_009_944_815_559_i64.into(), 10_i64.pow(12).into(), p).unwrap();
    assert!(lo.compare(&left.bounds().unwrap().1).unwrap().is_gt());
    assert!(hi.compare(&right.bounds().unwrap().0).unwrap().is_lt());
    assert!(bela_ball_eval::certified_decimal(&en, 19).is_some_and(|d| d.digits == 19));
}
