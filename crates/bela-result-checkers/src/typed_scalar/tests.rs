use super::*;
#[test]
fn typed_scalar_mutation_audit() {
    use ScalarObligation::*;
    let c = Context::new();
    let x = c.symbol("x");
    let y = c.symbol("y");
    let one = c.one();
    let two = c.int(2);
    let x2 = c.pow(&x, &two).unwrap();
    let p = &x2 + &one;
    let original = &x + &x * &y;
    let collected = &x * (&y + &one);
    let mut rejected = 0;
    for (mode, args, good, bad) in [
        (
            Lcm,
            vec![c.int(6), c.int(8)],
            c.int(24),
            [c.int(48), c.int(12), c.int(-24), c.zero()],
        ),
        (
            Discriminant,
            vec![&x2 - &one, x.clone()],
            c.int(4),
            [c.int(-4), two.clone(), x.clone(), c.zero()],
        ),
        (
            CountOps,
            vec![p.clone()],
            two.clone(),
            [one.clone(), c.int(3), x.clone(), c.zero()],
        ),
        (
            Replace,
            vec![p.clone(), x.clone(), two.clone()],
            c.int(5),
            [p.clone(), c.int(4), c.int(9), c.zero()],
        ),
        (
            ExactRational,
            vec![c.rational(1, 2).unwrap()],
            c.rational(1, 2).unwrap(),
            [one.clone(), c.rational(2, 3).unwrap(), x.clone(), c.zero()],
        ),
        (
            OrdinaryPolynomial,
            vec![original.clone()],
            collected.clone(),
            [x.clone(), y.clone(), &collected + &one, c.zero()],
        ),
        (
            Separate,
            vec![original.clone()],
            collected.clone(),
            [original.clone(), x.clone(), &collected + &one, c.zero()],
        ),
        (
            Collect,
            vec![original.clone(), x.clone()],
            collected.clone(),
            [original.clone(), x.clone(), &collected + &one, c.zero()],
        ),
    ] {
        let args: Vec<_> = args.iter().collect();
        let proves = |e: &Expr| {
            matches!(
                check_scalar_obligation(&c, mode, &args, e),
                Verdict::ProvenByExactCheck { .. }
            )
        };
        assert!(proves(&good));
        for m in bad {
            assert!(!proves(&m), "accepted {m}");
            rejected += 1;
        }
    }
    assert_eq!(rejected, 32);
    println!("typed scalar mutation audit: {rejected}/32 rejected");
}
