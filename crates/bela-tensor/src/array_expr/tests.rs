//! Unit tests of the index bookkeeping (the expressions are tested against
//! SymPy from Python).
#[allow(unused_imports)]
use crate::prelude::*;

use super::utils::*;

#[test]
fn sorted_contraction_indices() {
    assert_eq!(
        sort_contraction_indices(&[vec![5, 3], vec![1, 0]]),
        vec![vec![0, 1], vec![3, 5]]
    );
    assert_eq!(mapping_from_subranks(&[2, 1]), vec![(0, 0), (0, 1), (1, 0)]);
}

#[test]
fn combine_removed() {
    use super::to_matrix::trivial::combine_removed;
    assert_eq!(
        combine_removed(&[0, 1, 2], &[0, 1, 2]),
        vec![0, 1, 2, 3, 4, 5]
    );
    assert_eq!(combine_removed(&[1, 2], &[1, 2]), vec![1, 2, 3, 4]);
}
