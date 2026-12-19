use super::*;

/// The floor square root, by its defining inequalities.
fn check(x: &Int) {
    let y = isqrt(x);
    assert!(&y * &y <= *x && (&y + 1u32) * (&y + 1u32) > *x, "{x}");
    assert_eq!(sqrtrem(x), (y.clone(), x - &y * &y));
}

#[test]
fn floor_square_roots_past_the_float_range() {
    let mut x = Int::from(3);
    for i in 0..3000u32 {
        x = &x * 3u32 + i;
        let y = x.sqrt();
        for v in [&x - 1u32, x.clone(), &x + 1u32, &y * &y, &y * &y - 1u32] {
            check(&v);
        }
    }
    for bits in [1000usize, 1023, 1024, 1025, 1088, 1089, 2048] {
        let p = Int::one() << bits;
        for v in [&p - 1u32, p.clone(), &p + 1u32] {
            check(&v);
        }
    }
}
