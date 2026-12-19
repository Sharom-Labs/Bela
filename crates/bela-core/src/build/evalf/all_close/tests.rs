use super::perfect_match;
use crate::expr::Context;

#[test]
fn matching_agrees_with_every_three_by_three_graph() {
    let permutations = [
        [0, 1, 2],
        [0, 2, 1],
        [1, 0, 2],
        [1, 2, 0],
        [2, 0, 1],
        [2, 1, 0],
    ];
    for mask in 0_u16..512 {
        let edge = |i: &usize, j: &usize| mask & (1 << (3 * i + j)) != 0;
        let expected = permutations
            .iter()
            .any(|p| p.iter().enumerate().all(|(i, j)| edge(&i, j)));
        assert_eq!(
            perfect_match(&[0, 1, 2], &[0, 1, 2], edge),
            expected,
            "graph {mask}"
        );
    }
    assert!(!perfect_match(&[0, 1], &[0], |_, _| true));
}

#[test]
fn atoms_and_factor_multiplicity_are_exact() {
    let c = Context::new();
    let x = c.symbol("x");
    let y = c.symbol("y");
    assert!(!c.all_close(&x, &y, 1e-5, 1e-8));
    let product = c.mul_(vec![x.clone(), y]);
    assert!(!c.all_close(&x, &product, 1e-5, 1e-8));
    assert!(!c.all_close(&product, &x, 1e-5, 1e-8));
    let square = c.mul_unevaluated(vec![x.clone(), x.clone()]).unwrap();
    assert!(!c.all_close(&square, &x, 1e-5, 1e-8));
    assert!(!c.all_close(&x, &square, 1e-5, 1e-8));
}
