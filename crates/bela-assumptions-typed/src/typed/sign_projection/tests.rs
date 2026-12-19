use super::*;
use proptest::prelude::*;
use bela_core::expr::Context;

const SIGN_FACTS: [Fact; 7] = [
    Fact::Negative,
    Fact::Zero,
    Fact::Positive,
    Fact::Nonpositive,
    Fact::Nonnegative,
    Fact::Nonzero,
    Fact::Real,
];

fn truth_at(n: i32) -> [bool; 7] {
    [n < 0, n == 0, n > 0, n <= 0, n >= 0, n != 0, true]
}

proptest! {
    #[test]
    fn projected_signs_admit_exactly_the_signs_allowed_by_the_input_facts(
        representative in -1_i32..=1,
        mask in 0_u8..64,
    ) {
        let c = Context::new();
        let truth = truth_at(representative);
        let keeps = |i| (mask >> i) & 1_u8 != 0 || i == 6;
        let facts: Vec<_> = SIGN_FACTS.iter().copied().enumerate()
            .filter_map(|(i, f)| keeps(i).then_some((f, truth[i])))
            .collect();
        let x = c.symbol_with("x", &facts).unwrap();
        let refinement = symbol_sign_refinement(&x).unwrap();
        for n in -2_i32..=2 {
            let value = truth_at(n);
            let compatible = (0..SIGN_FACTS.len()).all(|i| !keeps(i) || value[i] == truth[i]);
            prop_assert_eq!(refinement.contains(&BigRational::from_integer(n.into())), compatible);
        }
    }
}

#[test]
fn finite_real_projection_does_not_confuse_extended_or_polar_values_with_reals() {
    let c = Context::new();
    let x = c.symbol_with("x", &[]).unwrap();
    assert!(symbol_sign_refinement(&x).is_none());
    let y = c
        .symbol_with("y", &[(Fact::ExtendedPositive, true)])
        .unwrap();
    assert!(symbol_sign_refinement(&y).is_none());
    let z = c
        .symbol_with("z", &[(Fact::Real, true), (Fact::Polar, true)])
        .unwrap();
    assert!(symbol_sign_refinement(&z).is_none());
}
