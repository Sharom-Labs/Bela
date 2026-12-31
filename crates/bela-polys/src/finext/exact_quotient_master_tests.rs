use super::*;
use num_rational::BigRational;

fn polynomial(values: &[i64], dom: &Dom) -> Vec<Coef> {
    values
        .iter()
        .map(|&n| match dom {
            Dom::ZZ => Coef::Int(n.into()),
            Dom::QQ => Coef::Rat(BigRational::from_integer(n.into())),
            _ => unreachable!(),
        })
        .collect()
}

fn extension(modulus: &[i64], dom: Dom) -> FinExtDom {
    FinExtDom {
        modulus: polynomial(modulus, &dom),
        dom,
        symbol: Gen::named("x"),
        mod_str: "test modulus".into(),
    }
}

#[test]
fn original_quotient_exists_modulo_cubic_and_reconstructs_numerator() {
    let e = extension(&[1, -101, -1141, -15066], Dom::QQ);
    let a = polynomial(&[-25, -1797, -15106], &e.dom);
    let b = polynomial(&[-1, 10], &e.dom);
    let result = e.exquo(&a, &b).unwrap();
    assert_eq!(
        result,
        e.element(&polynomial(&[1, -66, -4], &e.dom)).unwrap()
    );
    let Coef::FinExt(q) = result else {
        unreachable!()
    };
    assert_eq!(e.mul(&q, &b), e.element(&a).unwrap());
}

#[test]
fn zero_divisors_and_nonfield_rings_do_not_take_invalid_inverse_shortcuts() {
    let e = extension(&[1, 0, -1], Dom::QQ);
    let b = polynomial(&[1, -1], &e.dom);
    assert_eq!(e.exquo(&b, &b).unwrap(), e.one());
    assert_eq!(e.exquo(&[], &b).unwrap(), e.zero());
    assert!(matches!(
        e.exquo(&polynomial(&[1], &e.dom), &b),
        Err(PolyError::NotInvertible)
    ));
    assert!(matches!(
        e.exquo(&polynomial(&[1], &e.dom), &[]),
        Err(PolyError::ZeroDivision)
    ));
    let ring = extension(&[1, 0, 0, 0, 1], Dom::ZZ);
    assert!(matches!(
        ring.exquo(
            &polynomial(&[1], &ring.dom),
            &polynomial(&[1, 0], &ring.dom)
        ),
        Err(PolyError::ExactQuotientFailed)
    ));
}

#[test]
fn products_past_the_work_limit_have_a_stand_in() {
    let e = extension(&[1, 0, -2], Dom::QQ);
    let a = polynomial(&[1, 1], &e.dom);
    let (_, used) = bela_par::work::limited(1, || {
        bela_par::work::charge(2);
        (e.mul(&a, &a), e.pow(&a, 5))
    });
    assert!(used.is_none());
}
