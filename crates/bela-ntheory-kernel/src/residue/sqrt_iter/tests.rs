use super::*;

fn all(a: i64, p: i64) -> Vec<i64> {
    let mut v = vec![];
    sqrt_mod_iter(&a.into(), &p.into(), &mut |r| {
        v.push(i64::try_from(r).unwrap());
        true
    })
    .unwrap();
    v
}

#[test]
fn sympy_order() {
    assert_eq!(
        all(4, 7 * 9 * 25),
        [2, 677, 1073, 173, 1402, 502, 898, 1573]
    );
    assert_eq!(
        &all(0, 8 * 81 * 25)[..8],
        [0, 8100, 9000, 900, 6480, 14580, 1800, 9900]
    );
    assert_eq!(
        all(9, 27 * 5 * 7),
        [
            192, 822, 3, 507, 633, 732, 87, 318, 417, 543, 717, 843, 102, 228, 402, 528, 627, 858,
            213, 312, 438, 942, 123, 753
        ]
    );
    assert_eq!(all(3, 1), [0]);
}
