use super::*;

fn q(n: i64) -> Q {
    Q::from_integer(n.into())
}

#[test]
fn finite_transient_keeps_recurrence_span_and_ogf_numerator() {
    let terms = [0, 1, 0, 0, 0, 0].map(q);
    let result = guess(&terms).unwrap();
    assert_eq!(
        result.recurrence.unwrap().0,
        [vec![q(0)], vec![q(0)], vec![q(1)]]
    );
    let GeneratingFunction::Rational {
        numerator,
        denominator,
    } = result.generating_function.unwrap()
    else {
        panic!("expected rational OGF");
    };
    assert_eq!(numerator, [q(0), q(1)]);
    assert_eq!(denominator, [q(1)]);
}

#[test]
fn singular_identity_is_not_a_prediction() {
    let r = Recurrence(vec![vec![q(3), q(-3)], vec![q(-1), q(1)]]);
    let terms = [1, 3, 9, 27, 81, 243].map(q);
    assert!(!predicts_recurrence(&r, &terms[..2], &terms[2..]));
    assert!(!predicts_recurrence(&r, &terms[..4], &terms[4..]));
}
