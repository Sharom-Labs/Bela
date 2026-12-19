use super::*;
#[allow(unused_imports)]
use crate::ValueExt as _;
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
fn construct(c: &Ctx<'_>, key: &str, args: &[Value]) -> Value {
    let spec = class::spec(key).unwrap();
    crate::class_identity::Identity::construct(&spec.identity(), c, args, &[]).unwrap()
}
#[test]
fn dense_fraction_native_slots_arithmetic_and_local_function() {
    use bela_polys::domain::Dom;
    let c = crate::protocols::native_ctx();
    let f = construct(
        &c,
        "sympy.polys.polyclasses.DMF",
        &[
            Value::Tuple(vec![
                Value::List(vec![Value::int(1), Value::int(0)]),
                Value::List(vec![Value::int(1), Value::int(1)]),
            ]),
            Value::Domain(Dom::ZZ),
        ],
    );
    let two = attr::call(&c, &f, "add", vec![f.clone()]).unwrap();
    assert_eq!(two.py_repr().unwrap(), "DMF(([2, 0], [1, 1]), ZZ)");
    let copy = attr::call(&c, &f, "__getstate__", vec![]).unwrap();
    assert_eq!(crate::object::slot::len(&c, &copy).unwrap(), 4);
    let g = construct(
        &c,
        "sympy.polys.polyclasses.DMF",
        &[Value::List(vec![Value::int(1)]), Value::Domain(Dom::QQ)],
    );
    let unified = attr::call(&c, &f, "frac_unify", vec![g]).unwrap();
    let unified = crate::object::iter::items(&c, &unified).unwrap();
    let result = c
        .host
        .call_object(
            &unified[2],
            vec![
                Value::List(vec![Value::int(2)]),
                Value::List(vec![Value::int(1)]),
            ],
        )
        .unwrap();
    assert_eq!(
        attr::get(&c, &result, "dom").unwrap().py_repr().unwrap(),
        "QQ"
    );
}
