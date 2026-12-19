use super::*;

fn reference(x: &Int, prec: i64) -> Int {
    if prec > EXP_COSH_CUTOFF {
        return exponential_series(x, prec, 0).0;
    }
    let mut r = ((prec as f64).powf(0.5)) as i64;
    let prec = prec + r;
    let mut s0 = shl(&Int::one(), prec);
    let mut s1 = s0.clone();
    let mut k = 2i64;
    let x2 = shr(&(x * x), prec);
    let mut a = x2.clone();
    while !a.is_zero() {
        a = floordiv(&a, &int(k));
        s0 += &a;
        k += 1;
        a = floordiv(&a, &int(k));
        s1 += &a;
        k += 1;
        a = shr(&(&a * &x2), prec);
    }
    s1 = shr(&(s1 * x), prec);
    let mut s = s0 + s1;
    let u = r;
    while r != 0 {
        s = shr(&(&s * &s), prec);
        r -= 1;
    }
    shr(&s, u)
}

#[test]
fn unsigned_kernel_matches_signed_reference() {
    for prec in [2, 10, 53, 100, 200, 333, 599, 600, 601, 800] {
        let scale = Int::one() << prec;
        let mut inputs = vec![Int::zero(), Int::one(), &scale - 1];
        for denominator in [2, 3, 7, 17, 257] {
            inputs.push(&scale / denominator);
        }
        // Exercise many non-dyadic mantissas, deterministically.
        let mut state = 17u64;
        for _ in 0..64 {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
            inputs.push((&scale * state) >> 64usize);
        }
        for x in inputs {
            for x in [x.clone(), -x] {
                assert_eq!(
                    exp_basecase(&x, prec),
                    reference(&x, prec),
                    "x={x}, prec={prec}"
                );
            }
        }
    }
}
