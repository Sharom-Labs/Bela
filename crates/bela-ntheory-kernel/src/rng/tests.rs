use super::*;

#[test]
fn matches_cpython() {
    let mut r = PyRandom::from_u64(1234);
    let v: Vec<i64> = (0..3).map(|_| r.randint_i64(0, 1_000_000)).collect();
    assert_eq!(v, [815965, 462141, 122526]);
    let mut r = PyRandom::new(&((BigInt::from(1) << 70) + 5));
    let hi = BigInt::from(10).pow(30);
    let v: Vec<String> = (0..2)
        .map(|_| r.randint(&BigInt::zero(), &hi).to_string())
        .collect();
    assert_eq!(
        v,
        [
            "829904723954819379215411981483",
            "26766561591042270109340009248"
        ]
    );
    let mut r = PyRandom::from_u64(0);
    let v: Vec<i64> = (0..5).map(|_| r.randint_i64(1, 3)).collect();
    assert_eq!(v, [2, 2, 1, 2, 3]);
    let mut r = PyRandom::from_u64(0);
    let v: Vec<f64> = (0..3).map(|_| r.random()).collect();
    assert_eq!(
        v,
        [0.8444218515250481, 0.7579544029403025, 0.420571580830845]
    );
}
