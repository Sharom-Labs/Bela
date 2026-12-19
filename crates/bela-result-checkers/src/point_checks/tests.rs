#[test]
fn branch_hunt_mutation_audit() {
    // All four functions, both perturbation directions, even/odd powers,
    // both directions of power/log rewrites, and every domain mutation.
    assert_eq!(
        branch_mutations([1, 6, 11, 16], [2, 3, 11]),
        [4, 4, 3, 3, 3, 3, 5]
    );
}

#[test]
#[ignore = "nightly: replay the full branch mutation corpus"]
fn branch_hunt_mutation_corpus() {
    // The shifts depend on k modulo 4 and 11; check one complete period.
    assert_eq!(
        branch_mutations(1..=44, 2..=11),
        [44, 44, 10, 10, 10, 10, 5]
    );
}

fn branch_mutations(
    shifts: impl IntoIterator<Item = i64>,
    degrees: impl IntoIterator<Item = i64>,
) -> [usize; 7] {
    use crate::check_branch_equivalence as check;
    let c = bela_core::Context::new();
    let x = c.symbol("x");
    let y = c.symbol("y");
    let held = |f, arg| c.intern(Node::Func(f, vec![arg].into()));
    let pow = |a, b| c.intern(Node::Pow([a, b]));
    let mul = |a, b| c.intern(Node::Mul(vec![a, b].into()));
    let add = |a, b| c.intern(Node::Add(vec![a, b].into()));
    let i = c.intern(Node::Special(Special::ImaginaryUnit));
    let mut counts = [0; 7];
    let positive = |a: &Expr| assert!(matches!(check(a, a), Verdict::ProvenByExactCheck { .. }));
    let negative = |a: &Expr, b: &Expr| {
        assert!(
            matches!(
                check(a, b),
                Verdict::Refuted { .. } | Verdict::Unknown { .. }
            ),
            "{a:?} vs {b:?}"
        )
    };
    for k in shifts {
        let a = held(
            [Func::Log, Func::Sin, Func::Cos, Func::Exp][k as usize % 4],
            &x + c.int((k % 11) - 5),
        );
        let real = c.one() / c.int(1_i64 << 44);
        let imaginary = &i / (c.int(1_i64 << 54));
        positive(&a);
        negative(&a, &add(a.clone(), real));
        counts[0] += 1;
        positive(&a);
        negative(&a, &add(a.clone(), imaginary));
        counts[1] += 1;
    }
    for n in degrees {
        let e = c.one() / c.int(n);
        let (a, b) = (
            mul(pow(x.clone(), e.clone()), pow(y.clone(), e.clone())),
            pow(&x * &y, e),
        );
        positive(&a);
        negative(&a, &b);
        counts[2] += 1;
        positive(&b);
        negative(&b, &a);
        counts[3] += 1;
        let a = c.int(n) * add(held(Func::Log, x.clone()), held(Func::Log, y.clone()));
        let b = held(Func::Log, pow(&x * &y, c.int(n)));
        positive(&a);
        negative(&a, &b);
        counts[4] += 1;
        positive(&b);
        negative(&b, &a);
        counts[5] += 1;
    }
    let a = c.one();
    let b = mul(x.clone(), pow(x.clone(), c.int(-1)));
    positive(&a);
    negative(&a, &b);
    counts[6] += 1;
    for s in [Special::Infinity, Special::NegativeInfinity] {
        let a = c.intern(Node::Special(s));
        for delta in [c.zero(), c.one()] {
            positive(&a);
            negative(&a, &delta);
            counts[6] += 1;
        }
    }
    counts
}

#[test]
fn refuting_constancy_keeps_other_parameters_fixed() {
    let c = bela_core::Context::new();
    let x = c.symbol("x");
    let a = c.symbol("a");
    let e = c.add_(vec![a.clone(), c.pow_(&x, &c.int(2))]);
    assert!(refutes_constancy(&e, std::slice::from_ref(&x)));
    assert!(!refutes_constancy(&a, &[x]));
}

#[test]
fn a_small_defined_piecewise_value_can_refute_a_zero_denominator() {
    let c = bela_core::Context::new();
    let x = c.symbol("x");
    let positive = c
        .relational(bela_core::Compound::StrictGreaterThan, &x, &c.zero())
        .unwrap();
    let tiny = c.one() / c.int(1_i64 << 40);
    let piecewise = |value| {
        c.piecewise(
            vec![(value, positive.clone()), (c.nan(), c.boolean(true))],
            true,
        )
    };
    assert!(refutes_zero_identity(&piecewise(tiny)));
    assert!(!refutes_zero_identity(&piecewise(c.zero())));
}
