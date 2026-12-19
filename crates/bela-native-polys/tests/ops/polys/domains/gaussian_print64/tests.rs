use super::*;
#[allow(unused_imports)]
use crate::ValueExt as _;
use num_rational::BigRational;
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_polys::domain::{Coef, Dom};

#[test]
fn native_gaussian_printing_uses_parent_metadata() {
    let c = Ctx::new(bela_core::Context::global(), &crate::NativeHost);
    let values = [
        (
            Value::element(&Dom::ZZ_I, Coef::GInt(Box::new((3.into(), (-2).into())))),
            "ZZ_I(3, -2)",
            "3 - 2*I",
        ),
        (
            Value::element(
                &Dom::QQ_I,
                Coef::GRat(Box::new((
                    BigRational::new(1.into(), 2.into()),
                    BigRational::new(2.into(), 3.into()),
                ))),
            ),
            "QQ_I(1/2, 2/3)",
            "1/2 + 2*I/3",
        ),
    ];
    for (value, representation, string) in values {
        for (op, expected) in [
            (&GAUSSIANELEMENT_DUNDER_REPR, representation),
            (&GAUSSIANELEMENT_DUNDER_STR, string),
        ] {
            let args = crate::bind(op, vec![value.clone()], Vec::<(String, Value)>::new()).unwrap();
            assert_eq!(
                c.host.to_str(&op.run(&c, &args).unwrap()).unwrap(),
                expected
            );
        }
    }
}
