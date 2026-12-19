use super::*;

#[test]
fn ordered_plane_witnesses_set_the_signed_side() {
    let c = Context::new();
    let p = |x: i64, y: i64, z: i64| point(&c, vec![c.int(x), c.int(y), c.int(z)]).unwrap();
    let a = p(1, 2, 3);
    let b = p(4, 2, 3);
    let q = p(1, 4, 3);
    let positive = through(&c, &a, &b, &q).unwrap();
    let negative = through(&c, &a, &q, &b).unwrap();
    assert_eq!(contains(&c, &positive, &q).unwrap(), Some(true));
    assert_eq!(contains(&c, &positive, &p(1, 2, 9)).unwrap(), Some(false));
    assert!(transforms::is_covector(&normal(&c, &positive).unwrap()));
    assert_eq!(
        signed_distance(&c, &positive, &p(1, 2, 9)).unwrap(),
        c.int(6)
    );
    assert_eq!(
        signed_distance(&c, &negative, &p(1, 2, 9)).unwrap(),
        c.int(-6)
    );
    assert!(through(&c, &a, &b, &p(7, 2, 3)).is_err());
}
