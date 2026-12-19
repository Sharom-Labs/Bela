use super::*;
use crate::rings::Gen;

#[test]
fn composite_unification_rejects_overlapping_ground_generators() {
    let x = Gen::named("x");
    let y = Gen::named("y");
    let z = Gen::named("z");
    let ground = Dom::Frac(PolyRing::new(vec![x.clone()], Dom::QQ));
    let matrix_ring = Dom::Poly(PolyRing::new(vec![y], ground));
    let scalar_field = Dom::Frac(PolyRing::new(vec![x, z], Dom::QQ));
    for (a, b) in [(&matrix_ring, &scalar_field), (&scalar_field, &matrix_ring)] {
        assert_eq!(
            a.unify(b, None),
            Err(PolyError::Other(
                "GeneratorsError: polynomial ring and it's ground domain share generators".into()
            ))
        );
    }
}
