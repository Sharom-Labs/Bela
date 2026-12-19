use super::*;
#[test]
fn canonical_module_cache_retains_mutable_matrix_aliases() {
    let c = crate::protocols::native_ctx();
    let args = crate::bind::<String>(&XGATE_GET_TARGET_MATRIX, vec![Value::None], vec![]).unwrap();
    let first = XGATE_GET_TARGET_MATRIX.run(&c, &args).unwrap();
    let second = XGATE_GET_TARGET_MATRIX.run(&c, &args).unwrap();
    assert!(c.host.same_object(&first, &second));
    let Value::Shared(object) = &first else {
        panic!("expected owned matrix")
    };
    let state = object
        .typed::<bela_core::matrix_data::MatrixStorage>()
        .unwrap();
    state.lock().unwrap().set(0, 0, c.core.integer(23));
    let again = XGATE_GET_TARGET_MATRIX.run(&c, &args).unwrap();
    assert!(c.host.same_object(&first, &again));
    assert!(again.py_repr().unwrap().contains("23"));
    state.lock().unwrap().set(0, 0, c.core.zero());
    let cache = native_cache().unwrap();
    assert_eq!(
        attr::get(&c, &cache, "dtype").unwrap().py_str().unwrap(),
        "complex"
    );
}
