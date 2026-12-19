use super::*;
#[test]
fn primitive_false_zero_predicate_differs_from_symbolic_false() {
    let c = Context::new();
    let boolean = c.symbol("f"); // predicate/type distinction is independent of its DAG payload
    assert!(Image::boolean(boolean.clone(), false).equal_zero);
    assert!(!Image::symbolic(&c, boolean.clone()).equal_zero);
    assert!(Image::float(boolean.clone(), 0.0).equal_zero);
    assert!(Image::float(boolean.clone(), -0.0).equal_zero);
    assert!(!Image::float(boolean.clone(), f64::NAN).equal_zero);
    assert!(Image::complex(boolean.clone(), num_complex::Complex64::new(-0.0, 0.0)).equal_zero);
    assert!(!Image::complex(boolean, num_complex::Complex64::new(0.0, f64::NAN)).equal_zero);
    let a = Array {
        shape: vec![3],
        storage: Storage::Sparse([(1, c.int(7))].into()),
    };
    let mut calls = 0;
    let out = applyfunc_typed(&c, &a, &[1], |_, _| {
        calls += 1;
        Ok(Image::boolean(c.zero(), false))
    })
    .unwrap();
    assert_eq!(calls, 2);
    assert!(matches!(out.storage,Storage::Sparse(v) if v.is_empty()));
}
