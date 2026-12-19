use super::*;
#[test]
fn powers_integer_polar_zero_and_overflow() {
    let zero = Complex64::new(-0.0, -0.0);
    let one = Complex64::new(1.0, 0.0);
    assert_eq!(power(zero, Complex64::new(0.0, 0.0)).unwrap(), one);
    for exponent in [-101.0, -100.0, -1.0] {
        assert!(matches!(
            power(zero, Complex64::new(exponent, 0.0)),
            Err(Error::ZeroDivision(_))
        ));
    }
    assert!(matches!(
        power(zero, Complex64::new(1.0, 1.0)),
        Err(Error::ZeroDivision(_))
    ));
    assert_eq!(
        power(zero, Complex64::new(f64::NAN, 0.0)).unwrap(),
        Complex64::new(0.0, 0.0)
    );
    assert_eq!(
        power(Complex64::new(2.0, 3.0), Complex64::new(2.0, 0.0)).unwrap(),
        Complex64::new(-5.0, 12.0)
    );
    for exponent in [-100.0, -99.0, 0.0, 99.0, 100.0] {
        let n = power(Complex64::new(-1.0, 0.0), Complex64::new(exponent, 0.0)).unwrap();
        assert_eq!(n.re, if exponent as i32 % 2 == 0 { 1.0 } else { -1.0 });
        assert_eq!(n.im, 0.0);
    }
    assert!(matches!(
        power(Complex64::new(f64::MAX, 0.0), Complex64::new(2.0, 0.0)),
        Err(Error::Overflow(_))
    ));
    let polar = power(Complex64::new(1.5, 1.5), Complex64::new(0.0, -1.0)).unwrap();
    assert!((polar.re - 1.6017473621211895).abs() < 1e-15);
    assert!((polar.im + 1.4982932853427466).abs() < 1e-15);
    #[cfg(target_vendor = "apple")]
    assert_eq!(polar.im.to_bits(), (-1.4982932853427466_f64).to_bits());
}
#[test]
fn quotient_recovers_nonfinite_and_rejects_zero() {
    let finite = Complex64::new(3.0, 4.0);
    for zero in [Complex64::new(0.0, 0.0), Complex64::new(-0.0, -0.0)] {
        assert!(matches!(divide(finite, zero), Err(Error::ZeroDivision(_))));
        assert!(matches!(
            divide_real(zero, 1.0, true),
            Err(Error::ZeroDivision(_))
        ));
    }
    assert!(matches!(
        divide_real(finite, -0.0, false),
        Err(Error::ZeroDivision(_))
    ));
    let inf = Complex64::new(f64::INFINITY, f64::NAN);
    let zero = divide(finite, inf).unwrap();
    assert_eq!(zero.re.to_bits(), 0);
    assert_eq!(zero.im.to_bits(), 0);
    let recovered = divide(Complex64::new(f64::INFINITY, 1.0), finite).unwrap();
    assert_eq!(recovered.re, f64::INFINITY);
    assert_eq!(recovered.im, f64::NEG_INFINITY);
    let nan = divide(finite, Complex64::new(f64::NAN, 0.0)).unwrap();
    assert!(nan.re.is_nan() && nan.im.is_nan());
    let scaled = multiply_real(Complex64::new(0.0, f64::INFINITY), 2.0);
    assert_eq!(scaled.re.to_bits(), 0);
    assert_eq!(scaled.im, f64::INFINITY);
}
#[test]
fn quotient_fusion_probe_matches_target_default() {
    let z = quotient_probe();
    let r = divide(z, z).unwrap();
    assert_eq!(detect_quotient_fusion(r), cfg!(target_arch = "aarch64"));
    let expected_im = if cfg!(target_arch = "aarch64") {
        (-1.0_f64 / 2.0_f64.powi(54)) / (13.0 / 6.0)
    } else {
        0.0
    };
    assert_eq!(r.im, expected_im);
}
#[test]
fn mixed_real_slots_preserve_imaginary_bits() {
    for bits in [0u64, 1 << 63, 0xfff8000000000042, 0x7ff0000000000001] {
        let n = Complex64::new(1.0, f64::from_bits(bits));
        for (subtract, reverse) in [(false, false), (false, true), (true, false)] {
            assert_eq!(add_sub_real(n, 2.0, subtract, reverse).im.to_bits(), bits);
        }
        assert_eq!(
            add_sub_real(n, 2.0, true, true).im.to_bits(),
            bits ^ (1 << 63)
        );
    }
    let n = Complex64::new(1.0, -0.0);
    let m = Complex64::new(2.0, 0.0);
    assert_eq!(add_sub(n, m, false).im.to_bits(), 0);
    assert_eq!(add_sub(n, m, true).im.to_bits(), 1 << 63);
}
#[test]
fn representation_preserves_signed_zero_and_nan_spelling() {
    assert_eq!(repr(Complex64::new(-0.0, -0.0)), "(-0-0j)");
    assert_eq!(repr(Complex64::new(0.0, -0.0)), "-0j");
    assert_eq!(repr(Complex64::new(1.5, -f64::NAN)), "(1.5+nanj)");
    assert_eq!(repr(Complex64::new(0.0, f64::INFINITY)), "infj");
}
#[test]
fn magnitude_recovers_infinity_and_reports_finite_overflow() {
    assert_eq!(magnitude(Complex64::new(3.0, 4.0)).unwrap(), 5.0);
    assert_eq!(
        magnitude(Complex64::new(f64::INFINITY, f64::NAN)).unwrap(),
        f64::INFINITY
    );
    assert!(matches!(
        magnitude(Complex64::new(f64::MAX, f64::MAX)),
        Err(Error::Overflow(_))
    ));
}
