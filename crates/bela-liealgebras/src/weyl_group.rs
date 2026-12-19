//! SymPy's `WeylGroup`: its generators, order and name. The matrix forms
//! of its elements are in [`super::weyl_matrix`].

use num_bigint::BigUint;

use super::cartan_type::{CartanType, Series};

/// `generators()`: `["r1", ..., "rn"]`.
pub fn generators(ct: &CartanType) -> Vec<String> {
    (1..=ct.rank()).map(|i| format!("r{i}")).collect()
}

/// The order of the Weyl group, exactly.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GroupOrder {
    pub value: BigUint,
    /// Whether SymPy gives it as an mpmath float (`fac(n+1)`, ...: the
    /// classical types) rather than an int (the exceptional ones).
    pub is_float: bool,
}

/// `group_order()`.
pub fn group_order(ct: &CartanType) -> GroupOrder {
    let n = ct.rank();
    let fac = |k: i64| -> BigUint { (1..=k.max(0) as u64).map(BigUint::from).product() };
    let pow2 = |k: i64| BigUint::from(1u8) << k.max(0) as u64;
    let (value, is_float) = match ct.series {
        Series::A => (fac(n + 1), true),
        Series::B | Series::C => (fac(n) * pow2(n), true),
        Series::D => (fac(n) * pow2(n - 1), true),
        Series::E => (
            BigUint::from(match n {
                6 => 51840u64,
                7 => 2903040,
                _ => 696729600,
            }),
            false,
        ),
        Series::F => (BigUint::from(1152u64), false),
        Series::G => (BigUint::from(12u64), false),
    };
    GroupOrder { value, is_float }
}

/// `group_name()`.
pub fn group_name(ct: &CartanType) -> String {
    let n = ct.rank();
    match ct.series {
        Series::A => format!(
            "S{}: the symmetric group acting on {} elements.",
            n + 1,
            n + 1
        ),
        Series::B | Series::C => {
            format!("The hyperoctahedral group acting on {} elements.", 2 * n)
        }
        Series::D => format!("The symmetry group of the {n}-dimensional demihypercube."),
        Series::E => format!("The symmetry group of the {n}-polytope."),
        Series::F => "The symmetry group of the 24-cell, or icositetrachoron.".to_string(),
        Series::G => {
            "D6, the dihedral group of order 12, and symmetry group of the hexagon.".to_string()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn orders() {
        let d4 = CartanType::new(Series::D, 4).unwrap();
        assert_eq!(group_order(&d4).value, BigUint::from(192u32));
        let b5 = CartanType::new(Series::B, 5).unwrap();
        assert_eq!(group_order(&b5).value, BigUint::from(3840u32));
        let e6 = CartanType::new(Series::E, 6).unwrap();
        assert!(!group_order(&e6).is_float);
        let a3 = CartanType::new(Series::A, 3).unwrap();
        assert_eq!(generators(&a3), ["r1", "r2", "r3"]);
        assert_eq!(
            group_name(&a3),
            "S4: the symmetric group acting on 4 elements."
        );
    }
}
