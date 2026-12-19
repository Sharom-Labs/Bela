use super::Matrix;

#[test]
fn repeated_cells_are_not_deduplicated_and_errors_stop_mapping() {
    crate::test_support::install_subsystems();
    let mut calls = 0;
    let values = Matrix::map_cells(&[1, 1, 0], |&x| {
        calls += 1;
        Ok::<_, ()>((x, calls))
    })
    .unwrap();
    assert_eq!(values, vec![(1, 1), (1, 2), (0, 3)]);
    calls = 0;
    let result = Matrix::map_cells(&[1, 2, 3], |&x| {
        calls += 1;
        if x == 2 { Err("callback") } else { Ok(x) }
    });
    assert_eq!(result, Err("callback"));
    assert_eq!(calls, 2);
}
