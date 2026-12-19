use super::*;

#[test]
fn round_two_hnf_modulus_original_composita() {
    for (coefficients, expected) in [
        (vec![1, 0, -14, 0, 9], 1600),
        (vec![1, 4, -8, -24, -4], 1600), // same field, translated generator
        (vec![1, 2, -9, -14, 10, 8, 1], 1229312),
    ] {
        let t: Vec<Z> = coefficients.into_iter().map(Z::from).collect();
        let power = Module::power_basis(t.clone());
        let result = round_two(&power, &t).unwrap();
        assert_eq!(result.dk, Z::from(expected));
        assert!(super::super::modules::is_sq_maxrank_hnf(result.zk.matrix()));
    }
}
