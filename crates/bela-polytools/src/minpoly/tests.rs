use super::*;

fn series(cs: &[i64]) -> Series {
    cs.iter()
        .map(|&c| BigRational::from_integer(BigInt::from(c)))
        .collect()
}

#[test]
fn compose_add() {
    crate::test_support::install_subsystems();
    // sqrt(2) + sqrt(3)
    assert_eq!(
        rs_compose_add(&series(&[-2, 0, 1]), &series(&[-3, 0, 1])).unwrap(),
        series(&[1, 0, -10, 0, 1])
    );
    // 1/2 + 1/3 = 5/6
    assert_eq!(
        rs_compose_add(&series(&[-1, 2]), &series(&[-1, 3])).unwrap(),
        series(&[-5, 6])
    );
    // 0 + sqrt(2)
    assert_eq!(
        rs_compose_add(&series(&[0, 1]), &series(&[-2, 0, 1])).unwrap(),
        series(&[-2, 0, 1])
    );
}

#[test]
fn chebyshevt() {
    crate::test_support::install_subsystems();
    let t5: Vec<BigInt> = [16, 0, -20, 0, 5, 0]
        .iter()
        .map(|&c| BigInt::from(c))
        .collect();
    assert_eq!(dup_chebyshevt(5), t5);
    assert_eq!(dup_chebyshevt(0), vec![BigInt::one()]);
}

#[test]
fn combinations() {
    crate::test_support::install_subsystems();
    assert_eq!(
        combinations_with_replacement(3, 2),
        vec![
            vec![0, 0],
            vec![0, 1],
            vec![0, 2],
            vec![1, 1],
            vec![1, 2],
            vec![2, 2]
        ]
    );
    assert_eq!(
        combinations_with_replacement(5, 0),
        vec![Vec::<usize>::new()]
    );
}
