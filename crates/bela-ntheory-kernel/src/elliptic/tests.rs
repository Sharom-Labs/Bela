use super::*;

fn q(n: i64) -> Elem {
    int(n)
}

fn curve(a4: i64, a6: i64, a1: i64, a2: i64, a3: i64, m: i64) -> Curve {
    Curve::new(
        Field::new(&BigInt::from(m)),
        q(a1),
        q(a2),
        q(a3),
        q(a4),
        q(a6),
    )
}

#[test]
fn canonical_infinity_and_generalized_inverse() {
    let e = curve(0, 0, 0, 1, 1, 0);
    let infinity = Point::infinity();
    assert_eq!(e.neg(&infinity), infinity);
    assert_eq!(e.neg(&Point::new(q(0), q(-2), q(0))), infinity);
    let p = Point::new(q(0), q(0), q(1));
    let inverse = Point::new(q(0), q(-1), q(1));
    assert_eq!(e.neg(&p), inverse);
    assert_eq!(e.add(&p, &inverse).unwrap(), infinity);
    assert_eq!(e.add(&inverse, &p).unwrap(), infinity);
    // The tangent y=0 meets y²+y=x³+x² at (-1,0); reflect to (-1,-1).
    assert_eq!(e.add(&p, &p).unwrap(), Point::new(q(-1), q(-1), q(1)));
}

#[test]
fn generalized_inverse_over_small_prime_fields() {
    for modulus in [2, 3, 5, 7, 11] {
        let e = curve(0, 0, 0, 1, 1, modulus);
        assert!(!e.discrim.is_zero());
        let infinity = Point::infinity();
        assert_eq!(e.neg(&infinity), infinity);
        for x in 0..modulus {
            for y in 0..modulus {
                // Independent substitution in y²+y=x³+x² over GF(p).
                if (y * y + y - x * x * x - x * x).rem_euclid(modulus) != 0 {
                    continue;
                }
                let p = Point::new(q(x), q(y), q(1));
                let inverse = Point::new(q(x), q((-y - 1).rem_euclid(modulus)), q(1));
                assert_eq!(e.neg(&p), inverse);
                assert_eq!(e.add(&p, &inverse).unwrap(), infinity);
                assert_eq!(e.add(&inverse, &p).unwrap(), infinity);
            }
        }
    }
}

#[test]
fn finite_field() {
    let e = curve(1, 1, 0, 0, 0, 5);
    assert_eq!(e.points().unwrap().len(), 8);
    let p = Point::new(q(0), q(1), q(1));
    assert_eq!(e.order(&p).unwrap(), Order::Finite(9));
}
