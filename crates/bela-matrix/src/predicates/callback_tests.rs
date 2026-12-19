use super::*;
use crate::expr::Context;
#[test]
fn dense_symmetry_finishes_mapping_even_after_a_nonzero_image() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let matrix = Matrix::new(2, 2, vec![c.zero(), c.one(), c.int(2), c.zero()]);
    let mut trace = vec![];
    assert!(
        !c.matrix_symmetric_with(&matrix, |e| {
            trace.push(e.clone());
            Ok(false)
        })
        .unwrap()
    );
    assert_eq!(trace, vec![c.int(-1), c.one(), c.zero()]);
    let empty = Matrix::new(0, 3, vec![]);
    assert!(
        !c.matrix_symmetric_with(&empty, |_| panic!("rectangular callback"))
            .unwrap()
    );
}
#[test]
fn anti_symmetry_continues_after_unknown_but_stops_after_false() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let matrix = Matrix::new(2, 2, vec![c.one(), c.int(2), c.int(3), c.int(4)]);
    let mut trace = vec![];
    let answer = c
        .matrix_anti_symmetric_with(
            &matrix,
            |i, j| Ok(matrix.get(i, j).clone()),
            |e| {
                trace.push(e.clone());
                Ok(if trace.len() == 1 { None } else { Some(false) })
            },
        )
        .unwrap();
    assert_eq!(answer, Some(false));
    assert_eq!(trace, vec![c.int(2), c.int(5)]);
}
