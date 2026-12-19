// Included by crates/bela-polys/src/euclidtools/modgcd_zz.rs (run with --ignored --nocapture).
#[cfg(test)]
mod phase2_bench {
    use super::*;
    include!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../bench/phase2/common.rs"
    ));

    fn mul(a: &[BigInt], b: &[BigInt]) -> Vec<BigInt> {
        let mut out = vec![BigInt::zero(); a.len() + b.len() - 1];
        for (i, x) in a.iter().enumerate() {
            for (j, y) in b.iter().enumerate() {
                out[i + j] += x * y;
            }
        }
        out
    }

    #[test]
    #[ignore]
    fn phase2_bench_modgcd() {
        for (deg, bits) in [(100usize, 300u32), (300, 1000), (600, 2500)] {
            let mut r = Lcg(13);
            let mut poly = |d: usize, b: u32| {
                let mut v: Vec<BigInt> = (0..=d).map(|_| r.bits(b)).collect();
                v[0] = BigInt::from(1) + (BigInt::from(1) << b);
                v
            };
            let h = poly(deg, bits);
            let f = mul(&h, &poly(deg, bits / 4));
            let g = mul(&h, &poly(deg, bits / 4));
            time(&format!("modgcd deg={deg} bits={bits}"), || {
                format!("{:?}", primitive_gcd(&f, &g))
            });
        }
    }
}
