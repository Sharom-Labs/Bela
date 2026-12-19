use super::*;
fn construct(c: &Ctx<'_>, spec: &'static ClassSpec, args: &[Value]) -> Value {
    crate::class_identity::Identity::construct(&spec.identity(), c, args, &[]).unwrap()
}
#[test]
fn variable_native_range_and_state() {
    let c = crate::protocols::native_ctx();
    let b = construct(&c, &CLASS, &[Value::int(3)]);
    assert_eq!(
        attr::call(&c, &b, "__len__", vec![])
            .unwrap()
            .py_repr()
            .unwrap(),
        "3"
    );
    let state = attr::call(&c, &b, "state", vec![Value::int(2)]).unwrap();
    assert_eq!(state.py_repr().unwrap(), "FockState((2,))");
    let empty = construct(&c, &CLASS, &[Value::int(-2)]);
    assert_eq!(
        attr::get(&c, &empty, "basis").unwrap().py_repr().unwrap(),
        "[]"
    );
}
#[test]
fn fixed_native_locations_preserve_source_zero_particle_behavior() {
    let c = crate::protocols::native_ctx();
    for (particles, expected) in [
        (0, "[(), ()]"),
        (1, "[(0,), (1,)]"),
        (2, "[(0, 0), (1, 0), (1, 1)]"),
    ] {
        let b = construct(&c, &FIXED_CLASS, &[Value::int(particles), Value::int(2)]);
        let locations = attr::get(&c, &b, "particle_locations").unwrap();
        assert_eq!(locations.py_repr().unwrap(), expected);
    }
}
