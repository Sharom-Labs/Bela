//! Hyperbolic and trigonometric functions of complex numbers in double
//! precision, also where `cosh` and `sinh` are too large for it.

use num_complex::Complex64;

/// From here on `exp(-2*x)` is nothing next to 1, and `cosh` is far from
/// overflow.
const LARGE: f64 = 20.0;

/// `z` or `-z`, whichever has the positive real part, if that is large.
fn large(z: Complex64) -> Option<(f64, Complex64)> {
    if z.re > LARGE {
        Some((1.0, z))
    } else if z.re < -LARGE {
        Some((-1.0, -z))
    } else {
        None
    }
}

pub(crate) fn tanh(z: Complex64) -> Complex64 {
    match large(z) {
        Some((sign, w)) => (1.0 - 2.0 * (-2.0 * w).exp()) * sign,
        None => z.tanh(),
    }
}

pub(crate) fn sech(z: Complex64) -> Complex64 {
    match large(z) {
        Some((_, w)) => 2.0 * (-w).exp(),
        None => z.cosh().inv(),
    }
}

pub(crate) fn csch(z: Complex64) -> Complex64 {
    match large(z) {
        Some((sign, w)) => 2.0 * (-w).exp() * sign,
        None => z.sinh().inv(),
    }
}

/// `I*z`.
fn turned(z: Complex64) -> Complex64 {
    Complex64::new(-z.im, z.re)
}

pub(crate) fn tan(z: Complex64) -> Complex64 {
    if z.im.abs() > LARGE {
        -turned(tanh(turned(z)))
    } else {
        z.tan()
    }
}

pub(crate) fn sec(z: Complex64) -> Complex64 {
    if z.im.abs() > LARGE {
        sech(turned(z))
    } else {
        z.cos().inv()
    }
}

pub(crate) fn csc(z: Complex64) -> Complex64 {
    if z.im.abs() > LARGE {
        turned(csch(turned(z)))
    } else {
        z.sin().inv()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: Complex64, b: Complex64) -> bool {
        (a - b).norm() <= 1e-13 * b.norm()
    }

    #[test]
    fn large_arguments_agree_with_the_definitions() {
        for (x, y) in [(25.0, 1.0), (-25.0, 1.0), (40.0, -2.5), (-300.0, 0.3)] {
            let z = Complex64::new(x, y);
            assert!(close(sech(z), z.cosh().inv()), "sech({z})");
            assert!(close(csch(z), z.sinh().inv()), "csch({z})");
            assert!(close(tanh(z), z.sinh() / z.cosh()), "tanh({z})");
            let z = Complex64::new(y, x);
            assert!(close(sec(z), z.cos().inv()), "sec({z})");
            assert!(close(csc(z), z.sin().inv()), "csc({z})");
            assert!(close(tan(z), z.sin() / z.cos()), "tan({z})");
        }
    }

    #[test]
    fn huge_arguments_have_a_value() {
        for x in [1e3, -1e3, 1e300] {
            let z = Complex64::new(x, 1.0);
            assert_eq!(sech(z).norm(), 0.0);
            assert_eq!(csch(z).norm(), 0.0);
            assert_eq!(tanh(z), Complex64::new(x.signum(), 0.0));
            let z = Complex64::new(1.0, x);
            assert_eq!(sec(z).norm(), 0.0);
            assert_eq!(csc(z).norm(), 0.0);
            assert_eq!(tan(z), Complex64::new(0.0, x.signum()));
        }
    }
}
