use super::*;
#[allow(unused_imports)]
use crate::ValueExt as _;
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_polys::domain::{Coef, Dom};
#[test]
fn native_gaussian_coordinates_truth_and_positive_identity() {
    let c = Ctx::new(bela_core::Context::global(), &crate::NativeHost);
    for (x, y) in [(0, 0), (0, 2), (3, 0), (-2, 3)] {
        let value = Value::element(&Dom::ZZ_I, Coef::GInt(Box::new((x.into(), y.into()))));
        let args = crate::bind(
            &GAUSSIANELEMENT_DUNDER_POS,
            vec![value.clone()],
            Vec::<(String, Value)>::new(),
        )
        .unwrap();
        let positive = GAUSSIANELEMENT_DUNDER_POS.run(&c, &args).unwrap();
        assert!(c.host.same_object(&positive, &value));
        let truth = GAUSSIANELEMENT_DUNDER_BOOL.run(&c, &args).unwrap();
        assert!(matches!(truth, Value::Bool(t) if t == (x != 0 || y != 0)));
        let hash = GAUSSIANELEMENT_DUNDER_HASH.run(&c, &args).unwrap();
        assert_eq!(
            c.host.to_str(&hash).unwrap(),
            c.host
                .hash_value(&Value::Tuple(vec![Value::int(x), Value::int(y)]))
                .unwrap()
                .to_string()
        );
    }
}
