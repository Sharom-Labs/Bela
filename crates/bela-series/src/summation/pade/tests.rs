use super::*;

fn q(n: i64, d: i64) -> Q {
    Q::new(n.into(), d.into())
}

#[test]
fn matches_exponential_and_isolates_the_pole() {
    let a = approximant(&[q(1, 1), q(1, 1), q(1, 2)], 1, 1).unwrap();
    assert_eq!(a.numerator, [q(1, 1), q(1, 2)]);
    assert_eq!(a.denominator, [q(1, 1), q(-1, 2)]);
    let report = a.analyze(&q(1, 100)).unwrap();
    assert_eq!(report.poles[0].real, (q(2, 1), q(2, 1)));
    assert_eq!(report.poles[0].multiplicity, 1);
    assert!(report.doublets.is_empty());
    assert!(approximant(&[q(0, 1), q(1, 1)], 0, 1).is_err());
}

#[test]
fn reports_near_cancellation_without_discarding_the_pole() {
    let a = approximant(&[q(1, 1), q(1, 1000), q(1, 1000)], 1, 1).unwrap();
    let report = a.analyze(&q(1, 100)).unwrap();
    assert_eq!(report.doublets, [(0, 0)]);
    assert_eq!(report.poles[0].real, (q(1, 1), q(1, 1)));
    assert_eq!(report.zeros[0].real, (q(1000, 999), q(1000, 999)));
    assert!(report.cancelled.is_empty());
}

#[test]
fn reports_all_complex_poles_and_multiplicities() {
    let a = reduce(
        vec![q(1, 1)],
        vec![q(1, 1), q(0, 1), q(2, 1), q(0, 1), q(1, 1)],
    )
    .unwrap();
    let poles = a.poles(&q(1, 100)).unwrap();
    assert_eq!(poles.len(), 2);
    for root in poles {
        assert_eq!(root.multiplicity, 2);
    }
}
