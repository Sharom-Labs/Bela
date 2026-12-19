//! Checks of the CPython set emulation (orders taken from CPython 3.14)
//! and of permutation and group basics.

use bela_combinatorics::group::named::{alternating_group, symmetric_group};
use bela_combinatorics::perm::{self, forms, rank};
use bela_combinatorics::pyset::IntSet;

#[test]
fn set_iteration_orders() {
    let mut s = IntSet::from_ints((0..40).step_by(3));
    s.remove_int(9);
    s.add_int(57);
    s.add_int(8);
    assert_eq!(
        s.to_vec(),
        [0, 33, 3, 36, 6, 39, 8, 12, 15, 18, 21, 24, 57, 27, 30]
    );
    let mut a = IntSet::from_ints([0, 8, 16, 1, 9]);
    assert_eq!(a.to_vec(), [0, 1, 8, 9, 16]);
    a.pop();
    assert_eq!(a.to_vec(), [1, 8, 9, 16]);
    let b = IntSet::from_ints(0..20);
    let c = b.difference(&IntSet::from_ints([1, 2, 3, 17]));
    assert_eq!(
        c.to_vec(),
        [0, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 18, 19]
    );
    let d = IntSet::from_ints([33, 1, 65, 97, 2]);
    assert_eq!(d.to_vec(), [65, 33, 2, 1, 97]);
    assert_eq!(d.copy().to_vec(), [65, 33, 2, 1, 97]);
}

#[test]
fn permutations() {
    let p = forms::from_array(&[2, 5, 1, 6, 3, 0, 4], None).unwrap();
    assert_eq!(forms::cyclic_form(&p), [vec![0, 2, 1, 5], vec![3, 6, 4]]);
    assert_eq!(rank::rank_lex(&p), 1964.into());
    assert_eq!(rank::rank_nonlex(&p, None), 1600.into());
    assert_eq!(perm::pow(&p, 13), p);
    assert_eq!(rank::unrank_lex(7, &1964.into()), p);
}

#[test]
fn group_orders() {
    let mut s = symmetric_group(6);
    s.is_sym = None;
    s.order = None;
    assert_eq!(s.order(), 720.into());
    let mut a = alternating_group(7);
    a.is_alt = None;
    assert_eq!(a.order(), 2520.into());
}
