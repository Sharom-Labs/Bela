//! The branch of `R_J` found with machine numbers against the integral along
//! the path, with all digits.

use super::super::super::ctx::set_prec;
use super::*;

/// Numbers `(re, im)` in tenths, spread over all quadrants.
fn arguments(seed: i64) -> [V; 4] {
    let part = |k: i64| V::q((seed * k * k + 31 * k + 7 * seed) % 83 - 41, 10).cv();
    let number = |k: i64| part(k) + part(k + 5) * V::j();
    // As in `elliptic_pi`, one argument is 1.
    [number(1), number(2), V::one(), number(3)]
}

#[test]
fn machine_numbers_find_the_branch() {
    let _guard = PrecGuard::new();
    set_prec(80);
    let tolerance = V::eps() * 1024;
    let (mut machine, mut moved) = (0, 0);
    for seed in 1..=60 {
        let [x, y, z, p] = arguments(seed);
        if rj_ok(&x, &y, &z, &p).unwrap() {
            continue;
        }
        let expected = rj_by_path(&x, &y, &z, &p, &tolerance).unwrap();
        let near = |v: &V, digits: i32| {
            (v - &expected)
                .abs()
                .lt(&(expected.abs() * V::f(10f64.powi(-digits))))
        };
        if let Some(rough) = rj_machine(&x, &y, &z, &p).unwrap() {
            assert!(near(&rough, 8), "{seed}");
            machine += 1;
        }
        let value = rj_calc(&x, &y, &z, &p, &tolerance).unwrap();
        assert!(near(&value, 17), "{seed}");
        let plain = rj_duplication(&x, &y, &z, &p, &tolerance).unwrap();
        moved += i32::from(!near(&plain, 5));
    }
    assert!(machine > 40 && moved > 0, "{machine} {moved}");
}
