use super::*;

#[test]
fn membership_coordinate_handles_units_and_nonunits() {
    assert_eq!(
        power_coordinate(&2.into(), &1.into(), &5.into()).unwrap(),
        Some(3.into())
    );
    assert_eq!(
        power_coordinate(&2.into(), &4.into(), &6.into()).unwrap(),
        Some(2.into())
    );
    assert_eq!(
        power_coordinate(&2.into(), &3.into(), &6.into()).unwrap(),
        None
    );
}
