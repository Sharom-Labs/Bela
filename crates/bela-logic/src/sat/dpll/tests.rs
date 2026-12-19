use super::*;

fn clauses<const N: usize>(rows: [Vec<i64>; N]) -> Vec<Clause> {
    rows.into_iter()
        .map(|row| row.into_iter().map(Integer::from).collect())
        .collect()
}

#[test]
fn helpers() {
    crate::test_support::install_subsystems();
    assert_eq!(
        find_pure_symbol_int_repr(
            &[1, 2, 3].map(Integer::from),
            &clauses([vec![1, -2], vec![-2, -3], vec![3, 1]]),
            false
        ),
        Some((Integer::ONE, true))
    );
    assert_eq!(
        find_pure_symbol_int_repr(
            &[1, 2, 3].map(Integer::from),
            &clauses([vec![-1, -2], vec![-2, -3], vec![3, 1]]),
            false
        ),
        Some((Integer::from(2), false))
    );
    assert_eq!(
        unit_propagate_int_repr(
            &clauses([vec![1, 2], vec![-1, 3], vec![-3, 2], vec![1]]),
            &Integer::ONE
        ),
        clauses([vec![3], vec![2, -3]])
    );
    let m = Model(vec![(Integer::ONE, true)]);
    assert_eq!(
        find_unit_clause_int_repr(&clauses([vec![1, 2, 3], vec![2, -3], vec![1, -2]]), &m),
        Some((Integer::from(2), false))
    );
}

#[test]
fn search() {
    crate::test_support::install_subsystems();
    // (A | B) & (~A | B) & (~B | A)
    let r = dpll_int_repr(
        clauses([vec![1, 2], vec![-1, 2], vec![-2, 1]]),
        (1..=2).map(Integer::from).collect(),
        Model::default(),
    );
    assert!(r.is_some());
    let r = dpll_int_repr(
        clauses([vec![1], vec![-1]]),
        [Integer::ONE].into_iter().collect(),
        Model::default(),
    );
    assert_eq!(r, None);
}
