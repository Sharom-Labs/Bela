use super::*;
use crate::rings::{Gen, PolyRing};

#[test]
fn cancel_keeps_coprime_factors_and_removes_shared_factors() {
    for dom in [Dom::ZZ, Dom::QQ, Dom::ZZ_I, Dom::QQ_I] {
        let ring = PolyRing::new(vec![Gen::named("x"), Gen::named("y")], dom.clone());
        let x = SPoly::generator(&ring, 0);
        let y = SPoly::generator(&ring, 1);
        let one = SPoly::one(&ring);
        let lead = if matches!(dom, Dom::ZZ_I | Dom::QQ_I) {
            // The leading coefficient drops out in one split residue field.
            // Cancellation must still preserve it in the exact answer.
            dom.convert_from(
                &Coef::GInt(Box::new(((-569_522_298).into(), 1.into()))),
                &Dom::ZZ_I,
            )
            .unwrap()
        } else {
            dom.from_int(1)
        };
        let a = x.mul(&x).mul_ground(&lead).add(&y).add(&one);
        let b = x.add(&y.mul(&y)).add(&one);
        let common = x.add(&y).sub(&one);
        let scalar = dom.from_int(9);
        let p = a.mul_ground(&scalar);
        let q = b.mul_ground(&scalar);
        assert_eq!(p.cancel(&q).unwrap(), (a.clone(), b.clone()));
        assert_eq!(p.mul(&common).cancel(&q.mul(&common)).unwrap(), (a, b));
    }
}
