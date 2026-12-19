use super::*;

#[test]
fn transformed_nodes_preserve_rounding_and_cache_keys() {
    clear_node_caches();
    for prec in [30, 53, 100] {
        let wp = prec + 20;
        for (a, b) in [
            (Mpf::zero(), from_int(5, wp, RND)),
            (from_int(5, wp, RND), Mpf::zero()),
            (mpf_neg(&one(), 0, RND), one()),
            (Mpf::zero(), Mpf::inf()),
            (Mpf::ninf(), Mpf::zero()),
        ] {
            for degree in [1, 2, 3] {
                let expected = transform_nodes(calc_nodes(degree, prec, wp), &a, &b, wp);
                let first = ts_nodes(degree, prec, wp, &a, &b);
                let second = ts_nodes(degree, prec, wp, &a, &b);
                assert_eq!(*first, expected);
                assert!(std::rc::Rc::ptr_eq(&first, &second));
            }
        }
    }
    let a = Mpf::zero();
    let b = one();
    let before = ts_nodes(1, 53, 73, &a, &b);
    clear_node_caches();
    let after = ts_nodes(1, 53, 73, &a, &b);
    assert_eq!(before, after);
    assert!(!std::rc::Rc::ptr_eq(&before, &after));
}
