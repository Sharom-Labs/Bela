//! A box from `shrink_certified` analyses its boundary only when needed;
//! the analysis, and every refinement after it, must be exactly what an
//! eager `refine_box` of the same box gives.

use super::*;
use crate::rootisolation::dup_isolate_complex_roots_sqf_blackbox;
use bela_polys::domain::Dom;
use bela_polys::sqfreetools::dup_sqf_part;

fn mid(x: &BigRational, y: &BigRational) -> BigRational {
    (x + y) / two()
}

#[test]
fn deferred_boundary_analysis_matches_eager() {
    let mut state = 0x5eed_u64;
    let mut next = |m: i64| {
        state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((state >> 33) % (2 * m as u64 + 1)) as i64 - m
    };
    let mut checked = 0;
    for _ in 0..40 {
        let degree = 3 + next(2).unsigned_abs() as usize;
        let mut f: Vec<Coef> = (0..=degree).map(|_| Coef::int(next(9))).collect();
        f[0] = Coef::int(1 + next(3).abs());
        let Ok(f) = dup_sqf_part(&f, &Dom::ZZ) else {
            continue;
        };
        let Ok(roots) = dup_isolate_complex_roots_sqf_blackbox(&f, &Dom::ZZ, None, None, None)
        else {
            continue;
        };
        for c in roots {
            let steps = next(4).unsigned_abs() as usize;
            let z = c.refine_step(steps).unwrap();
            // The bisected box, and one between it and the original that no
            // bisection produces; both hold the root strictly inside.
            let boxes = [
                ((z.ax(), z.ay()), (z.bx(), z.by())),
                (
                    (mid(&z.ax(), &c.ax()), mid(&z.ay(), &c.ay())),
                    (mid(&z.bx(), &c.bx()), mid(&z.by(), &c.by())),
                ),
            ];
            for (a, b) in boxes {
                // On the real axis nothing is deferred, so a rejected box is
                // rejected at once; above it the box holds the root strictly
                // inside and no other root, which the analysis accepts.
                let lower = if c.conj() { -&b.1 } else { a.1.clone() };
                let eager = c.refine_box(&a, &b);
                if !lower.is_positive() {
                    assert_eq!(c.shrink_certified(&a, &b).is_ok(), eager.is_ok());
                }
                let Ok(eager) = eager else {
                    assert!(!lower.is_positive(), "{c} rejects {a:?} {b:?}");
                    continue;
                };
                let lazy = c.shrink_certified(&a, &b).unwrap();
                assert_eq!(lazy.as_tuple(), eager.as_tuple());
                // Refine the deferred box first, so that equality below does
                // not trigger its analysis.
                assert_eq!(
                    lazy.refine_step(3).unwrap().to_string(),
                    eager.refine_step(3).unwrap().to_string()
                );
                assert_eq!(lazy.side_roots().unwrap(), eager.side_roots().unwrap());
                assert_eq!(lazy, eager);
                assert_eq!(lazy.conjugate(), eager.conjugate());
                checked += 1;
            }
        }
    }
    assert!(checked > 50, "{checked}");
}
