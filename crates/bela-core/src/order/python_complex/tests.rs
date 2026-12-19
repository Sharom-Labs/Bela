use super::*;

#[test]
fn infinity_recovery_and_legacy_products() {
    let inf_nan = Complex64::new(f64::INFINITY, f64::NAN);
    let one_one = Complex64::new(1.0, 1.0);
    assert_eq!(
        product(inf_nan, one_one, true, ProductForm::Plain),
        Complex64::new(f64::INFINITY, f64::INFINITY)
    );
    assert_eq!(
        product(one_one, inf_nan, true, ProductForm::Plain),
        Complex64::new(f64::INFINITY, f64::INFINITY)
    );
    let legacy = product(inf_nan, one_one, false, ProductForm::Plain);
    assert!(legacy.re.is_nan() && legacy.im.is_nan());
    let zero_inf = product(Complex64::new(0.0, 0.0), inf_nan, true, ProductForm::Plain);
    assert!(zero_inf.re.is_nan() && zero_inf.im.is_nan());
    for recover in [false, true] {
        assert_eq!(
            product(
                Complex64::new(2.0, -3.0),
                one_one,
                recover,
                ProductForm::Plain
            ),
            Complex64::new(5.0, -1.0)
        );
    }
}

/// CPython 3.12/3.13 on macOS arm64: clang contracts `_Py_c_prod`.
#[test]
fn fused_products() {
    let (z, w) = ProductForm::probes()[0];
    let fused = product(z, w, false, ProductForm::FusedFirst);
    assert_eq!(fused.re, 0.411955693578216);
    assert_eq!(fused.im, -5.662674219359959e-18);
    assert_eq!(product(z, w, true, ProductForm::Plain).im, 0.0);
    for form in ProductForm::ALL {
        let products: Vec<_> = ProductForm::probes()
            .iter()
            .map(|&(z, w)| form.parts(z, w))
            .collect();
        assert_eq!(ProductForm::detect(&products), form);
    }
}
