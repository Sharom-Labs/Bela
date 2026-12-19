mod tests {
    use super::*;
    use bela_core::Context;

    #[test]
    fn rejects_dependent_nullspace_and_certifies_inconsistency() {
        let c = Context::new();
        let a = vec![vec![c.one(), c.zero(), c.zero(), c.one()]];
        let mut f = linear_candidate(&a).unwrap();
        assert!(matches!(
            check_linear_family(&a, &f),
            Verdict::Complete {
                certificate: Cert::LinearRank {
                    rank: 1,
                    nullity: 2,
                    augmented_rank: 1
                },
                ..
            }
        ));
        f.basis[1] = f.basis[0].clone();
        assert!(!matches!(
            check_linear_family(&a, &f),
            Verdict::Complete { .. }
        ));
        let a = vec![vec![c.zero(), c.one()]];
        let f = linear_candidate(&a).unwrap();
        assert!(f.particular.is_none());
        assert!(matches!(
            check_linear_family(&a, &f),
            Verdict::Complete {
                certificate: Cert::LinearRank {
                    rank: 0,
                    augmented_rank: 1,
                    nullity: 1
                },
                ..
            }
        ));
    }

    #[test]
    fn enumeration_checks_inclusion_and_exhaustion() {
        let c = Context::new();
        let x = c.symbol("x");
        let d = [c.zero(), c.one(), c.int(2)];
        assert!(matches!(
            check_finite_domain(&x, &x, &d, &[c.zero()]),
            Verdict::Complete {
                certificate: Cert::FiniteEnumeration {
                    domain_size: 3,
                    matches: 1
                },
                ..
            }
        ));
        assert!(!matches!(
            check_finite_domain(&x, &x, &d, &[]),
            Verdict::Complete { .. }
        ));
        assert!(!matches!(
            check_finite_domain(&x, &x, &d, &[c.zero(), c.int(42)]),
            Verdict::Complete { .. }
        ));
    }
}

#[test]
fn rank_nullity_hunt_mutation_audit() {
    let c = bela_core::Context::new();
    let mut counts = [0; 3];
    for i in 1..=1024 {
        let a = vec![vec![c.int(i), c.int(i), c.int(i)]];
        let good = LinearFamily {
            rank: 1,
            particular: Some(vec![c.one(), c.zero()]),
            basis: vec![vec![c.int(-1), c.one()]],
        };
        assert!(matches!(
            check_linear_family(&a, &good),
            Verdict::Complete { .. }
        ));
        for (j, bad) in [
            LinearFamily {
                rank: 0,
                ..good.clone()
            },
            LinearFamily {
                basis: vec![],
                ..good.clone()
            },
            LinearFamily {
                particular: Some(vec![c.zero(), c.zero()]),
                ..good
            },
        ]
        .iter()
        .enumerate()
        {
            assert!(!matches!(
                check_linear_family(&a, bad),
                Verdict::Complete { .. }
            ));
            counts[j] += 1;
        }
    }
    assert_eq!(counts, [1024; 3]);
    println!("linear rank, nullity and particular mutants rejected: {counts:?}");
}
