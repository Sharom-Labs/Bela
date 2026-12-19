use super::*;

fn q(n: i64, d: i64) -> Q {
    Q::new(n.into(), d.into())
}

#[test]
fn quartic_ground_state_matches_bender_wu() {
    // Bender & Wu, Phys. Rev. 184, 1231 (1969), doi:10.1103/PhysRev.184.1231.
    // In the -d²/dx²+x²+g*x⁴ convention (not the half-Hamiltonian).
    assert_eq!(
        quartic_ground_energy(5).unwrap(),
        [
            q(1, 1),
            q(3, 4),
            q(-21, 16),
            q(333, 64),
            q(-30885, 1024),
            q(916731, 4096),
        ]
    );
}

#[test]
fn regular_branch_of_quadratic_is_not_the_singular_branch() {
    let term = |parameter_degree, unknown_degree, n| Term {
        parameter_degree,
        unknown_degree,
        coefficient: q(n, 1),
    };
    let f = [term(1, 2, 1), term(0, 1, 1), term(0, 0, -1)];
    // The quadratic formula gives the regular branch
    // (sqrt(1+4*epsilon)-1)/(2*epsilon); its other root has a pole.
    assert_eq!(
        regular_root(&f, &q(1, 1), 4).unwrap(),
        [1, -1, 2, -5, 14].map(|n| q(n, 1))
    );
    assert!(regular_root(&f, &Q::zero(), 3).is_err());
    assert!(regular_root(&[term(0, 2, 1), term(1, 0, -1)], &Q::zero(), 3).is_err());
}
