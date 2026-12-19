use super::py_sort_by_for;

fn sorted_for(minor: u8, v: &[f64], reverse: bool) -> Vec<f64> {
    let mut v = v.to_vec();
    py_sort_by_for(minor, &mut v, reverse, |a, b| a < b);
    v
}

fn sorted(v: &[f64], reverse: bool) -> Vec<f64> {
    sorted_for(14, v, reverse)
}

fn same(a: &[f64], b: &[f64]) -> bool {
    a.len() == b.len()
        && a.iter()
            .zip(b)
            .all(|(x, y)| x == y || x.is_nan() && y.is_nan())
}

#[test]
fn total_orders_sort_normally() {
    let v = [5.0, 1.0, 4.0, 1.0, 3.0, 9.0, 2.0, 6.0];
    assert_eq!(sorted(&v, false), [1.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 9.0]);
    assert_eq!(sorted(&v, true), [9.0, 6.0, 5.0, 4.0, 3.0, 2.0, 1.0, 1.0]);
    let long: Vec<f64> = (0..300).map(|i| ((i * 7919) % 211) as f64).collect();
    let mut expect = long.clone();
    expect.sort_by(|a, b| a.partial_cmp(b).unwrap());
    assert_eq!(sorted(&long, false), expect);
}

/// `sorted(v)` and `sorted(v, reverse=True)` in CPython 3.14.
#[test]
fn nan_keys_follow_cpython() {
    let nan = f64::NAN;
    let cases: [(&[f64], &[f64], &[f64]); 5] = [
        (&[1.5, 0.2, nan], &[0.2, nan, 1.5], &[1.5, 0.2, nan]),
        (&[nan, 2.0, 1.0], &[1.0, nan, 2.0], &[nan, 2.0, 1.0]),
        (
            &[3.0, nan, 1.0, 2.0],
            &[3.0, nan, 1.0, 2.0],
            &[2.0, 3.0, nan, 1.0],
        ),
        (
            &[2.0, 1.0, nan, 0.5],
            &[1.0, nan, 0.5, 2.0],
            &[2.0, 1.0, nan, 0.5],
        ),
        (
            &[1.0, nan, 0.5, 3.0, nan, 2.0, 0.1, 0.2],
            &[1.0, nan, 0.1, 0.2, 0.5, 3.0, nan, 2.0],
            &[nan, 3.0, nan, 2.0, 1.0, 0.5, 0.2, 0.1],
        ),
    ];
    for (v, up, down) in cases {
        assert!(same(&sorted(v, false), up), "{v:?}");
        assert!(same(&sorted(v, true), down), "{v:?}");
    }
}

/// `sorted(v)` and `sorted(v, reverse=True)` in CPython 3.12, whose
/// descending runs end at an element that is not smaller.
#[test]
fn nan_keys_follow_cpython_312() {
    let nan = f64::NAN;
    let cases: [(&[f64], &[f64], &[f64]); 6] = [
        (&[1.5, 0.2, nan], &[0.2, 1.5, nan], &[1.5, 0.2, nan]),
        (&[nan, 2.0, 1.0], &[nan, 1.0, 2.0], &[nan, 2.0, 1.0]),
        (
            &[3.0, nan, 1.0, 2.0],
            &[3.0, nan, 1.0, 2.0],
            &[3.0, nan, 2.0, 1.0],
        ),
        (
            &[2.0, 1.0, nan, 0.5],
            &[0.5, 1.0, 2.0, nan],
            &[2.0, 1.0, nan, 0.5],
        ),
        (
            &[3.0, 2.0, nan, 1.0, 0.5],
            &[0.5, 1.0, 2.0, 3.0, nan],
            &[3.0, 2.0, nan, 1.0, 0.5],
        ),
        (
            &[2.0, 2.0, 1.0, nan, 0.0],
            &[0.0, 1.0, 2.0, 2.0, nan],
            &[2.0, 2.0, 1.0, nan, 0.0],
        ),
    ];
    for (v, up, down) in cases {
        assert!(same(&sorted_for(12, v, false), up), "{v:?}");
        assert!(same(&sorted_for(12, v, true), down), "{v:?}");
    }
}

/// Symbolic keys can contain unordered values. Across several runs their
/// permutation must match the host Python version, not an arbitrary stable sort.
#[test]
fn long_partial_order_matches_cpython() {
    let expected_314 = [
        23, 13, 26, 16, 6, 39, 29, 19, 9, 32, 12, 5, 2, 3, 35, 15, 38, 28, 18, 8, 34, 4, 0, 31, 21,
        1, 24, 37, 27, 17, 7, 10, 11, 14, 30, 20, 22, 25, 33, 36, 49, 46, 47, 76, 56, 79, 59, 72,
        62, 52, 75, 68, 48, 43, 44, 53, 45, 42, 65, 78, 71, 61, 51, 41, 74, 64, 54, 67, 57, 70, 50,
        40, 55, 58, 60, 63, 66, 69, 73, 77,
    ];
    let expected_312 = [
        0, 23, 13, 26, 16, 6, 29, 19, 9, 32, 12, 2, 35, 15, 5, 28, 18, 8, 1, 3, 39, 38, 31, 21, 34,
        24, 4, 37, 27, 17, 7, 10, 11, 14, 30, 20, 22, 25, 33, 36, 53, 43, 76, 56, 46, 79, 59, 49,
        72, 62, 52, 42, 75, 65, 45, 78, 68, 48, 71, 61, 41, 74, 70, 40, 44, 47, 51, 64, 54, 67, 57,
        50, 55, 58, 60, 63, 66, 69, 73, 77,
    ];
    let key = |i: usize| {
        if (i * 37) % 11 < 2 {
            f64::NAN
        } else {
            ((i * 37) % 53) as f64
        }
    };
    for (minor, expected) in [(12, expected_312), (14, expected_314)] {
        let mut items: Vec<_> = (0..80).collect();
        py_sort_by_for(minor, &mut items, false, |&a, &b| key(a) < key(b));
        assert_eq!(items, expected, "CPython 3.{minor}");
    }
}
