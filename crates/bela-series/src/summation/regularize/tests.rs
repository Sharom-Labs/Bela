use super::*;

fn q(n: i64, d: i64) -> Q {
    Q::new(n.into(), d.into())
}

#[test]
fn methods_agree_with_ordinary_geometric_sum_and_grandi() {
    for method in [Method::Abel, Method::Cesaro, Method::Euler] {
        let a = [q(1, 1)];
        let b = [q(1, 1), q(1, 1)];
        assert_eq!(rational_sum(&a, &b, &q(1, 2), method).unwrap(), q(2, 3));
        assert_eq!(rational_sum(&a, &b, &q(1, 1), method).unwrap(), q(1, 2));
        assert!(rational_sum(&a, &b, &q(-1, 1), method).is_err());
    }
}

#[test]
fn abel_and_euler_are_not_unconditional_analytic_continuation() {
    let a = [q(1, 1)];
    let b = [q(1, 1), q(1, 1)];
    assert!(rational_sum(&a, &b, &q(2, 1), Method::Abel).is_err());
    assert_eq!(
        rational_sum(&a, &b, &q(2, 1), Method::Euler).unwrap(),
        q(1, 3)
    );
    assert!(rational_sum(&a, &b, &q(-2, 1), Method::Euler).is_err());
    // (1+z)^-2 has a repeated boundary pole: Abel sums it, Cesàro (C,1) doesn't.
    let b = [q(1, 1), q(2, 1), q(1, 1)];
    assert_eq!(
        rational_sum(&a, &b, &q(1, 1), Method::Abel).unwrap(),
        q(1, 4)
    );
    assert!(rational_sum(&a, &b, &q(1, 1), Method::Cesaro).is_err());
}
