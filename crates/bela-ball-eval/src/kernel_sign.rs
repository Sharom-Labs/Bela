//! The kernel's certified sign test (`bela_core::ext::certified_sign`):
//! the assumptions ask it instead of trusting a rounded evalf that came
//! out exactly zero or infinite. Also its certified finiteness test
//! (`bela_core::ext::certified_finite`).

use bela_core::Expr;
use bela_core::ext::certified_finite;
use bela_core::ext::certified_sign::{self, CertifiedSign};

/// The precision cap of one kernel sign query: enough to separate
/// `acosh(1 + 10**-300)` from zero, bounded so a genuine zero (which never
/// certifies) costs at most a few doublings from 64 bits.
const KERNEL_SIGN_BITS: u32 = 4096;

fn sign(e: &Expr) -> CertifiedSign {
    match crate::certified_sign(e, KERNEL_SIGN_BITS) {
        Ok(evaluation) if evaluation.certified() => match evaluation.sign {
            crate::Sign::Positive => CertifiedSign::Positive,
            crate::Sign::Negative => CertifiedSign::Negative,
            crate::Sign::ZeroExcluded | crate::Sign::Unknown => CertifiedSign::Unknown,
        },
        _ => CertifiedSign::Unknown,
    }
}

/// Working precisions of one kernel finiteness query. Any enclosure is a
/// finite rectangle, so the first success decides; a second, wider attempt
/// only rescues a log or power argument whose 64-bit ball touched zero or a
/// branch cut.
const KERNEL_FINITE_BITS: [u32; 2] = [64, 256];

fn finite(e: &Expr) -> bool {
    for bits in KERNEL_FINITE_BITS {
        match crate::evaluate_complex_at(e, &[], bits) {
            Ok(_) => return true,
            // Only a numeric failure can go away at a higher precision.
            Err(crate::Failure::Ball(_)) => {}
            Err(_) => return false,
        }
    }
    false
}

/// Prove reality and the ordering independently: an imaginary interval
/// containing zero is not enough, nor is a real difference of two numbers.
fn compare(lhs: &Expr, rhs: &Expr) -> Option<std::cmp::Ordering> {
    use std::cmp::Ordering;

    for bits in [64, 256, 1024] {
        let evaluate = |e| match crate::evaluate_complex_at(e, &[], bits) {
            Ok(v) => Some(Some(v)),
            Err(crate::Failure::Ball(_)) => Some(None),
            Err(_) => None,
        };
        let (Some(left), Some(right)) = (evaluate(lhs)?, evaluate(rhs)?) else {
            continue;
        };
        if [&left.im, &right.im]
            .iter()
            .any(|im| !im.is_exact() || !im.midpoint().is_zero())
        {
            continue;
        }
        let (a, b) = left.re.bounds().ok()?;
        let (c, d) = right.re.bounds().ok()?;
        if b.compare(&c).ok()? == Ordering::Less {
            return Some(Ordering::Less);
        }
        if a.compare(&d).ok()? == Ordering::Greater {
            return Some(Ordering::Greater);
        }
    }
    None
}

/// Register the certified numeric tests with the kernel (idempotent).
pub fn install() {
    certified_sign::register(sign);
    certified_sign::register_compare(compare);
    certified_sign::register_zero(crate::algebraic_zero);
    certified_finite::register(finite);
}
