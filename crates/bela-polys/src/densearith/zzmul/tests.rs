use super::*;

fn naive(f: &[BigInt], g: &[BigInt]) -> Vec<BigInt> {
    let mut h = vec![BigInt::zero(); f.len() + g.len() - 1];
    for (i, a) in f.iter().enumerate() {
        for (j, b) in g.iter().enumerate() {
            h[i + j] += a * b;
        }
    }
    h
}

#[test]
fn matches_schoolbook() {
    let mut s = 7u64;
    let mut next = move || {
        s = s
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        s ^ (s >> 29)
    };
    for &(lf, lg, bits) in &[
        (1usize, 1usize, 10u32),
        (3, 5, 60),
        (10, 10, 70),
        (40, 33, 200),
        (7, 90, 130),
        (64, 64, 1000),
        (200, 150, 64),
    ] {
        for zeros in [false, true] {
            let mut make = |n: usize| -> Vec<BigInt> {
                (0..n)
                    .map(|i| {
                        if zeros && i % 3 == 1 {
                            return BigInt::zero();
                        }
                        let mut x = BigInt::zero();
                        for _ in 0..bits.div_ceil(64) {
                            x = (x << 64) + next();
                        }
                        x >>= (64 * bits.div_ceil(64) - bits) as usize;
                        if next() & 1 == 1 { -x } else { x }
                    })
                    .collect()
            };
            let (f, g) = (make(lf), make(lg));
            let fr: Vec<&BigInt> = f.iter().collect();
            let gr: Vec<&BigInt> = g.iter().collect();
            let want = naive(&f, &g);
            assert_eq!(zz_mul(&fr, &gr), want, "{lf} {lg} {bits} {zeros}");
            assert_eq!(
                kronecker(&fr, &gr, {
                    let bf = f.iter().map(|c| c.bits()).max().unwrap();
                    let bg = g.iter().map(|c| c.bits()).max().unwrap();
                    bf + bg + 64 - (lf.min(lg) as u64).leading_zeros() as u64 + 1
                }),
                want
            );
            assert_eq!(schoolbook(&fr, &gr), want);
        }
    }
}
