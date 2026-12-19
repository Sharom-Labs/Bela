use super::*;
#[test]
fn boolean_storage_and_copy_are_distinct_from_reduction() {
    for b in [false, true] {
        let (q, source) = construct(Input::Boolean(b), None).unwrap();
        assert_eq!(source.boolean_numerator, Some(b));
        assert_eq!(
            construct(Input::Rational(q.clone(), source), None).unwrap(),
            (q, source)
        );
        assert_eq!(
            construct(Input::Boolean(b), Some(Input::Boolean(true)))
                .unwrap()
                .1,
            Metadata::default()
        );
    }
}
#[test]
fn checks_follow_gcd_division() {
    assert_eq!(
        construct(Input::Integer(0.into()), Some(Input::Integer(0.into()))),
        Err(Error::ZeroDivision(
            "integer division or modulo by zero".into()
        ))
    );
    assert_eq!(
        construct(Input::Integer(2.into()), Some(Input::Integer(0.into()))),
        Err(Error::ZeroDivision("Zero divisor 1/0".into()))
    );
}
#[test]
fn fraction_literals_keep_decimal_precision() {
    for (literal, expected) in [
        ("1.25", "5/4"),
        (" -1_2 / 3 ", "-4"),
        (".5e2", "50"),
        ("١٢/٣", "4"),
        ("1e-3", "1/1000"),
    ] {
        assert_eq!(parse_literal(literal).unwrap().to_string(), expected);
    }
    for literal in [".", "1__2", "1/0/2", "1._2", "1e", "1e+"] {
        assert!(parse_literal(literal).is_err());
    }
}
