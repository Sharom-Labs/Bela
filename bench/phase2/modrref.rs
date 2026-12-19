// Included by crates/bela-polys/src/matrices/modrref.rs (run with --ignored --nocapture).
#[cfg(test)]
mod phase2_bench {
    use super::*;
    include!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../bench/phase2/common.rs"
    ));

    #[test]
    #[ignore]
    fn phase2_bench_modrref() {
        for n in [15usize, 40, 70] {
            let mut r = Lcg(17);
            let a: Vec<Vec<BigRational>> = (0..n)
                .map(|_| {
                    (0..n + 2)
                        .map(|_| BigRational::new(r.small(1000), BigInt::from(1 + r.next() % 9)))
                        .collect()
                })
                .collect();
            time(&format!("modrref n={n}"), || {
                format!("{:?}", rref_qq_multimodular(&a, n + 2))
            });
        }
    }
}
