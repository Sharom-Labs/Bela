//! The polylogarithm of a positive integer order in double precision, that of
//! order 1 as `-log(1 - z)`, and the others by
//! `Li_s(z) = z/(s-1)! * integral((-log(t))**(s-1)/(1 - z*t), t, 0, 1)`, all cut
//! along the reals past 1 and from below there.
use num_complex::Complex64;

use super::tanh_sinh::{Path, integrals};
use super::{ROUNDING, Value};

const CANCELLATION: f64 = 1e3;

pub(super) fn value(s: Complex64, z: Complex64) -> Option<Value> {
    let order = s.re;
    if s == Complex64::from(1.0) {
        return first(z);
    }
    if s.im != 0.0 || order.fract() != 0.0 || !(2.0..=20.0).contains(&order) || !z.is_finite() {
        return None;
    }
    let path = Path::among(&[z])?;
    let factorial: f64 = (1..order as u32).map(f64::from).product();
    let ([sum], [size], change) = integrals(
        path,
        // Powers of the logarithm slow the decay at 0.
        (0.6, 1.0),
        |at| {
            let power = (-at.ln_t).powi(order as i32 - 1);
            // Each form where it keeps the digits of a small result.
            let below = if at.t.norm() < 0.5 {
                1.0 - z * at.t
            } else {
                1.0 - z + z * at.rest
            };
            [power / below * at.t * at.rest]
        },
        |[sum]| *sum,
    )?;
    let scale = z / factorial;
    (size <= CANCELLATION * sum.norm()).then(|| Value {
        z: scale * sum,
        error: scale.norm() * (change + ROUNDING * size),
    })
}

fn first(z: Complex64) -> Option<Value> {
    let below = 1.0 - z;
    if !z.is_finite() || below.norm() == 0.0 {
        return None;
    }
    // In this form a small `z` keeps its digits.
    let size = if z.norm() < 0.5 {
        (z.norm_sqr() - 2.0 * z.re).ln_1p() / 2.0
    } else {
        below.norm().ln()
    };
    let found = -Complex64::new(size, below.im.atan2(below.re));
    let lost = z.norm() / below.norm().min(1.0);
    Some(Value {
        z: found,
        error: ROUNDING * (found.norm() + lost.min(1.0 / below.norm())),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `Li_s(z) + Li_s(-z) = 2**(1-s)*Li_s(z**2)`, and `Li_2(-1) = -pi**2/12`.
    #[test]
    fn the_square_relation_holds() {
        let n = |re, im| Complex64::new(re, im);
        for z in [
            n(0.3, 0.0),
            n(-0.2, 0.9),
            n(4.0, 3.0),
            n(0.0, 30.0),
            n(0.7, -0.6),
        ] {
            for s in 1..7 {
                let order = n(f64::from(s), 0.0);
                let li = |z| value(order, z).unwrap().z;
                let (sum, square) = (li(z) + li(-z), 2f64.powi(1 - s) * li(z * z));
                assert!((sum - square).norm() < 1e-11 * li(z).norm(), "{s} {z}");
            }
        }
        let at = value(n(2.0, 0.0), n(-1.0, 0.0)).unwrap().z;
        assert!((at + std::f64::consts::PI.powi(2) / 12.0).norm() < 1e-14);
        assert_eq!(value(n(2.0, 0.0), n(1.0, 0.0)), None);
        assert_eq!(value(n(1.0, 0.0), n(1.0, 0.0)), None);
        let on_cut = value(n(1.0, 0.0), n(3.0, 0.0)).unwrap().z;
        assert!((on_cut + n(2f64.ln(), std::f64::consts::PI)).norm() < 1e-14);
    }
}
