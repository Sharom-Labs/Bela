use super::*;

#[test]
fn distinguishes_certification_from_a_counterexample_and_an_exact_zero() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let x = c.symbol("x");
    let f = c
        .pow(&c.add([c.one(), x.clone()]).unwrap(), &c.int_(-1))
        .unwrap();
    let f = Family::new(&c, &f, &x, &c.one()).unwrap();
    let zero = Dyadic::integer(0).unwrap();
    let edge = Dyadic::new(1.into(), -3).unwrap();
    let over = [Component {
        interval: Ball::from_bounds(zero, edge.clone()).unwrap(),
        samples: vec![Ball::exact(edge)],
    }];
    let target = Target {
        relative: true,
        threshold: Ball::exact(Dyadic::new(1.into(), -8).unwrap()),
    };
    let fixed = HashMap::new();
    let quadratic = f.expand(&c, 2).unwrap();
    let linear = f.expand(&c, 1).unwrap();
    assert!(
        Certificate::new(&c, &f, &quadratic, &fixed, 128)
            .unwrap()
            .cover(&over, Some(&target))
            .is_ok()
    );
    assert!(matches!(
        Certificate::new(&c, &f, &linear, &fixed, 128)
            .unwrap()
            .cover(&over, Some(&target)),
        Err(Miss::Witness)
    ));

    let f = Family::new(&c, &x, &x, &c.one()).unwrap();
    let exact = f.expand(&c, 1).unwrap();
    let zero = [Component {
        interval: Ball::integer(0).unwrap(),
        samples: vec![],
    }];
    assert!(matches!(
        Certificate::new(&c, &f, &exact, &fixed, 128)
            .unwrap()
            .cover(&zero, Some(&target)),
        Err(Miss::PossibleZero)
    ));
}
