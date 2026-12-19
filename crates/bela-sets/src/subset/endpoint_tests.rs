use crate::Context;

#[test]
fn interval_subset_checks_endpoint_openness_independently() {
    crate::test_support::install_subsystems();
    crate::install();
    let c = Context::new();
    for a0 in -2..=2 {
        for a1 in a0..=2 {
            for b0 in -2..=2 {
                for b1 in b0..=2 {
                    for al in [false, true] {
                        for ar in [false, true] {
                            for bl in [false, true] {
                                for br in [false, true] {
                                    let a = c.interval(&c.int(a0), &c.int(a1), al, ar).unwrap();
                                    let b = c.interval(&c.int(b0), &c.int(b1), bl, br).unwrap();
                                    let a_empty = a0 == a1 && (al || ar);
                                    let b_empty = b0 == b1 && (bl || br);
                                    let expected = a_empty
                                        || (!b_empty
                                            && (a0 > b0 || (a0 == b0 && (al || !bl)))
                                            && (a1 < b1 || (a1 == b1 && (ar || !br))));
                                    assert_eq!(
                                        c.set_is_subset(&a, &b).unwrap(),
                                        Some(expected),
                                        "{a} subset {b}"
                                    );
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    let a = c.interval(&c.int(3), &c.oo(), false, false).unwrap();
    let b = c.interval(&c.one(), &c.oo(), true, true).unwrap();
    assert_eq!(c.set_is_subset(&a, &b).unwrap(), Some(true));
    let a = c.interval(&c.neg_oo(), &c.int(-3), false, false).unwrap();
    let b = c.interval(&c.neg_oo(), &c.int(-1), true, true).unwrap();
    assert_eq!(c.set_is_subset(&a, &b).unwrap(), Some(true));
}
