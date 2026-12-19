//! Mixed base tests execute against the real complete facade after retirement.
#[allow(unused_imports)]
use crate::ValueExt as _;
use num_bigint::BigInt;
use bela_core::Context;
use bela_native_base::{Ctx, NativeHost, Value};
use bela_native_polys as owner;
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};

mod context {
    use super::*;
    mod protocols {
        use super::*;
        use bela_native_base::context::protocols::*;
        mod exact_coefficient_equality_tests {
            use super::*;
            use bela_polys::domain::{Coef, Dom};
            #[test]
            fn exact_domain_coefficients_equal_plain_numbers() {
                let element = |dom, coef| {
                    Value::Elem(std::sync::Arc::new(owner::Element {
                        rational_source: Default::default(),
                        parent: None,
                        dom,
                        coef,
                    }))
                };
                let integer = element(Dom::ZZ, Coef::Int(BigInt::from(1)));
                let rational = element(
                    Dom::QQ,
                    Coef::Rat(num_rational::BigRational::from_integer(BigInt::from(1))),
                );
                for coefficient in [integer, rational] {
                    assert!(native_eq(&coefficient, &Value::int(1)));
                    assert!(native_eq(&Value::int(1), &coefficient));
                    assert!(native_eq(&coefficient, &Value::Bool(true)));
                    assert!(!native_eq(&coefficient, &Value::int(2)));
                    assert!(native_eq(
                        &Value::List(vec![coefficient]),
                        &Value::List(vec![Value::int(1)])
                    ));
                }
            }
        }
    }
    mod conversion {
        use super::*;
        use bela_native_base::context::conversion::*;
        mod matrix_snapshot_tests {
            use super::*;
            use bela_polytools::prelude::{PolyBasicContext, PolyConversionContext};
            #[test]
            fn polynomial_sympification_imports_the_complete_node() {
                let source = Context::new();
                let target = Context::new();
                let x = source.symbol("x");
                for expression in [source.zero(), source.add_(vec![x.clone(), source.one()])] {
                    let Ok(polynomial) = source
                        .poly_from_expr(&expression, std::slice::from_ref(&x))
                        .unwrap()
                    else {
                        panic!("expected a polynomial");
                    };
                    for pure in [false, true] {
                        let value = Value::poly(polynomial.clone(), pure);
                        let node = value.to_expr().unwrap();
                        assert!(source.owns(&node));
                        let Value::Payload(payload) = &value else {
                            panic!("expected owner transport");
                        };
                        assert!(
                            bela_native_base::registry::services::<
                                bela_native_base::context::conversion::LegacyConversions,
                            >()
                            .any(|protocol| protocol
                                .descriptors
                                .iter()
                                .any(|descriptor| {
                                    std::ptr::eq(descriptor(), payload.descriptor())
                                })),
                            "the complete facade must install this exact owner's conversion metadata"
                        );
                        let converted = native_sympify(&target, &value).unwrap();
                        assert!(target.owns(&converted));
                        assert!(converted.args().iter().all(|a| target.owns(a)));
                        let restored = native_sympify(&source, &Value::Expr(converted)).unwrap();
                        assert_eq!(source.poly_of_node(&restored).unwrap(), polynomial);
                    }
                }
            }
        }
    }
}
mod raw_ops {
    use super::*;
    use bela_native_base::raw_ops::*;
    mod tests {
        use super::*;
        fn c() -> Ctx<'static> {
            Ctx::new(Context::global(), &NativeHost)
        }
        #[test]
        fn raw_negation_uses_existing_domain_leaf_kernel() {
            use bela_polys::domain::{Coef, Dom};
            let c = c();
            let coefficient = Coef::Rat(num_rational::BigRational::new(1.into(), 2.into()));
            let value = Value::element(&Dom::QQ, coefficient.clone());
            let result = negate(&c, &value).unwrap();
            assert!(crate::native_eq(
                &result,
                &Value::element(&Dom::QQ, Dom::QQ.neg(&coefficient))
            ));
            assert!(negate(&c, &Value::None).is_err());
        }
        #[test]
        fn python_mpq_has_no_modulo_slot() {
            use bela_polys::domain::{Coef, Dom};
            let c = c();
            let q = Value::element(
                &Dom::QQ,
                Coef::Rat(num_rational::BigRational::new(1.into(), 2.into())),
            );
            for n in [0, 1, -3] {
                let error = remainder(&c, &q, &Value::int(n)).unwrap_err();
                assert!(
                    error
                        .to_string()
                        .contains("unsupported operand type(s) for %: 'PythonMPQ' and 'int'")
                );
            }
        }
    }
}
