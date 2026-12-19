use super::*;

#[test]
fn toward_uses_the_displacement_and_detects_coincidence() {
    let c = Context::new();
    let origin = point(&c, vec![c.int(3), c.int(4)]).unwrap();
    let target = point(&c, vec![c.int(3), c.int(5)]).unwrap();
    let direction = vector(&c, vec![c.zero(), c.one()]).unwrap();
    let toward = ray(&c, &origin, Heading::Toward(&target)).unwrap();
    assert_eq!(
        toward,
        ray(&c, &origin, Heading::Direction(&direction)).unwrap()
    );
    assert_eq!(direction_is_unit(&c, &toward).unwrap(), Some(true));
    assert!(ray(&c, &origin, Heading::Toward(&origin)).is_err());
}

#[test]
fn unknown_direction_length_is_not_a_unit_fact() {
    let c = Context::new();
    let origin = point(&c, vec![c.zero(), c.zero()]).unwrap();
    let target = declare(&c, "q", &euclidean_space(&c, 2).unwrap())
        .unwrap()
        .unwrap();
    let value = ray(&c, &origin, Heading::Toward(&target)).unwrap();
    assert_eq!(direction_is_unit(&c, &value).unwrap(), None);
    assert!(!holes(&c, &value).unwrap().is_empty());
    assert!(c.subs(&value, &target, &origin).is_err());
    let further = point(&c, vec![c.int(3), c.int(4)]).unwrap();
    assert_eq!(
        direction_is_unit(&c, &c.subs(&value, &target, &further).unwrap()).unwrap(),
        Some(false)
    );
}
