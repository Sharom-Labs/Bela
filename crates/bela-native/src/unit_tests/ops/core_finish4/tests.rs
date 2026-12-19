use crate::op::Lit;
#[test]
fn float_default_signature_uses_python_exponents() {
    assert_eq!(Lit::Float(1e-5).repr(), "1e-05");
    assert_eq!(Lit::Float(1e-8).repr(), "1e-08");
    assert_eq!(Lit::Float(1e16).repr(), "1e+16");
    assert_eq!(Lit::Float(-0.0).repr(), "-0.0");
}
