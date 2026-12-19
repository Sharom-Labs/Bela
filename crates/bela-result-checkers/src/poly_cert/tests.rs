use super::*;
use bela_core::Context;
fn proved(v: Verdict) {
    assert!(matches!(v, Verdict::ProvenByExactCheck { .. }), "{v:?}");
}
fn rejected(v: Verdict) {
    assert!(matches!(v, Verdict::Refuted { .. }), "{v:?}");
}
#[test]
fn polynomial_hunt_mutation_audit() {
    let c = Context::new();
    let x = c.symbol("x");
    let mut counts = [0; 6];
    for i in 1..=24 {
        let a = &x - c.int(i);
        let b = &x + c.int(i + 1);
        let f = &a * &b;
        let factor = |unit, factors| Factorization {
            unit: c.int(unit),
            factors,
        };
        for (mode, factors) in [
            (
                FactorClaim::Irreducible,
                vec![(a.clone(), 1), (b.clone(), 1)],
            ),
            (FactorClaim::SquareFree, vec![(f.clone(), 1)]),
        ] {
            proved(check_factorization(
                &f,
                &x,
                &factor(1, factors.clone()),
                mode,
            ));
            rejected(check_factorization(&f, &x, &factor(2, factors), mode));
            counts[0] += 1;
        }
        rejected(check_factorization(
            &f,
            &x,
            &factor(1, vec![(f.clone(), 1)]),
            FactorClaim::Irreducible,
        ));
        counts[1] += 1;
        let square = &f * &f;
        proved(check_factorization(
            &square,
            &x,
            &factor(1, vec![(f.clone(), 2)]),
            FactorClaim::SquareFree,
        ));
        rejected(check_factorization(
            &square,
            &x,
            &factor(1, vec![(square.clone(), 1)]),
            FactorClaim::SquareFree,
        ));
        counts[2] += 1;
        let g = x.pow(&c.int(3)) + c.int(i);
        proved(check_resultant(&x, &g, &x, &c.int(i)));
        rejected(check_resultant(&x, &g, &x, &c.int(-i)));
        counts[3] += 1;
        proved(crate::check_gcd(&f, &a, &a));
        assert!(!matches!(
            crate::check_gcd(&f, &a, &c.one()),
            Verdict::ProvenByExactCheck { .. }
        ));
        proved(check_cofactors(
            &f,
            &a,
            &x,
            &[a.clone(), b.clone(), c.one()],
        ));
        rejected(check_cofactors(
            &f,
            &a,
            &x,
            &[c.one(), f.clone(), a.clone()],
        ));
        counts[4] += 1;
        rejected(check_cofactors(
            &f,
            &a,
            &x,
            &[a.clone(), &b + c.one(), c.one()],
        ));
        counts[5] += 1;
    }
    assert_eq!(counts, [48, 24, 24, 24, 24, 24]);
    println!(
        "QQ polynomial mutants rejected (unit, reducible, repeated, resultant sign, gcd, wrong cofactor): {counts:?}"
    );
}
