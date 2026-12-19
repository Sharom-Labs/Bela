use super::*;
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};

#[test]
fn native_string_is_not_repr_and_does_not_change_container_repr() {
    let c = crate::protocols::native_ctx();
    let value = base::construct(
        &c,
        &Value::ClassIdentity(CLASS.identity()),
        vec![Value::Tuple(vec![Value::int(2), Value::int(3)])],
        vec![],
    )
    .unwrap();
    assert_eq!(value.py_str().unwrap(), "Monomial((2, 3))");
    assert!(
        value
            .py_repr()
            .unwrap()
            .starts_with("<sympy.polys.monomials.Monomial object")
    );
    assert!(
        Value::Tuple(vec![value])
            .py_str()
            .unwrap()
            .starts_with("(<sympy.polys.monomials.Monomial object")
    );
}
