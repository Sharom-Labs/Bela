use super::*;
#[allow(unused_imports)]
use bela_native_matrix_support::MatrixHost as _;
#[test]
fn native_components_facts_and_calls() {
    bela_engine::install_all();
    let core = bela_core::Context::new();
    let c = Ctx::new(&core, &crate::NativeHost);
    let class = super::super::quaternion_object::QUATERNION.identity();
    let q = crate::class_identity::Identity::construct(
        &class,
        &c,
        &[Value::int(1), Value::int(2), Value::int(2), Value::int(0)],
        &[],
    )
    .unwrap();
    assert_eq!(
        attr::call(&c, &q, "scalar_part", vec![])
            .unwrap()
            .py_repr()
            .unwrap(),
        "1"
    );
    assert_eq!(
        attr::get(&c, &q, "is_commutative")
            .unwrap()
            .py_repr()
            .unwrap(),
        "False"
    );
    assert_eq!(
        attr::call(&c, &q, "norm", vec![])
            .unwrap()
            .py_repr()
            .unwrap(),
        "3"
    );
    assert_eq!(
        attr::call(&c, &q, "is_pure", vec![])
            .unwrap()
            .py_repr()
            .unwrap(),
        "False"
    );
    assert_eq!(
        attr::call(&c, &q, "is_zero_quaternion", vec![])
            .unwrap()
            .py_repr()
            .unwrap(),
        "False"
    );
    assert_eq!(q.py_str().unwrap(), "1 + 2*i + 2*j + 0*k");
    let vector = attr::call(&c, &q, "vector_part", vec![]).unwrap();
    assert_eq!(vector.py_str().unwrap(), "0 + 2*i + 2*j + 0*k");
    assert_eq!(attr::get(&c, &vector, "a").unwrap().py_repr().unwrap(), "0");
    assert_eq!(attr::get(&c, &vector, "b").unwrap().py_repr().unwrap(), "2");
    assert_eq!(
        attr::get(&c, &vector, "is_commutative")
            .unwrap()
            .py_repr()
            .unwrap(),
        "False"
    );
    assert_eq!(
        attr::get(&c, &vector, "_norm").unwrap().py_repr().unwrap(),
        "None"
    );
    let other_core = bela_core::Context::new();
    let other = Ctx::new(&other_core, &crate::NativeHost);
    assert_eq!(
        attr::call(&other, &q, "norm", vec![])
            .unwrap()
            .py_repr()
            .unwrap(),
        "3"
    );
    let matrix = attr::call(&c, &q, "to_Matrix", vec![]).unwrap();
    assert_eq!(c.host.matrix(&matrix).unwrap().data.len(), 4);
    assert_eq!(
        attr::call(&c, &q, "mensor", vec![])
            .unwrap()
            .py_repr()
            .unwrap(),
        "log(3)"
    );
}
