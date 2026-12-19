use super::{Dimension, DimensionSystem};
use num_rational::BigRational as Q;
use proptest::prelude::*;

fn si(exponents: [i32; 7]) -> Dimension {
    Dimension::new(
        DimensionSystem::Si,
        exponents
            .map(|exponent| Q::from_integer(exponent.into()))
            .into(),
    )
    .unwrap()
}

#[test]
fn dimensions_distinguish_mass_and_length_and_compute_force() {
    let length = si([1, 0, 0, 0, 0, 0, 0]);
    let mass = si([0, 1, 0, 0, 0, 0, 0]);
    let time = si([0, 0, 1, 0, 0, 0, 0]);
    assert!(length.require_same(&mass).is_err());
    let acceleration = length.divide(&time.multiply(&time).unwrap()).unwrap();
    let force = mass.multiply(&acceleration).unwrap();
    assert_eq!(force, si([1, 1, -2, 0, 0, 0, 0]));
}

proptest! {
    #[test]
    fn exact_dimensions_cancel_and_fractional_powers_compose(
        a in prop::array::uniform7(-5i32..6),
        b in prop::array::uniform7(-5i32..6),
        p in -5i32..6,
        q in 1i32..6,
    ) {
        let a = si(a);
        let b = si(b);
        let exponent = Q::new(p.into(), q.into());
        let product = a.multiply(&b).unwrap();
        prop_assert_eq!(product.divide(&b).unwrap(), a.clone());
        prop_assert_eq!(a.divide(&a).unwrap(), Dimension::DIMENSIONLESS);
        prop_assert_eq!(
            product.power(&exponent),
            a.power(&exponent).multiply(&b.power(&exponent)).unwrap(),
        );
        prop_assert_eq!(
            a.power(&exponent).power(&Q::from_integer(q.into())),
            a.power(&Q::from_integer(p.into())),
        );
    }
}
