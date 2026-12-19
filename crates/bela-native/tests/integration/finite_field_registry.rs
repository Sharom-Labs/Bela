//! Both registration styles keep the same canonical descriptor in the facade.
use bela_native::ops::polys::{galois::GF_GCD, gf_raw8::GF_INT};

#[test]
fn finite_field_registration_uses_original_descriptors() {
    for op in [&GF_GCD, &GF_INT] {
        assert!(std::ptr::eq(bela_native::find(op.sympy).unwrap(), op));
        assert_eq!(
            bela_native::OPS
                .iter()
                .filter(|o| o.sympy == op.sympy)
                .count(),
            1,
        );
    }
}
